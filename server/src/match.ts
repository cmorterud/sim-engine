// One online match: the players' WebSockets, the turn clock, the turn log and the desync check.
//
// The relay keeps the time. Every TURN_MS it closes the current turn with whatever orders have
// arrived and sends it to everyone, so a slow or far-away player never holds up the others: their
// orders simply land in a later turn. Clients run tick N only once they have turn N.

import { DurableObject } from "cloudflare:workers";
import {
  HASH_EVERY,
  MAX_COMMANDS_PER_TURN,
  MAX_MESSAGE_BYTES,
  COUNTDOWN_MS,
  PAUSE_GRACE_MS,
  PROTOCOL,
  RECONNECT_WAIT_MS,
  WAITING_SEAT_MS,
  TURN_MS,
  type ClientMessage,
  type MatchSettings,
  type PlayerCommand,
  type PlayerInfo,
  type ServerMessage,
} from "./protocol";

export interface Env {
  MATCH: DurableObjectNamespace<import("./match").Match>;
  LOBBY: DurableObjectNamespace<import("./lobby").Lobby>;
  WORLD: DurableObjectNamespace<import("./world").WorldTally>;
  /** Overrides RECONNECT_WAIT_MS, in milliseconds; for tests (`wrangler dev --var`). */
  RECONNECT_WAIT_MS?: string;
  /** Overrides COUNTDOWN_MS, in milliseconds; for tests. */
  COUNTDOWN_MS?: string;
}

type Phase = "new" | "waiting" | "running" | "ended";

interface Seat {
  slot: number;
  name: string;
  token: string;
  left: boolean;
  ready?: boolean;
}

interface Meta {
  id: string;
  name: string;
  settings: MatchSettings;
  phase: Phase;
  seats: Seat[];
  nextTurn: number;
  createdAt: number;
  /** The rematch's id, once someone has asked for one, and who has. */
  rematch?: { id: string; asked: number[] };
}

/** How many turns the clock may run back to back to catch up after a stall. */
const MAX_CATCH_UP = 10;
/** A match nobody is connected to ends after this long. */
const ABANDON_MS = 5 * 60 * 1000;
/** How often a paused clock looks again at who is back. */
const PAUSE_CHECK_MS = 250;

export class Match extends DurableObject<Env> {
  private meta: Meta | null = null;
  private sockets = new Map<WebSocket, number | null>();
  private pending: PlayerCommand[] = [];
  private pendingCount = new Map<number, number>();
  private hashes = new Map<number, Map<number, string>>();
  private timer: ReturnType<typeof setTimeout> | null = null;
  private clockStart = 0;
  private clockTurn = 0;
  /** Seats whose player dropped out mid-match without leaving, and since when. */
  private absent = new Map<number, number>();
  /** The seats the clock is paused for, as last told to everyone; empty while it runs. */
  private pausedFor: number[] = [];
  /** The countdown to the start, while one runs. */
  private countdown: ReturnType<typeof setTimeout> | null = null;

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    ctx.blockConcurrencyWhile(async () => {
      ctx.storage.sql.exec("CREATE TABLE IF NOT EXISTS turns (turn INTEGER PRIMARY KEY, commands TEXT NOT NULL)");
      this.meta = (await ctx.storage.get<Meta>("meta")) ?? null;
    });
  }

  async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url);
    const path = url.pathname.split("/").pop();
    if (path === "init" && request.method === "POST") return this.init(await request.json());
    if (!this.meta) return json({ error: "no such match" }, 404);
    if (path === "ws") return this.join(request);
    if (path === "replay") return json(this.replay());
    return json(this.summary());
  }

  /** Sets the match up, once, for whoever created it; a rematch comes with its seats taken. */
  private async init(body: { id: string; name: string; settings: MatchSettings; seats?: Seat[] }): Promise<Response> {
    if (this.meta) return json({ error: "match exists" }, 409);
    const seats = (body.seats ?? []).map((s) => ({ slot: s.slot, name: s.name, token: s.token, left: false, ready: false })).sort((a, b) => a.slot - b.slot);
    this.meta = { id: body.id, name: body.name, settings: body.settings, phase: "waiting", seats, nextTurn: 0, createdAt: Date.now() };
    await this.save();
    return json(this.summary());
  }

  summary() {
    const meta = this.meta!;
    return { id: meta.id, name: meta.name, settings: meta.settings, phase: meta.phase, players: this.players(), capacity: this.capacity(), turn: meta.nextTurn };
  }

  private capacity(): number {
    return 2 * Math.max(1, this.meta!.settings.per_team);
  }

  private players(): PlayerInfo[] {
    const connected = new Set(this.sockets.values());
    return this.meta!.seats.map((seat) => ({ slot: seat.slot, name: seat.name, connected: connected.has(seat.slot), ready: !!seat.ready }));
  }

  private join(request: Request): Response {
    if (request.headers.get("Upgrade") !== "websocket") return new Response("expected a WebSocket", { status: 426 });
    const pair = new WebSocketPair();
    const [client, server] = [pair[0], pair[1]];
    server.accept();
    this.sockets.set(server, null);
    server.addEventListener("message", (event) => {
      this.receive(server, event.data).catch((error) => this.send(server, { t: "error", message: String(error) }));
    });
    const gone = () => this.disconnect(server);
    server.addEventListener("close", gone);
    server.addEventListener("error", gone);
    return new Response(null, { status: 101, webSocket: client });
  }

  private async receive(socket: WebSocket, data: string | ArrayBuffer) {
    if (typeof data !== "string" || data.length > MAX_MESSAGE_BYTES) {
      this.send(socket, { t: "error", message: "messages are JSON text under 64 KiB" });
      return;
    }
    const message = JSON.parse(data) as ClientMessage;
    const slot = this.sockets.get(socket) ?? null;
    if (message.t === "hello") return this.hello(socket, message);
    if (message.t === "ping") return this.send(socket, { t: "pong", id: message.id });
    if (slot === null) return this.send(socket, { t: "error", message: "say hello first" });
    switch (message.t) {
      case "orders":
        return this.orders(slot, message.commands);
      case "hash":
        return this.hash(slot, message.tick, message.checksum);
      case "ready":
        return this.ready(slot, !!message.ready);
      case "rematch":
        return this.askRematch(slot);
      case "leave":
        return this.leave(slot, socket);
    }
  }

  private async hello(socket: WebSocket, hello: Extract<ClientMessage, { t: "hello" }>) {
    const meta = this.meta!;
    if (hello.protocol !== PROTOCOL || hello.version !== meta.settings.version) {
      this.send(socket, { t: "error", message: `this match needs protocol ${PROTOCOL} and build ${meta.settings.version}` });
      socket.close(4000, "version mismatch");
      return;
    }
    // A player coming back takes their seat again, and catches up from the log.
    let seat = hello.token ? meta.seats.find((s) => s.token === hello.token) : undefined;
    if (!seat) {
      if (meta.phase !== "waiting" || meta.seats.length >= this.capacity()) {
        this.send(socket, { t: "error", message: meta.phase === "ended" ? "the match is over" : "the match is full" });
        socket.close(4001, "full");
        return;
      }
      // The lowest free seat: one freed by a player who left the waiting room is taken again.
      let slot = 0;
      while (meta.seats.some((s) => s.slot === slot)) slot++;
      seat = { slot, name: String(hello.name || "Player").slice(0, 32), token: crypto.randomUUID(), left: false, ready: false };
      meta.seats.push(seat);
      meta.seats.sort((a, b) => a.slot - b.slot);
      await this.save();
    }
    for (const [other, slot] of this.sockets) {
      if (slot === seat.slot && other !== socket) {
        this.sockets.delete(other);
        other.close(4002, "replaced by a new connection");
      }
    }
    this.sockets.set(socket, seat.slot);
    this.absent.delete(seat.slot);
    this.send(socket, { t: "welcome", match_id: meta.id, slot: seat.slot, token: seat.token, settings: meta.settings, players: this.players() });
    if (meta.phase === "running") {
      this.send(socket, this.startMessage());
      this.send(socket, { t: "catchup", turns: this.log(), next_turn: meta.nextTurn });
      this.broadcast({ t: "players", players: this.players() });
      if (meta.rematch) this.send(socket, { t: "rematch", match_id: meta.rematch.id, asked: meta.rematch.asked });
      this.runClock();
    } else {
      this.broadcast({ t: "players", players: this.players() });
      this.checkCountdown();
      await this.tellLobby();
    }
  }

  private async ready(slot: number, ready: boolean) {
    const seat = this.meta!.seats.find((s) => s.slot === slot);
    if (!seat || this.meta!.phase !== "waiting" || !!seat.ready === ready) return;
    seat.ready = ready;
    await this.save();
    this.broadcast({ t: "players", players: this.players() });
    this.checkCountdown();
  }

  /**
   * Starts the countdown once every seat is taken by a connected, ready player, and stops it
   * when that stops being so. The match starts when it runs out.
   */
  private checkCountdown() {
    const meta = this.meta!;
    const connected = new Set(this.sockets.values());
    const go = meta.phase === "waiting" && meta.seats.length === this.capacity() && meta.seats.every((s) => s.ready && connected.has(s.slot));
    if (go && !this.countdown) {
      const length = Number(this.env.COUNTDOWN_MS) || COUNTDOWN_MS;
      this.broadcast({ t: "countdown", seconds: Math.ceil(length / 1000) });
      this.countdown = setTimeout(() => {
        this.countdown = null;
        const still = meta.seats.length === this.capacity() && meta.seats.every((s) => s.ready && new Set(this.sockets.values()).has(s.slot));
        if (meta.phase === "waiting" && still) void this.start();
        else this.checkCountdown();
      }, length);
    } else if (!go && this.countdown) {
      clearTimeout(this.countdown);
      this.countdown = null;
      this.broadcast({ t: "countdown", seconds: null });
    }
  }

  /**
   * Makes the rematch on the first ask: the same players, each in the seat on the other side,
   * with the same tokens, so that each joins it as themselves; the same map, a new seed. Every
   * ask after that tells everyone who wants it.
   */
  private async askRematch(slot: number) {
    const meta = this.meta!;
    if (meta.phase === "waiting") return;
    if (!meta.rematch) {
      const id = matchIdFor();
      const per = Math.max(1, meta.settings.per_team);
      const other = (s: number) => (s < per ? s + per : s - per);
      const seats = meta.seats.map((s) => ({ slot: other(s.slot), name: s.name, token: s.token, left: false }));
      const settings = { ...meta.settings, seed: (meta.settings.seed + 1) % 2 ** 53 };
      const made = this.env.MATCH.get(this.env.MATCH.idFromName(id));
      const response = await made.fetch(new Request("https://match/init", { method: "POST", body: JSON.stringify({ id, name: `${meta.name} (rematch)`, settings, seats }) }));
      if (!response.ok) return;
      meta.rematch = { id, asked: [] };
    }
    if (!meta.rematch.asked.includes(slot)) meta.rematch.asked.push(slot);
    await this.save();
    this.broadcast({ t: "rematch", match_id: meta.rematch.id, asked: meta.rematch.asked });
  }

  private startMessage(): ServerMessage {
    return { t: "start", settings: this.meta!.settings, players: this.players(), turn_ms: TURN_MS, hash_every: HASH_EVERY };
  }

  private async start() {
    this.meta!.phase = "running";
    await this.save();
    this.broadcast(this.startMessage());
    await this.tellLobby();
    this.runClock();
  }

  private orders(slot: number, commands: unknown[]) {
    if (this.meta!.phase !== "running" || !Array.isArray(commands)) return;
    const count = this.pendingCount.get(slot) ?? 0;
    const room = Math.max(0, MAX_COMMANDS_PER_TURN - count);
    for (const command of commands.slice(0, room)) this.pending.push({ player: slot, command });
    this.pendingCount.set(slot, count + Math.min(room, commands.length));
  }

  /** Compares world checksums once every connected player has sent theirs for a tick. */
  private hash(slot: number, tick: number, checksum: string) {
    if (!Number.isInteger(tick) || tick % HASH_EVERY !== 0) return;
    let seen = this.hashes.get(tick);
    if (!seen) this.hashes.set(tick, (seen = new Map()));
    seen.set(slot, String(checksum));
    const reporting = new Set([...this.sockets.values()].filter((s): s is number => s !== null));
    if (![...reporting].every((s) => seen!.has(s))) return;
    const values = new Set(seen.values());
    if (values.size > 1) {
      this.broadcast({ t: "desync", tick, checksums: [...seen].map(([slot, checksum]) => ({ slot, checksum })) });
    }
    this.hashes.delete(tick);
    for (const old of this.hashes.keys()) if (old < tick - 10 * HASH_EVERY) this.hashes.delete(old);
  }

  private async leave(slot: number, socket: WebSocket) {
    const meta = this.meta!;
    const seat = meta.seats.find((s) => s.slot === slot);
    this.absent.delete(slot);
    if (seat && meta.phase === "waiting") {
      // Leaving the waiting room frees the seat for someone else.
      meta.seats = meta.seats.filter((s) => s !== seat);
      await this.save();
      socket.close(1000, "left");
      this.disconnect(socket);
      return;
    }
    if (seat) seat.left = true;
    await this.save();
    socket.close(1000, "left");
    this.disconnect(socket);
    if (this.meta!.seats.every((s) => s.left)) await this.end("everyone left");
  }

  private disconnect(socket: WebSocket) {
    const slot = this.sockets.get(socket);
    if (!this.sockets.delete(socket)) return;
    const seat = slot === null || slot === undefined ? undefined : this.meta?.seats.find((s) => s.slot === slot);
    const stillHere = [...this.sockets.values()].includes(slot ?? null);
    if (seat && !seat.left && !stillHere && this.meta?.phase === "running") this.absent.set(seat.slot, Date.now());
    if (this.meta && this.meta.phase !== "ended") {
      this.broadcast({ t: "players", players: this.players() });
      void this.tellLobby();
    }
    if (this.meta?.phase === "waiting") {
      this.checkCountdown();
      // A seat in the waiting room is kept a while for a reload, then freed.
      if (seat && !stillHere) {
        setTimeout(() => void this.freeSeatIfGone(seat.slot), WAITING_SEAT_MS);
      }
    }
    if (this.sockets.size === 0) {
      this.stopClock();
      if (this.meta) void this.save();
      void this.ctx.storage.setAlarm(Date.now() + ABANDON_MS);
    }
  }

  private async freeSeatIfGone(slot: number) {
    const meta = this.meta;
    if (!meta || meta.phase !== "waiting" || [...this.sockets.values()].includes(slot)) return;
    const before = meta.seats.length;
    meta.seats = meta.seats.filter((s) => s.slot !== slot);
    if (meta.seats.length === before) return;
    await this.save();
    this.broadcast({ t: "players", players: this.players() });
    await this.tellLobby();
  }

  async alarm() {
    if (this.sockets.size === 0 && this.meta && this.meta.phase !== "ended") await this.end("abandoned");
  }

  private async end(reason: string) {
    this.stopClock();
    this.meta!.phase = "ended";
    await this.save();
    this.broadcast({ t: "ended", reason });
    await this.tellLobby();
  }

  // The turn clock. It runs only while someone is connected, and keeps to wall-clock time,
  // running a few turns back to back to catch up after a stall rather than drifting.

  private runClock() {
    if (this.timer || this.meta?.phase !== "running" || this.sockets.size === 0) return;
    this.clockStart = Date.now();
    this.clockTurn = this.meta.nextTurn;
    this.schedule();
  }

  private stopClock() {
    if (this.timer) clearTimeout(this.timer);
    this.timer = null;
  }

  private schedule() {
    const due = this.clockStart + (this.meta!.nextTurn - this.clockTurn + 1) * TURN_MS;
    this.timer = setTimeout(() => this.tick(), Math.max(0, due - Date.now()));
  }

  private tick() {
    this.timer = null;
    if (this.meta?.phase !== "running" || this.sockets.size === 0) return;
    if (this.pauseForAbsent()) {
      this.timer = setTimeout(() => this.tick(), PAUSE_CHECK_MS);
      return;
    }
    const behind = Math.floor((Date.now() - this.clockStart) / TURN_MS) - (this.meta.nextTurn - this.clockTurn);
    if (behind > MAX_CATCH_UP) {
      // Too far behind to catch up: start counting again from now.
      this.clockStart = Date.now();
      this.clockTurn = this.meta.nextTurn;
    }
    for (let i = 0; i < Math.min(Math.max(1, behind), MAX_CATCH_UP); i++) this.closeTurn();
    this.schedule();
  }

  /**
   * Holds the clock while a player who dropped out is given time to come back, so that nobody
   * plays on against units whose owner cannot command them. A drop shorter than PAUSE_GRACE_MS
   * does not pause; after the wait runs out the match goes on, and the player can still come
   * back and catch up. Tells everyone when the pause starts, changes and ends.
   */
  private pauseForAbsent(): boolean {
    const now = Date.now();
    const wait = Number(this.env.RECONNECT_WAIT_MS) || RECONNECT_WAIT_MS;
    const waiting = [...this.absent]
      .filter(([, since]) => now - since >= PAUSE_GRACE_MS && now - since < wait)
      .map(([slot, since]) => ({ slot, name: this.meta!.seats.find((s) => s.slot === slot)?.name ?? "Player", seconds_left: Math.ceil((since + wait - now) / 1000) }))
      .sort((a, b) => a.slot - b.slot);
    const slots = waiting.map((w) => w.slot);
    if (slots.join() !== this.pausedFor.join()) {
      this.pausedFor = slots;
      if (slots.length > 0) {
        this.broadcast({ t: "paused", waiting });
      } else {
        // Count turns from now again, rather than racing through the ones the pause skipped.
        this.clockStart = now;
        this.clockTurn = this.meta!.nextTurn;
        this.broadcast({ t: "resumed" });
      }
    }
    return slots.length > 0;
  }

  private closeTurn() {
    const meta = this.meta!;
    const turn = meta.nextTurn++;
    // Slot order, then each player's own order. Array.prototype.sort is stable.
    const commands = this.pending.sort((a, b) => a.player - b.player);
    this.pending = [];
    this.pendingCount.clear();
    if (commands.length > 0) {
      this.ctx.storage.sql.exec("INSERT INTO turns (turn, commands) VALUES (?, ?)", turn, JSON.stringify(commands));
    }
    this.broadcast({ t: "turn", turn, commands });
    if (turn % 50 === 0) void this.ctx.storage.put("meta", meta);
  }

  /** Every turn that had commands, in order. */
  private log(): { turn: number; commands: PlayerCommand[] }[] {
    return this.ctx.storage.sql
      .exec<{ turn: number; commands: string }>("SELECT turn, commands FROM turns ORDER BY turn")
      .toArray()
      .map((row) => ({ turn: row.turn, commands: JSON.parse(row.commands) }));
  }

  /** The match so far as the replay file stores it (src/replay.rs), less the checksums. */
  private replay() {
    const meta = this.meta!;
    return {
      header: { seed: meta.settings.seed, map: meta.settings.map, per_team: meta.settings.per_team, fog: meta.settings.fog, version: meta.settings.version, players: meta.seats.map((s) => ({ slot: s.slot, name: s.name })) },
      ticks: this.log().map((t) => ({ tick: t.turn, commands: t.commands })),
      end_tick: meta.nextTurn,
    };
  }

  private async save() {
    await this.ctx.storage.put("meta", this.meta);
  }

  private async tellLobby() {
    const meta = this.meta!;
    const lobby = this.env.LOBBY.get(this.env.LOBBY.idFromName("lobby"));
    await lobby.update({ id: meta.id, name: meta.name, phase: meta.phase, players: meta.seats.length, capacity: this.capacity(), settings: meta.settings, created_at: meta.createdAt });
  }

  private send(socket: WebSocket, message: ServerMessage) {
    try {
      socket.send(JSON.stringify(message));
    } catch {
      this.disconnect(socket);
    }
  }

  private broadcast(message: ServerMessage) {
    const text = JSON.stringify(message);
    for (const [socket, slot] of this.sockets) {
      if (slot === null) continue;
      try {
        socket.send(text);
      } catch {
        this.disconnect(socket);
      }
    }
  }
}

/** A short id for links: 10 characters from a 31-letter alphabet without look-alikes. */
export function matchIdFor(): string {
  const alphabet = "abcdefghjkmnpqrstuvwxyz23456789";
  const bytes = crypto.getRandomValues(new Uint8Array(10));
  return Array.from(bytes, (b) => alphabet[b % alphabet.length]).join("");
}

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } });
}

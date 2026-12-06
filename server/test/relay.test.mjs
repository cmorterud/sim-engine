// Plays two fake clients through the relay under `wrangler dev`: create a match, both join, the
// match starts, orders land in turns in slot order, a checksum mismatch is reported, a player
// who drops comes back to the whole log, and the match pauses while they are away. Run with
// `npm test` (or set RELAY_PORT to use a `wrangler dev --var RECONNECT_WAIT_MS:4000` of your own).

import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { test, before, after } from "node:test";
import assert from "node:assert/strict";

// RELAY_PORT runs against a `wrangler dev` you started yourself.
const PORT = Number(process.env.RELAY_PORT) || 8790 + Math.floor(Math.random() * 100);
const BASE = `http://127.0.0.1:${PORT}`;
const VERSION = "test-build";
// The relay waits this long for a dropped player here, instead of a minute (RECONNECT_WAIT_MS).
const WAIT_MS = 4000;
let dev;

before(async () => {
  if (process.env.RELAY_PORT) return;
  // The Worker serves the website's files from ../dist (wrangler.toml); the relay needs none.
  mkdirSync(new URL("../../dist", import.meta.url), { recursive: true });
  dev = spawn("npx", ["wrangler", "dev", "--port", String(PORT), "--ip", "127.0.0.1", "--persist-to", `.wrangler/test-${PORT}`, "--var", `RECONNECT_WAIT_MS:${WAIT_MS}`, "--var", "COUNTDOWN_MS:300"], { stdio: ["ignore", "pipe", "pipe"], detached: true, env: { ...process.env, WRANGLER_SEND_METRICS: "false" } });
  let log = "";
  dev.stdout.on("data", (d) => (log += d));
  dev.stderr.on("data", (d) => (log += d));
  for (let i = 0; i < 120; i++) {
    try {
      const response = await fetch(`${BASE}/api/health`);
      if (response.ok) return;
    } catch {}
    await sleep(500);
  }
  throw new Error(`wrangler dev did not start:\n${log}`);
});

// wrangler starts its own children, so stop the whole process group.
after(() => dev && process.kill(-dev.pid, "SIGTERM"));

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** A client that queues every message it receives and can wait for the next of a kind. */
function client(id, token, url = `ws://127.0.0.1:${PORT}/api/matches/${id}/ws`) {
  const socket = new WebSocket(url);
  const inbox = [];
  const waiters = [];
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    inbox.push(message);
    for (const waiter of [...waiters]) waiter();
  });
  const opened = new Promise((resolve, reject) => {
    socket.addEventListener("open", resolve);
    socket.addEventListener("error", reject);
  });
  return {
    socket,
    inbox,
    async hello(name) {
      await opened;
      socket.send(JSON.stringify({ t: "hello", protocol: 3, version: VERSION, name, token }));
    },
    send(message) {
      socket.send(JSON.stringify(message));
    },
    ready(ready = true) {
      socket.send(JSON.stringify({ t: "ready", ready }));
    },
    /** The next message matching, taken out of the inbox. */
    next(match, timeout = 5000) {
      return new Promise((resolve, reject) => {
        const look = () => {
          const index = inbox.findIndex(match);
          if (index >= 0) {
            waiters.splice(waiters.indexOf(look), 1);
            clearTimeout(timer);
            resolve(inbox.splice(index, 1)[0]);
          }
        };
        const timer = setTimeout(() => {
          waiters.splice(waiters.indexOf(look), 1);
          reject(new Error(`timed out; inbox: ${JSON.stringify(inbox.slice(-5))}`));
        }, timeout);
        waiters.push(look);
        look();
      });
    },
  };
}

async function createMatch() {
  const response = await fetch(`${BASE}/api/matches`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ name: "test", settings: { seed: 7, map: "Skirmish", per_team: 1, fog: true, version: VERSION } }),
  });
  assert.equal(response.status, 200);
  return response.json();
}

test("two players play through a match", async () => {
  const match = await createMatch();
  assert.equal(match.phase, "waiting");
  const listed = await (await fetch(`${BASE}/api/matches`)).json();
  assert.ok(listed.some((m) => m.id === match.id), "a new match is listed");

  const a = client(match.id);
  await a.hello("Ann");
  const welcomeA = await a.next((m) => m.t === "welcome");
  assert.equal(welcomeA.slot, 0);

  const b = client(match.id);
  await b.hello("Ben");
  const welcomeB = await b.next((m) => m.t === "welcome");
  assert.equal(welcomeB.slot, 1);

  // A full room starts only once everyone is ready, after a countdown.
  a.ready();
  await sleep(400);
  assert.ok(!a.inbox.some((m) => m.t === "start"), "started before everyone was ready");
  b.ready();
  assert.equal((await a.next((m) => m.t === "countdown")).seconds, 1);
  const startA = await a.next((m) => m.t === "start");
  await b.next((m) => m.t === "start");
  assert.equal(startA.settings.seed, 7);
  assert.equal(startA.turn_ms, 100);
  const after = await (await fetch(`${BASE}/api/matches`)).json();
  assert.ok(!after.some((m) => m.id === match.id), "a full match leaves the list");

  // Turns arrive in order, about every 100 ms.
  const first = await a.next((m) => m.t === "turn");
  assert.equal(first.turn, 0);
  const t0 = Date.now();
  await a.next((m) => m.t === "turn" && m.turn === 10);
  const elapsed = Date.now() - t0;
  assert.ok(elapsed > 700 && elapsed < 1600, `ten turns took ${elapsed} ms`);

  // Ben's order sent first still lands after Ann's in the same turn: slot order.
  b.send({ t: "orders", commands: [{ Stop: { units: [2] } }] });
  a.send({ t: "orders", commands: [{ Stop: { units: [1] } }, { Stop: { units: [3] } }] });
  const withOrders = await a.next((m) => m.t === "turn" && m.commands.length > 0);
  const sameOnB = await b.next((m) => m.t === "turn" && m.turn === withOrders.turn);
  assert.deepEqual(withOrders.commands.map((c) => c.player), [0, 0, 1]);
  assert.deepEqual(sameOnB.commands, withOrders.commands);

  // Matching checksums pass quietly; a mismatch is reported to both.
  a.send({ t: "hash", tick: 100, checksum: "123" });
  b.send({ t: "hash", tick: 100, checksum: "123" });
  a.send({ t: "hash", tick: 200, checksum: "123" });
  b.send({ t: "hash", tick: 200, checksum: "999" });
  const desync = await a.next((m) => m.t === "desync");
  assert.equal(desync.tick, 200);
  assert.ok(!a.inbox.some((m) => m.t === "desync" && m.tick === 100));

  // Ben drops and comes back with his token: same seat, and the whole log to catch up on.
  b.socket.close();
  await a.next((m) => m.t === "players" && m.players.some((p) => p.slot === 1 && !p.connected));
  const back = client(match.id, welcomeB.token);
  await back.hello("Ben");
  const rewelcome = await back.next((m) => m.t === "welcome");
  assert.equal(rewelcome.slot, 1);
  await back.next((m) => m.t === "start");
  const catchup = await back.next((m) => m.t === "catchup");
  assert.ok(catchup.turns.some((t) => t.turn === withOrders.turn), "the log holds the turn with orders");
  assert.ok(catchup.next_turn > withOrders.turn);
  const live = await back.next((m) => m.t === "turn");
  assert.ok(live.turn >= catchup.next_turn);

  // The replay holds the same orders.
  const replay = await (await fetch(`${BASE}/api/matches/${match.id}/replay`)).json();
  assert.deepEqual(replay.ticks.find((t) => t.tick === withOrders.turn).commands, withOrders.commands);

  // A third player is turned away, and so is a client on another build.
  const late = client(match.id);
  await late.hello("Cat");
  assert.match((await late.next((m) => m.t === "error")).message, /full/);

  a.send({ t: "leave" });
  back.send({ t: "leave" });
  await sleep(300);
  const ended = await (await fetch(`${BASE}/api/matches/${match.id}`)).json();
  assert.equal(ended.phase, "ended");
});

test("a client on another build is refused", async () => {
  const match = await createMatch();
  const socket = new WebSocket(`ws://127.0.0.1:${PORT}/api/matches/${match.id}/ws`);
  await new Promise((resolve) => socket.addEventListener("open", resolve));
  const reply = new Promise((resolve) => socket.addEventListener("message", (e) => resolve(JSON.parse(e.data))));
  socket.send(JSON.stringify({ t: "hello", protocol: 3, version: "other-build", name: "Old" }));
  assert.match((await reply).message, /build test-build/);
});

test("a host creates and joins a match in one WebSocket", async () => {
  const settings = { seed: 3, map: "Skirmish", per_team: 1, fog: true, version: VERSION };
  const hostUrl = `ws://127.0.0.1:${PORT}/api/host?name=Hosted&settings=${encodeURIComponent(JSON.stringify(settings))}`;
  const a = client(null, undefined, hostUrl);
  await a.hello("Ann");
  const welcome = await a.next((m) => m.t === "welcome");
  assert.equal(welcome.slot, 0);
  assert.match(welcome.match_id, /^[a-z0-9]{10}$/);
  const listed = await (await fetch(`${BASE}/api/matches`)).json();
  assert.equal(listed.find((m) => m.id === welcome.match_id)?.name, "Hosted");
  const b = client(welcome.match_id);
  await b.hello("Ben");
  a.ready();
  b.ready();
  assert.equal((await b.next((m) => m.t === "start")).settings.seed, 3);
  a.send({ t: "leave" });
  b.send({ t: "leave" });
});

/** Starts a two-player match and returns both clients once turns are flowing. */
async function startedMatch() {
  const match = await createMatch();
  const a = client(match.id);
  await a.hello("Ann");
  await a.next((m) => m.t === "welcome");
  const b = client(match.id);
  await b.hello("Ben");
  const welcomeB = await b.next((m) => m.t === "welcome");
  a.ready();
  b.ready();
  await a.next((m) => m.t === "turn");
  return { match, a, b, tokenB: welcomeB.token };
}

/** The highest turn number in a client's inbox so far. */
const lastTurn = (c) => Math.max(-1, ...c.inbox.filter((m) => m.t === "turn").map((m) => m.turn));

test("the match pauses for a player who drops, and goes on when they are back", async () => {
  const { a, b, tokenB } = await startedMatch();
  b.socket.close();
  const paused = await a.next((m) => m.t === "paused", 5000);
  assert.deepEqual(paused.waiting.map((w) => [w.slot, w.name]), [[1, "Ben"]]);
  assert.ok(paused.waiting[0].seconds_left > 0 && paused.waiting[0].seconds_left <= WAIT_MS / 1000);

  // While paused, no turns close.
  const heldAt = lastTurn(a);
  await sleep(600);
  assert.ok(lastTurn(a) <= heldAt + 1, `turns went on while paused: ${heldAt} -> ${lastTurn(a)}`);

  // Ben comes back: everyone hears the match resume, and turns flow again.
  const back = client(null, tokenB, b.socket.url);
  await back.hello("Ben");
  await back.next((m) => m.t === "catchup");
  await a.next((m) => m.t === "resumed", 3000);
  const resumedAt = lastTurn(a);
  await a.next((m) => m.t === "turn" && m.turn === resumedAt + 5, 3000);
  a.send({ t: "leave" });
  back.send({ t: "leave" });
});

test("after the wait runs out the match goes on without the missing player", async () => {
  const { a, b } = await startedMatch();
  b.socket.close();
  await a.next((m) => m.t === "paused", 5000);
  await a.next((m) => m.t === "resumed", WAIT_MS + 2000);
  const at = lastTurn(a);
  await a.next((m) => m.t === "turn" && m.turn === at + 5, 3000);
  a.send({ t: "leave" });
});

test("a blip shorter than the grace does not pause the match", async () => {
  const { a, b, tokenB } = await startedMatch();
  b.socket.close();
  const back = client(null, tokenB, b.socket.url);
  await back.hello("Ben");
  await back.next((m) => m.t === "welcome");
  await sleep(2500);
  assert.ok(!a.inbox.some((m) => m.t === "paused"), "a short drop paused the match");
  a.send({ t: "leave" });
  back.send({ t: "leave" });
});

test("a waiting room frees a seat its player leaves, and counts down only while all are ready", async () => {
  const match = await createMatch();
  const a = client(match.id);
  await a.hello("Ann");
  await a.next((m) => m.t === "welcome");
  const b = client(match.id);
  await b.hello("Ben");
  await b.next((m) => m.t === "welcome");
  a.ready();
  b.ready();
  await a.next((m) => m.t === "countdown" && m.seconds > 0);
  b.ready(false);
  assert.equal((await a.next((m) => m.t === "countdown")).seconds, null, "unready stops the countdown");
  b.send({ t: "leave" });
  const players = await a.next((m) => m.t === "players" && m.players.length === 1);
  assert.deepEqual(players.players.map((p) => p.name), ["Ann"]);
  // Someone else takes the freed seat, and the match starts with them.
  const c = client(match.id);
  await c.hello("Cat");
  assert.equal((await c.next((m) => m.t === "welcome")).slot, 1);
  c.ready();
  await c.next((m) => m.t === "start");
  a.send({ t: "leave" });
  c.send({ t: "leave" });
});

test("a rematch seats the same players on the other sides, with their tokens", async () => {
  const match = await createMatch();
  const a = client(match.id);
  await a.hello("Ann");
  const welcomeA = await a.next((m) => m.t === "welcome");
  const b = client(match.id);
  await b.hello("Ben");
  const welcomeB = await b.next((m) => m.t === "welcome");
  a.ready();
  b.ready();
  await a.next((m) => m.t === "start");
  a.send({ t: "rematch" });
  const offer = await b.next((m) => m.t === "rematch");
  assert.deepEqual(offer.asked, [0]);
  assert.notEqual(offer.match_id, match.id);
  b.send({ t: "rematch" });
  assert.deepEqual((await a.next((m) => m.t === "rematch" && m.asked.length === 2)).asked, [0, 1]);
  const info = await (await fetch(`${BASE}/api/matches/${offer.match_id}`)).json();
  assert.equal(info.settings.seed, 8, "a new seed");
  assert.deepEqual(info.players.map((p) => [p.slot, p.name]), [[0, "Ben"], [1, "Ann"]], "sides swapped");
  const listed = await (await fetch(`${BASE}/api/matches`)).json();
  assert.ok(!listed.some((m) => m.id === offer.match_id), "a rematch is not listed for strangers");
  // Each joins it with the token they already have.
  const a2 = client(offer.match_id, welcomeA.token);
  await a2.hello("Ann");
  assert.equal((await a2.next((m) => m.t === "welcome")).slot, 1);
  const b2 = client(offer.match_id, welcomeB.token);
  await b2.hello("Ben");
  assert.equal((await b2.next((m) => m.t === "welcome")).slot, 0);
  a2.ready();
  b2.ready();
  assert.equal((await a2.next((m) => m.t === "start")).settings.seed, 8);
  for (const c of [a, b, a2, b2]) c.send({ t: "leave" });
});

const report = (body) => fetch(`${BASE}/api/world/report`, { method: "POST", body: JSON.stringify(body) }).then(async (r) => ({ status: r.status, body: await r.json() }));
const counts = (built, destroyed, commanders, missiles) => ({ built, destroyed, commanders, missiles });

test("the world tally counts each match's new totals once, capped", async () => {
  const before = (await report({ match: "l:startingpoint1", tick: 0, totals: counts(0, 0, 0, 0) })).body.totals;
  const match = `l:${Math.random().toString(36).slice(2, 12)}aa`;
  const first = await report({ match, tick: 3000, totals: counts(120, 80, 0, 1) });
  assert.equal(first.status, 200);
  assert.deepEqual(first.body.added, counts(120, 80, 0, 1));
  // The same report again, as a resend or a second player of the match, adds nothing.
  const again = await report({ match, tick: 3000, totals: counts(120, 80, 0, 1) });
  assert.deepEqual(again.body.added, counts(0, 0, 0, 0));
  // The end of the match adds only what is new.
  const end = await report({ match, tick: 4200, totals: counts(150, 130, 1, 1) });
  assert.deepEqual(end.body.added, counts(30, 50, 1, 0));
  assert.equal(end.body.totals.destroyed, before.destroyed + 130);
  // A made-up tick does not open the gates: a new match adds at most about 7 minutes' worth.
  const greedy = await report({ match: `${match}b`, tick: 200_000, totals: counts(10_000_000, 0, 50, 0) });
  assert.ok(greedy.body.added.built <= 1500 * 7, `added ${greedy.body.added.built}`);
  assert.equal(greedy.body.added.commanders, 8);
  // Badly formed reports, and online matches the relay never saw, are refused.
  assert.equal((await report({ match: "x", tick: 0, totals: counts(1, 1, 1, 1) })).status, 400);
  assert.equal((await report({ match: "m:nosuchmatch", tick: 10, totals: counts(1, 0, 0, 0) })).status, 400);
  // The totals read back, with 24 hours of history ending in this one.
  const world = await (await fetch(`${BASE}/api/world`)).json();
  assert.equal(world.hours.length, 24);
  assert.ok(world.totals.built >= before.built + 150);
  assert.ok(world.hours[23].built >= 150);
});

test("the desktop game reports over a WebSocket", async () => {
  const socket = new WebSocket(`ws://127.0.0.1:${PORT}/api/world/report`);
  await new Promise((resolve, reject) => {
    socket.addEventListener("open", resolve);
    socket.addEventListener("error", reject);
  });
  const answer = new Promise((resolve) => socket.addEventListener("message", (event) => resolve(JSON.parse(event.data))));
  socket.send(JSON.stringify({ match: `l:${Math.random().toString(36).slice(2, 12)}ws`, tick: 600, totals: counts(5, 2, 0, 0) }));
  assert.deepEqual((await answer).added, counts(5, 2, 0, 0));
});

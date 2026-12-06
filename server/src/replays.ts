// Shared replays: a replay from the replay vault (src/replay_vault.rs) uploaded to R2 under a
// short id made from its bytes, and its page, which link previews read and which plays it.
//
//   POST /api/replays            the replay file's bytes (gzip'd JSON, at most 2 MB)  ->  { id, url }
//   GET  /api/replays/upload     the same as one binary message on a WebSocket, for the desktop
//                                game, which has a WebSocket client and no HTTP one
//   GET  /r/:id                  the replay's page: a title, picture and description for link
//                                previews, the match's facts, and Watch, which plays it here
//   GET  /r/:id/replay.simreplay the file, which the game fetches (?replay=/r/:id/replay.simreplay)
//
// The bucket is bound as REPLAYS (wrangler.toml). Where it is not (a deploy before the bucket
// was made), sharing answers 503 and says so.

/** The replay file's largest size, gzip'd. A 30-minute 4v4 is about 52 KB. */
export const MAX_REPLAY_BYTES = 2 * 1024 * 1024;
/** Its largest size unpacked. */
const MAX_JSON_BYTES = 40 * 1024 * 1024;
/** Shares from one address an hour (counted at each Cloudflare location, so roughly). */
const SHARES_PER_HOUR = 30;
/** The replay file format this server understands (crates/sim-core/src/replay.rs, FORMAT). */
const FORMAT = 1;
/** The bundled maps that have a picture in the site's maps/ folder. */
const MAP_PICTURES = new Set(["highland", "saddleback", "scattered_isles", "skirmish", "stillwater", "twin_passes"]);

export interface ReplayEnv {
  REPLAYS?: R2Bucket;
}

type Team = "Blue" | "Red";
type MapRef = "Skirmish" | "Playtest" | { Bundled: { name: string } } | { Generated: { choices: { kind?: string } } } | { Custom: unknown } | { Campaign: { id: string } } | { Scenario: { id: string } };

/** What the page shows, kept as the object's metadata so that the page never reads the file. */
export interface ReplayFacts {
  map: string;
  picture: string;
  per_team: number;
  players: { name: string; team: Team }[];
  ticks: number;
  winner: Team | "Draw" | null;
  game_version: string;
  seed: number;
}

const CORS = { "access-control-allow-origin": "*" };

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json", ...CORS } });
}

/** POST /api/replays, or the WebSocket at /api/replays/upload. */
export async function shareRoute(request: Request, env: ReplayEnv, ctx: ExecutionContext, origin: string): Promise<Response> {
  const from = request.headers.get("cf-connecting-ip") ?? "local";
  if (request.headers.get("upgrade") === "websocket") {
    const [client, server] = Object.values(new WebSocketPair());
    server.accept();
    server.addEventListener("message", async (event) => {
      const data = event.data;
      const bytes = typeof data === "string" ? new TextEncoder().encode(data) : new Uint8Array(data as ArrayBuffer);
      const answer = await share(bytes, env, ctx, from, origin);
      server.send(JSON.stringify(answer.body));
      server.close(1000, "done");
    });
    return new Response(null, { status: 101, webSocket: client });
  }
  if (request.method !== "POST") return json({ error: "POST the replay file" }, 405);
  const length = Number(request.headers.get("content-length") ?? 0);
  if (length > MAX_REPLAY_BYTES) return json({ error: "that replay is too large to share" }, 413);
  const bytes = new Uint8Array(await request.arrayBuffer());
  const answer = await share(bytes, env, ctx, from, origin);
  return json(answer.body, answer.status);
}

/** Checks a replay, keeps it, and gives its link. */
export async function share(bytes: Uint8Array, env: ReplayEnv, ctx: ExecutionContext, from: string, origin: string): Promise<{ status: number; body: object }> {
  if (!env.REPLAYS) return { status: 503, body: { error: "sharing replays is not set up on this server yet" } };
  if (bytes.length > MAX_REPLAY_BYTES) return { status: 413, body: { error: "that replay is too large to share" } };
  let facts: ReplayFacts;
  try {
    facts = factsOf(await readReplay(bytes));
  } catch (error) {
    return { status: 400, body: { error: `not a replay this server can read: ${error instanceof Error ? error.message : error}` } };
  }
  const id = await idFor(bytes);
  const key = `r/${id}.simreplay`;
  // The same replay shared again is the same link, and costs nothing.
  if (!(await env.REPLAYS.head(key))) {
    if (!(await allowed(from, ctx, origin))) return { status: 429, body: { error: "too many replays shared from here in the last hour; try again later" } };
    await env.REPLAYS.put(key, bytes, { httpMetadata: { contentType: "application/octet-stream" }, customMetadata: { facts: JSON.stringify(facts) } });
  }
  return { status: 200, body: { id, url: `${origin}/r/${id}` } };
}

/** A replay's id: its bytes' SHA-256, as the first 10 letters of base 32. */
export async function idFor(bytes: Uint8Array): Promise<string> {
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  const alphabet = "abcdefghijkmnpqrstuvwxyz23456789";
  let id = "";
  for (let i = 0; id.length < 10; i++) id += alphabet[digest[i] % 32];
  return id;
}

/** Counts a share against the address's hour, in this location's cache. */
async function allowed(from: string, ctx: ExecutionContext, origin: string): Promise<boolean> {
  const cache = (caches as unknown as { default: Cache }).default;
  const hour = Math.floor(Date.now() / 3_600_000);
  const key = new Request(`${origin}/__share-count/${encodeURIComponent(from)}/${hour}`);
  const hit = await cache.match(key);
  const count = hit ? Number(await hit.text()) : 0;
  if (count >= SHARES_PER_HOUR) return false;
  ctx.waitUntil(cache.put(key, new Response(String(count + 1), { headers: { "cache-control": "max-age=3600" } })));
  return true;
}

/** The replay's JSON: gzip'd, or plain, as the game reads both. */
async function readReplay(bytes: Uint8Array): Promise<{ header: Record<string, unknown>; end: Record<string, unknown>; ticks: unknown }> {
  let text: string;
  if (bytes[0] === 0x1f && bytes[1] === 0x8b) {
    const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip"));
    const reader = stream.getReader();
    const parts: Uint8Array[] = [];
    let total = 0;
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      total += value.length;
      if (total > MAX_JSON_BYTES) throw new Error("it unpacks too large");
      parts.push(value);
    }
    text = new TextDecoder().decode(await new Blob(parts).arrayBuffer());
  } else {
    text = new TextDecoder().decode(bytes);
  }
  const replay = JSON.parse(text);
  if (typeof replay !== "object" || !replay?.header || !replay?.end || !Array.isArray(replay.ticks)) throw new Error("it has no header, end or ticks");
  if (replay.header.format !== FORMAT) throw new Error(`it is format ${replay.header.format}, and this server reads format ${FORMAT}`);
  return replay;
}

const titleCase = (name: string) => name.split("_").map((word) => word.charAt(0).toUpperCase() + word.slice(1)).join(" ");

/** What the page shows, from the replay. */
export function factsOf(replay: { header: Record<string, unknown>; end: Record<string, unknown> }): ReplayFacts {
  const header = replay.header;
  const map = header.map as MapRef;
  let name = "Custom map";
  let picture = "social-preview.png";
  if (map === "Skirmish") [name, picture] = ["Skirmish", "maps/skirmish.png"];
  else if (map === "Playtest") name = "Playtest";
  else if ("Bundled" in map) {
    name = titleCase(String(map.Bundled.name));
    if (MAP_PICTURES.has(map.Bundled.name)) picture = `maps/${map.Bundled.name}.png`;
  } else if ("Generated" in map) [name, picture] = [`Generated ${titleCase(String(map.Generated.choices?.kind ?? "map"))}`, "maps/generate.png"];
  else if ("Campaign" in map) name = titleCase(String(map.Campaign.id));
  else if ("Scenario" in map) name = titleCase(String(map.Scenario.id));
  const players = (Array.isArray(header.players) ? header.players : []).slice(0, 8).map((player: { name?: unknown; team?: unknown }) => ({
    name: String(player.name ?? "").slice(0, 32),
    team: (player.team === "Red" ? "Red" : "Blue") as Team,
  }));
  const result = replay.end.result as { Winner?: Team } | "Draw" | null | undefined;
  const winner = result === "Draw" ? "Draw" : result?.Winner === "Blue" || result?.Winner === "Red" ? result.Winner : null;
  return {
    map: name.slice(0, 48),
    picture,
    per_team: Math.max(1, Math.min(4, Number(header.per_team) || 1)),
    players,
    ticks: Math.max(0, Number(replay.end.tick) || 0),
    winner,
    game_version: String(header.game_version ?? "").slice(0, 24),
    seed: Number(header.seed) || 0,
  };
}

/** GET /r/:id and /r/:id/replay.simreplay. */
export async function replayPage(parts: string[], env: ReplayEnv, origin: string, siteName: string): Promise<Response> {
  const id = parts[1] ?? "";
  if (!/^[a-z2-9]{10}$/.test(id) || parts.length > 3 || (parts.length === 3 && parts[2] !== "replay.simreplay")) return notFound(siteName);
  if (!env.REPLAYS) return notFound(siteName);
  const key = `r/${id}.simreplay`;
  if (parts.length === 3) {
    const object = await env.REPLAYS.get(key);
    if (!object) return notFound(siteName);
    return new Response(object.body, {
      headers: { "content-type": "application/octet-stream", "content-disposition": `attachment; filename="${id}.simreplay"`, "cache-control": "public, max-age=31536000, immutable", ...CORS },
    });
  }
  const object = await env.REPLAYS.head(key);
  if (!object) return notFound(siteName);
  let facts: ReplayFacts;
  try {
    facts = JSON.parse(object.customMetadata?.facts ?? "");
  } catch {
    return notFound(siteName);
  }
  return new Response(page(id, facts, origin, siteName), { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "public, max-age=3600" } });
}

const escape = (text: string) => text.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c] as string);

/** How long the match took, as m:ss or h:mm:ss. */
export function matchLength(ticks: number): string {
  const seconds = Math.floor(ticks / 10);
  const two = (n: number) => String(n).padStart(2, "0");
  return seconds >= 3600 ? `${Math.floor(seconds / 3600)}:${two(Math.floor(seconds / 60) % 60)}:${two(seconds % 60)}` : `${Math.floor(seconds / 60)}:${two(seconds % 60)}`;
}

/** The page's title, as a link preview shows it. */
export function titleOf(facts: ReplayFacts): string {
  const side = (team: Team) => facts.players.filter((player) => player.team === team).map((player) => player.name).join(" & ") || team;
  const sides = `${side("Blue")} vs ${side("Red")}`;
  const outcome = facts.winner === "Draw" ? "a draw" : facts.winner ? `${side(facts.winner)} won` : "unfinished";
  return `${facts.map} ${facts.per_team}v${facts.per_team}: ${sides}, ${outcome} (${matchLength(facts.ticks)})`;
}

function page(id: string, facts: ReplayFacts, origin: string, siteName: string): string {
  const title = titleOf(facts);
  const description = `Watch this ${matchLength(facts.ticks)} match replayed exactly in your browser: ${siteName} simulates every shot, so a replay is just the orders, played again.`;
  const address = `${origin}/r/${id}`;
  const picture = `${origin}/${facts.picture}`;
  const card = facts.picture === "social-preview.png" ? "summary_large_image" : "summary";
  const watch = `/?replay=${encodeURIComponent(`/r/${id}/replay.simreplay`)}`;
  const team = (which: Team) =>
    facts.players
      .filter((player) => player.team === which)
      .map((player) => `<li>${escape(player.name)}</li>`)
      .join("");
  const outcome = facts.winner === "Draw" ? "Draw" : facts.winner ? `${facts.winner} won` : "Unfinished";
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escape(title)} · ${escape(siteName)}</title>
<meta name="description" content="${escape(description)}">
<link rel="canonical" href="${escape(address)}">
<meta name="robots" content="noindex">
<meta property="og:type" content="video.other">
<meta property="og:site_name" content="${escape(siteName)}">
<meta property="og:url" content="${escape(address)}">
<meta property="og:title" content="${escape(title)}">
<meta property="og:description" content="${escape(description)}">
<meta property="og:image" content="${escape(picture)}">
<meta property="og:image:alt" content="The map, ${escape(facts.map)}">
<meta name="twitter:card" content="${card}">
<meta name="twitter:title" content="${escape(title)}">
<meta name="twitter:description" content="${escape(description)}">
<meta name="twitter:image" content="${escape(picture)}">
<link rel="icon" href="/thumbnail.png">
<style>
  :root { color-scheme: dark; --bg: #0b0d0c; --panel: #151916; --line: #2a302b; --text: #d8dcd5; --muted: #9aa197; --strong: #f3f4ef; --brass: #d1a54e; --ink: #1a1408; }
  body { margin: 0; background: var(--bg); color: var(--text); font: 16px/1.5 system-ui, sans-serif; }
  main { max-width: 720px; margin: 0 auto; padding: 40px 20px; }
  a.home { color: var(--muted); text-decoration: none; font-size: 14px; }
  .card { display: grid; grid-template-columns: 200px 1fr; gap: 24px; margin-top: 18px; padding: 22px; background: var(--panel); border: 1px solid var(--line); border-top: 2px solid var(--brass); border-radius: 12px; }
  .card img { width: 200px; height: 200px; object-fit: cover; image-rendering: pixelated; border-radius: 8px; background: #1b2418; }
  h1 { margin: 0 0 6px; font-size: 24px; color: var(--strong); }
  .facts { color: var(--muted); font-size: 14.5px; margin: 0 0 14px; }
  .sides { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; margin: 0 0 18px; }
  .sides h2 { margin: 0 0 4px; font-size: 13px; text-transform: uppercase; letter-spacing: 0.08em; }
  .sides ul { margin: 0; padding: 0; list-style: none; color: var(--strong); }
  .blue h2 { color: #7fb2ff; } .red h2 { color: #ff8f7f; }
  .actions { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }
  .button { display: inline-block; padding: 12px 26px; border-radius: 9px; font-weight: 600; text-decoration: none; }
  .primary { background: var(--brass); color: var(--ink); }
  .ghost { border: 1px solid var(--line); color: var(--strong); }
  .hint { color: var(--muted); font-size: 13px; margin-top: 16px; }
  kbd { font: 12px ui-monospace, monospace; color: var(--strong); border: 1px solid var(--line); border-bottom-width: 2px; border-radius: 4px; padding: 1px 5px; }
  @media (max-width: 560px) { .card { grid-template-columns: 1fr; } .card img { width: 100%; height: auto; aspect-ratio: 1; } }
</style>
</head>
<body>
<main>
  <a class="home" href="/">&larr; ${escape(siteName)}</a>
  <div class="card">
    <img src="/${escape(facts.picture)}" alt="The map, ${escape(facts.map)}">
    <div>
      <h1>${escape(facts.map)} ${facts.per_team}v${facts.per_team}</h1>
      <p class="facts">${escape(outcome)} &middot; ${matchLength(facts.ticks)} &middot; seed ${facts.seed} &middot; game version ${escape(facts.game_version)}</p>
      <div class="sides">
        <div class="blue"><h2>Blue</h2><ul>${team("Blue")}</ul></div>
        <div class="red"><h2>Red</h2><ul>${team("Red")}</ul></div>
      </div>
      <div class="actions">
        <a class="button primary" href="${escape(watch)}">Watch</a>
        <a class="button ghost" href="/r/${id}/replay.simreplay" download>Download</a>
      </div>
    </div>
  </div>
  <p class="hint">A replay plays the recorded orders through the same simulation, so it plays out exactly as it went. It needs the game version it was recorded with, or one with the same unit data. In the match, <kbd>V</kbd> switches whose sight, and <kbd>-</kbd> and <kbd>=</kbd> the speed.</p>
</main>
</body>
</html>`;
}

function notFound(siteName: string): Response {
  return new Response(
    `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>No such replay · ${escape(siteName)}</title><meta name="robots" content="noindex"></head><body style="background:#0b0d0c;color:#d8dcd5;font:16px system-ui,sans-serif;padding:40px"><h1>No such replay</h1><p>This link does not lead to a shared replay. <a style="color:#d1a54e" href="/">Go to ${escape(siteName)}</a></p></body></html>`,
    { status: 404, headers: { "content-type": "text/html; charset=utf-8" } },
  );
}

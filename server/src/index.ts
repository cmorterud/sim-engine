// The relay for online Calculus Belli matches. The website shares this Worker as static assets
// (wrangler.toml), and only /api/* reaches this code. Routes:
//
//   GET  /api/health                  is the relay up, and which protocol it speaks
//   GET  /api/matches                 matches waiting for players
//   POST /api/matches                 create one: { name?, settings }  ->  { id, ... }
//   GET  /api/matches/:id             one match's state
//   GET  /api/matches/:id/ws          the WebSocket a player plays through
//   GET  /api/host?settings=&name=     create a match and join it as its first player, in one
//                                     WebSocket, for clients with no HTTP client of their own
//   GET  /api/matches/:id/replay      the turn log so far, as a replay
//   GET  /api/world                   the world tally's totals and its last 24 hours, cached at
//                                     the edge for 10 s so that page views never reach the tally
//   POST /api/world/report            a match's running totals: { match, tick, totals }
//   GET  /api/world/report            the same as one message on a WebSocket, for the desktop
//                                     game, which has a WebSocket client and no HTTP one
//   POST /api/replays                 share a replay: its file's bytes  ->  { id, url }
//   GET  /api/replays/upload          the same as one binary message on a WebSocket, for the desktop
//   GET  /r/:id                       a shared replay's page, with its link preview
//   GET  /r/:id/replay.simreplay      a shared replay's file (src/replays.ts)
//
// Each match is its own Durable Object (src/match.ts); the list is one more (src/lobby.ts), and
// the world tally one more (src/world.ts). Shared replays are files in R2 (src/replays.ts).

import { Match, matchIdFor, type Env } from "./match";
import { Lobby } from "./lobby";
import { WorldTally, validReport } from "./world";
import { PROTOCOL, type MatchSettings } from "./protocol";
import { replayPage, shareRoute, type ReplayEnv } from "./replays";

export { Match, Lobby, WorldTally };

const CORS = {
  "access-control-allow-origin": "*",
  "access-control-allow-methods": "GET, POST, OPTIONS",
  "access-control-allow-headers": "content-type",
};

export default {
  async fetch(request: Request, env: Env & ReplayEnv & { SITE_NAME?: string }, ctx: ExecutionContext): Promise<Response> {
    if (request.method === "OPTIONS") return new Response(null, { headers: CORS });
    const url = new URL(request.url);
    const parts = url.pathname.split("/").filter(Boolean);
    if (parts[0] === "r" && request.method === "GET") return replayPage(parts, env, url.origin, env.SITE_NAME ?? "Calculus Belli");
    if (parts[0] !== "api") return json({ error: "not found" }, 404);
    if (parts[1] === "replays" && (parts.length === 2 || (parts.length === 3 && parts[2] === "upload"))) return shareRoute(request, env, ctx, url.origin);
    if (parts[1] === "health") return json({ ok: true, protocol: PROTOCOL });
    if (parts[1] === "host" && parts.length === 2) return host(request, url, env);
    if (parts[1] === "world" && parts.length === 2 && request.method === "GET") return world(url, env, ctx);
    if (parts[1] === "world" && parts[2] === "report" && parts.length === 3) return worldReport(request, env);
    if (parts[1] !== "matches") return json({ error: "not found" }, 404);
    const lobby = env.LOBBY.get(env.LOBBY.idFromName("lobby"));
    if (parts.length === 2 && request.method === "GET") return json(await lobby.list());
    if (parts.length === 2 && request.method === "POST") return create(request, env);
    const id = parts[2];
    if (!/^[a-z0-9]{6,16}$/.test(id)) return json({ error: "bad match id" }, 400);
    const match = env.MATCH.get(env.MATCH.idFromName(id));
    const action = parts[3] ?? "info";
    if (!["info", "ws", "replay"].includes(action) || parts.length > 4) return json({ error: "not found" }, 404);
    const response = await match.fetch(new Request(`https://match/${action}`, request));
    // A WebSocket upgrade goes back untouched; everything else gets CORS headers.
    if (response.webSocket) return response;
    return withCors(response);
  },
};

async function create(request: Request, env: Env): Promise<Response> {
  let body: { name?: string; settings?: MatchSettings };
  try {
    body = await request.json();
  } catch {
    return json({ error: "send JSON" }, 400);
  }
  const made = await makeMatch(env, body.name, body.settings);
  return made instanceof Response ? made : json(made.summary);
}

async function host(request: Request, url: URL, env: Env): Promise<Response> {
  let settings: MatchSettings | undefined;
  try {
    settings = JSON.parse(url.searchParams.get("settings") ?? "null");
  } catch {
    return json({ error: "settings must be JSON" }, 400);
  }
  const made = await makeMatch(env, url.searchParams.get("name") ?? undefined, settings);
  if (made instanceof Response) return made;
  return made.match.fetch(new Request("https://match/ws", request));
}

const WORLD_CACHE_SECONDS = 10;

/** The world tally, from the edge's cache when it is fresh. */
async function world(url: URL, env: Env, ctx: ExecutionContext): Promise<Response> {
  const key = new Request(`${url.origin}/api/world`);
  const cache = (caches as unknown as { default: Cache }).default;
  const hit = await cache.match(key);
  if (hit) return hit;
  const body = await env.WORLD.get(env.WORLD.idFromName("world")).read();
  const response = json(body);
  response.headers.set("cache-control", `public, max-age=${WORLD_CACHE_SECONDS}`);
  ctx.waitUntil(cache.put(key, response.clone()));
  return response;
}

/** Counts a report, as an HTTP POST or as the one message on a WebSocket. */
async function worldReport(request: Request, env: Env): Promise<Response> {
  const from = request.headers.get("cf-connecting-ip") ?? "local";
  if (request.headers.get("upgrade") === "websocket") {
    const [client, server] = Object.values(new WebSocketPair());
    server.accept();
    server.addEventListener("message", async (event) => {
      let answer: unknown;
      try {
        answer = await countReport(JSON.parse(String(event.data)), from, env);
      } catch {
        answer = { error: "send JSON" };
      }
      server.send(JSON.stringify(answer));
      server.close(1000, "counted");
    });
    return new Response(null, { status: 101, webSocket: client });
  }
  if (request.method !== "POST") return json({ error: "POST a report" }, 405);
  let report: unknown;
  try {
    report = await request.json();
  } catch {
    return json({ error: "send JSON" }, 400);
  }
  const answer = await countReport(report, from, env);
  return json(answer, "error" in answer ? 400 : 200);
}

async function countReport(report: unknown, from: string, env: Env): Promise<object> {
  if (!validReport(report)) return { error: "a report is { match, tick, totals: { built, destroyed, commanders, missiles } }" };
  // An online match's report counts only while the relay knows the match as being played.
  if (report.match.startsWith("m:")) {
    const match = env.MATCH.get(env.MATCH.idFromName(report.match.slice(2)));
    const info = await match.fetch(new Request("https://match/info"));
    const phase = info.ok ? ((await info.json()) as { phase?: string }).phase : undefined;
    if (phase !== "running" && phase !== "ended") return { error: "no such match being played" };
  }
  return env.WORLD.get(env.WORLD.idFromName("world")).report(report, from);
}

/** Creates a match and lists it, or says why it cannot. */
async function makeMatch(env: Env, name: string | undefined, settings: MatchSettings | undefined) {
  if (!settings || !Number.isSafeInteger(settings.seed) || typeof settings.version !== "string" || !(settings.per_team >= 1 && settings.per_team <= 4)) {
    return json({ error: "settings need a whole-number seed, a version and per_team from 1 to 4" }, 400);
  }
  const id = matchIdFor();
  const match = env.MATCH.get(env.MATCH.idFromName(id));
  const title = String(name ?? "Open match").slice(0, 48);
  const response = await match.fetch(new Request("https://match/init", { method: "POST", body: JSON.stringify({ id, name: title, settings }) }));
  if (!response.ok) return withCors(response);
  const summary = (await response.json()) as { phase: string; players: unknown[]; capacity: number };
  const lobby = env.LOBBY.get(env.LOBBY.idFromName("lobby"));
  await lobby.update({ id, name: title, phase: summary.phase, players: summary.players.length, capacity: summary.capacity, settings, created_at: Date.now() });
  return { match, summary };
}

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json", ...CORS } });
}

function withCors(response: Response): Response {
  const copy = new Response(response.body, response);
  for (const [key, value] of Object.entries(CORS)) copy.headers.set(key, value);
  return copy;
}

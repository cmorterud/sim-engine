// The relay for online sim-engine matches. Routes:
//
//   GET  /api/health                  is the relay up, and which protocol it speaks
//   GET  /api/matches                 matches waiting for players
//   POST /api/matches                 create one: { name?, settings }  ->  { id, ... }
//   GET  /api/matches/:id             one match's state
//   GET  /api/matches/:id/ws          the WebSocket a player plays through
//   GET  /api/matches/:id/replay      the turn log so far, as a replay
//
// Each match is its own Durable Object (src/match.ts); the list is one more (src/lobby.ts).

import { Match, type Env } from "./match";
import { Lobby } from "./lobby";
import { PROTOCOL, type MatchSettings } from "./protocol";

export { Match, Lobby };

const CORS = {
  "access-control-allow-origin": "*",
  "access-control-allow-methods": "GET, POST, OPTIONS",
  "access-control-allow-headers": "content-type",
};

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    if (request.method === "OPTIONS") return new Response(null, { headers: CORS });
    const url = new URL(request.url);
    const parts = url.pathname.split("/").filter(Boolean);
    if (parts[0] !== "api") return json({ error: "not found" }, 404);
    if (parts[1] === "health") return json({ ok: true, protocol: PROTOCOL });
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
  const settings = body.settings;
  if (!settings || typeof settings.seed !== "number" || typeof settings.version !== "string" || !(settings.per_team >= 1 && settings.per_team <= 4)) {
    return json({ error: "settings need a seed, a version and per_team from 1 to 4" }, 400);
  }
  const id = matchId();
  const match = env.MATCH.get(env.MATCH.idFromName(id));
  const name = String(body.name ?? "Open match").slice(0, 48);
  const response = await match.fetch(new Request("https://match/init", { method: "POST", body: JSON.stringify({ id, name, settings }) }));
  if (response.ok) {
    const summary = (await response.clone().json()) as { phase: string; players: unknown[]; capacity: number };
    const lobby = env.LOBBY.get(env.LOBBY.idFromName("lobby"));
    await lobby.update({ id, name, phase: summary.phase, players: summary.players.length, capacity: summary.capacity, settings, created_at: Date.now() });
  }
  return withCors(response);
}

/** A short id for links: 10 characters from a 31-letter alphabet without look-alikes. */
function matchId(): string {
  const alphabet = "abcdefghjkmnpqrstuvwxyz23456789";
  const bytes = crypto.getRandomValues(new Uint8Array(10));
  return Array.from(bytes, (b) => alphabet[b % alphabet.length]).join("");
}

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json", ...CORS } });
}

function withCors(response: Response): Response {
  const copy = new Response(response.body, response);
  for (const [key, value] of Object.entries(CORS)) copy.headers.set(key, value);
  return copy;
}

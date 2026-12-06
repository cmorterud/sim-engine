// Shared replays under `wrangler dev`, with its local R2: a replay shared gets a link, the same
// replay shared again gets the same link, its page carries the link preview and plays it, its
// file comes back byte for byte, and what is not a replay is refused. Run with `npm test`.

import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { gzipSync } from "node:zlib";
import { test, before, after } from "node:test";
import assert from "node:assert/strict";

const PORT = Number(process.env.REPLAYS_PORT) || 8890 + Math.floor(Math.random() * 100);
const BASE = `http://127.0.0.1:${PORT}`;
let dev;

before(async () => {
  if (process.env.REPLAYS_PORT) return;
  mkdirSync(new URL("../../dist", import.meta.url), { recursive: true });
  dev = spawn("npx", ["wrangler", "dev", "--port", String(PORT), "--ip", "127.0.0.1", "--persist-to", `.wrangler/test-${PORT}`], { stdio: ["ignore", "pipe", "pipe"], detached: true, env: { ...process.env, WRANGLER_SEND_METRICS: "false" } });
  let log = "";
  dev.stdout.on("data", (d) => (log += d));
  dev.stderr.on("data", (d) => (log += d));
  for (let i = 0; i < 120; i++) {
    try {
      if ((await fetch(`${BASE}/api/health`)).ok) return;
    } catch {}
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
  throw new Error(`wrangler dev did not start:\n${log}`);
});

after(() => dev && process.kill(-dev.pid, "SIGTERM"));

/** A replay file as the game writes one (crates/sim-core/src/replay.rs), gzip'd JSON. */
function replay(seed = 7) {
  const json = {
    header: { format: 1, game_version: "0.1.0", units_hash: 123, seed, map: { Bundled: { name: "highland" } }, per_team: 1, fog: true, players: [{ slot: 0, name: "Player", team: "Blue" }, { slot: 1, name: "Red <AI>", team: "Red" }] },
    ticks: [{ tick: 3, commands: [] }],
    checksums: [1, 2],
    end: { tick: 14230, checksum: null, result: { Winner: "Blue" } },
  };
  return gzipSync(Buffer.from(JSON.stringify(json)));
}

const post = (body) => fetch(`${BASE}/api/replays`, { method: "POST", body });

test("a shared replay gets a link, and the same replay the same link", async () => {
  const bytes = replay();
  const first = await post(bytes);
  assert.equal(first.status, 200, await first.clone().text());
  const { id, url } = await first.json();
  assert.match(id, /^[a-z2-9]{10}$/);
  // wrangler dev answers as the custom domain (wrangler.toml), so only the path is checked.
  assert.ok(url.endsWith(`/r/${id}`), url);
  const again = await (await post(bytes)).json();
  assert.equal(again.id, id);
  const other = await (await post(replay(8))).json();
  assert.notEqual(other.id, id);
});

test("its page carries the link preview and plays it, and its file comes back whole", async () => {
  const bytes = replay(9);
  const { id } = await (await post(bytes)).json();
  const page = await fetch(`${BASE}/r/${id}`);
  assert.equal(page.status, 200);
  const html = await page.text();
  assert.match(html, /<meta property="og:title" content="Highland 1v1: Player vs Red &lt;AI&gt;, Player won \(23:43\)">/);
  assert.match(html, /<meta property="og:image" content="https?:\/\/[^"]+\/maps\/highland.png">/);
  assert.ok(html.includes(`href="/?replay=${encodeURIComponent(`/r/${id}/replay.simreplay`)}"`), "Watch plays it in the game");
  assert.ok(!html.includes("<AI>"), "names are escaped");
  const file = await fetch(`${BASE}/r/${id}/replay.simreplay`);
  assert.equal(file.status, 200);
  assert.deepEqual(Buffer.from(await file.arrayBuffer()), bytes);
});

test("the desktop shares through a WebSocket", async () => {
  const bytes = replay(10);
  const socket = new WebSocket(`ws://127.0.0.1:${PORT}/api/replays/upload`);
  socket.binaryType = "arraybuffer";
  const answer = await new Promise((resolve, reject) => {
    socket.addEventListener("open", () => socket.send(bytes));
    socket.addEventListener("message", (event) => resolve(JSON.parse(event.data)));
    socket.addEventListener("error", reject);
  });
  assert.match(answer.id, /^[a-z2-9]{10}$/);
  assert.equal(answer.id, (await (await post(bytes)).json()).id);
});

test("what is not a replay is refused, and an unknown link is a 404", async () => {
  assert.equal((await post("hello")).status, 400);
  assert.equal((await post(gzipSync(Buffer.from('{"header":{"format":2},"end":{},"ticks":[]}')))).status, 400);
  assert.equal((await fetch(`${BASE}/r/abcdefghij`)).status, 404);
  assert.equal((await fetch(`${BASE}/r/../api/health`)).status, 200, "paths are normalised before they reach the Worker");
  assert.equal((await fetch(`${BASE}/r/bad`)).status, 404);
});

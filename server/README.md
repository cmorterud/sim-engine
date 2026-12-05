# Online match relay

Online matches are deterministic lockstep: every player's machine runs the whole simulation, and
this relay only passes orders between them. It is a Cloudflare Worker with two kinds of Durable
Object:

- **Match** (`src/match.ts`), one per match. It holds each player's WebSocket and closes a turn
  every 100 ms (one simulation tick), stamping each order with its sender's slot and sending the
  turn to everyone. It keeps the turn log, so a player who drops can come back and catch up, and
  the log downloads as a replay. Every 100 ticks the players send a world checksum, and the match
  tells everyone if they disagree.
- **Lobby** (`src/lobby.ts`), one in all, listing matches that are waiting for players.

The game's half is `src/net/` in the Rust crate. The message types are in `src/protocol.ts` and
`src/net/protocol.rs`; change both together.

## Deploying it to your Cloudflare account

You need Node.js 20 or later. Durable Objects with SQLite storage work on the free Workers plan.

```sh
cd server
npm install
npx wrangler login     # opens a browser to sign in to Cloudflare
npx wrangler deploy    # prints the relay's address, https://sim-engine-multiplayer.<you>.workers.dev
```

Then play with `--online <that address>` (below). Nothing else needs configuring: there are no
secrets, keys or environment variables.

## Playing through it

Desktop, one player hosts and the other joins with the id the host's terminal prints:

```sh
sim-engine --online https://sim-engine-multiplayer.<you>.workers.dev --host --map stillwater --name Cody
sim-engine --online https://sim-engine-multiplayer.<you>.workers.dev --join <id> --name Sam
```

The host's `--map`, `--seed`, `--teams` and `--fog` set the match. In the browser, the same as page
parameters: `?online=<address>&host&map=stillwater`, which shows a link to send to the other player
(`?online=<address>&join=<id>`). The host plays Blue and the second player Red.

Both players need the same build: the relay turns away a client whose game version or unit data
differ from the host's. Builds that differ only in code show up as an "out of sync" warning.

## Running it locally

```sh
cd server
npm install
npx wrangler dev                     # the relay at http://127.0.0.1:8787
npm test                             # two fake clients play through it (starts its own wrangler dev)
npm run check                        # type check
```

With `wrangler dev` running, the Rust side's end-to-end test plays two real clients through it:

```sh
RELAY_URL=http://127.0.0.1:8787 cargo test --release --test online_test
```

## Routes

| Route | What it does |
| --- | --- |
| `GET /api/health` | Whether the relay is up, and its protocol version |
| `GET /api/matches` | Matches waiting for players |
| `POST /api/matches` | Make a match: `{ name?, settings }` |
| `GET /api/matches/:id` | One match's state |
| `GET /api/matches/:id/ws` | The WebSocket a player plays through |
| `GET /api/matches/:id/replay` | The turn log so far, as a replay |
| `GET /api/host?settings=&name=` | Make a match and join it in one WebSocket |

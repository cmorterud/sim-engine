# The website and the online match relay

One Cloudflare Worker serves both, at https://calculusbelli.com: the website's files are static
assets (trunk's build in `../dist`, see `[assets]` in `wrangler.toml`), and only `/api/*` runs the
relay's code. One address means the game in the browser reaches the relay with no other domain to
trust, and a player's saved settings and replays stay with the one site.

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

## Deploying it

CI deploys it on each push to `main`, once every required check passes (the Publish job in
`.github/workflows/ci.yml`): it builds the site into `dist/`, then runs `npx wrangler deploy` here.
That needs two repository secrets, set once in the repository's Settings > Secrets and variables >
Actions:

- `CLOUDFLARE_API_TOKEN`: a token made from the "Edit Cloudflare Workers" template, with the
  calculusbelli.com zone included (it adds the custom domain on the first deploy).
- `CLOUDFLARE_ACCOUNT_ID`: the account's id, shown on the Workers & Pages overview.

By hand, with Node.js 20 or later (Durable Objects with SQLite storage work on the free Workers
plan), after building the site into `../dist` (`trunk build --release --public-url /`, then
`cargo run --example site -- dist`):

```sh
cd server
npm install
npx wrangler login     # opens a browser to sign in to Cloudflare
npx wrangler deploy    # serves https://calculusbelli.com, and https://calculus-belli.<you>.workers.dev
```

### Shared replays: the R2 bucket (once, by hand)

Shared replays (`src/replays.ts`) are kept in an R2 bucket called `calculus-belli-replays`,
bound as `REPLAYS` in `wrangler.toml`. Until it exists, CI publishes without that binding and
the Share button says sharing is off. To turn it on:

1. In the Cloudflare dashboard, open **R2 Object Storage**. The first time, R2 asks you to
   accept its terms and add a payment method, even on the free tier (10 GB stored, 1 million
   uploads and 10 million reads a month free; a replay is about 50 KB).
2. **Create bucket**, named exactly `calculus-belli-replays`, location Automatic, storage class
   Standard. Leave public access off: the Worker serves the files.
3. Give the deploy token R2 access: **My Profile > API Tokens**, edit the token in the
   `CLOUDFLARE_API_TOKEN` secret, and add the permission **Account > Workers R2 Storage > Edit**.
4. Re-run the latest Publish job (or push to `main`). Its log no longer warns about the bucket.

Or from this folder: `npx wrangler login`, then `npx wrangler r2 bucket create calculus-belli-replays`
(step 3 is still needed for CI).

Then play with `--online https://calculusbelli.com` (below). The relay itself needs no secrets,
keys or environment variables.

## Playing through it

Desktop, one player hosts and the other joins with the id the host's terminal prints:

```sh
sim-engine --online https://calculusbelli.com --host --map stillwater --name Cody
sim-engine --online https://calculusbelli.com --join <id> --name Sam
```

The host's `--map`, `--seed`, `--teams` and `--fog` set the match. On the website, pick "Friends
online" on the setup page: it opens a waiting room with an invite link (`/#join=<id>`) to send. The
same as page parameters: `?online=<address>&host&map=stillwater&name=Cody` and
`?online=<address>&join=<id>&name=Sam`. The first seats are Blue and the rest Red. The match starts
once every seat is taken and everyone is ready, after a 3 s countdown; see docs/online-play.md.

Both players need the same build: the relay turns away a client whose game version or unit data
differ from the host's. Builds that differ only in code show up as an "out of sync" warning.

## Running it locally

```sh
cd server
npm install
mkdir -p ../dist                     # the site's files: empty is fine for the relay alone
npx wrangler dev                     # the relay at http://127.0.0.1:8787
npm test                             # two fake clients play through it (starts its own wrangler dev)
npm run check                        # type check
```

With `wrangler dev` running, the Rust side's end-to-end test plays two real clients through it:

```sh
RELAY_URL=http://127.0.0.1:8787 cargo test --release --test online_test
```

`npx wrangler dev --var COUNTDOWN_MS:300` shortens the start countdown for it.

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
| `GET /api/world` | The world tally's totals and its last 24 hours, cached at the edge for 10 s |
| `POST /api/world/report` | A match's running totals: `{ match, tick, totals }` |
| `GET /api/world/report` | The same, as the one message of a WebSocket (the desktop game) |
| `POST /api/replays` | Share a replay: the file's bytes, at most 2 MB, in; `{ id, url }` out. The same replay always gets the same link; 30 new shares an hour per address |
| `GET /api/replays/upload` | The same, as one binary message on a WebSocket (the desktop game) |
| `GET /r/:id` | A shared replay's page: link preview (title, map picture), the sides and result, Watch and Download |
| `GET /r/:id/replay.simreplay` | A shared replay's file, which Watch plays (`/?replay=/r/:id/replay.simreplay`) |

## The world tally

Four totals across every match anyone has played: units built, units destroyed, commanders
fallen, strategic missiles launched (`src/world.ts`, one Durable Object named "world"). The home
page shows them as odometers, and the match summary says what the match added.

A game reports its match's running totals every 5 minutes of play and once at the end
(`src/world_tally.rs`): matches against the AI, campaign levels and online matches, not
watched matches, replays, the tutorial or test runs. Players can turn it off in the game's
menu, under Sharing. Reports are cumulative, so a resend, or each player of an online match
reporting the same match (`m:<id>`), counts once. Each increase is capped at what a match could
make in the time it says has passed and in the time since it was first heard of, and each
address may send 20 reports a minute. Online reports count only for a match the relay knows.

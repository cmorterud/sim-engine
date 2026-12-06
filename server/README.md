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

Then play with `--online https://calculusbelli.com` (below). The relay itself needs no secrets,
keys or environment variables.

## Playing through it

Desktop, one player hosts and the other joins with the id the host's terminal prints:

```sh
sim-engine --online https://calculusbelli.com --host --map stillwater --name Cody
sim-engine --online https://calculusbelli.com --join <id> --name Sam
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
mkdir -p ../dist                     # the site's files: empty is fine for the relay alone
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

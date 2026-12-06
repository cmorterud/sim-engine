# Online play

Online matches are lockstep: every player's machine runs the whole simulation from the same seed,
and a relay (server/, a Cloudflare Worker) passes orders between them. Nothing else crosses the
network, so a match costs a few hundred bytes a second per player. The full plan, with its
trade-offs and later phases, is in the project's "Online multiplayer plan" document.

## How a tick happens

1. The person clicks. The order goes to the relay at once, as `SimCommand` JSON.
2. Every 100 ms the relay closes a turn: the orders that arrived since the last one, each stamped
   with its sender's slot, in slot order and then the order each player sent them.
3. Every client runs tick N only once turn N has arrived (`net::lockstep`). Before applying a
   player's command it drops every unit that player does not own (`SimWorld::owned_by`), the same
   way on every machine. The simulation itself trusts the ids it is given.
4. A client that falls behind runs several ticks a frame to catch up (`driver::ticks_to_run`).

Input delay is half the round trip to the relay plus up to one turn: the click's marker and line
show at once, so it mostly goes unnoticed.

## Staying in step

Every 100 ticks each client sends `compute_checksum()`; the relay compares them and warns everyone
if they differ, and the game shows "Out of sync". Both players must run the same build: the relay
refuses a client whose game version or unit data (`build_version`) differ from the host's.

CI checks determinism across four native platforms and the browser's WebAssembly build (run by
wasmtime), so the web and desktop builds play the same match.

## Dropping out and coming back

A player whose connection drops gets back in by themselves: the game opens a new connection a few
times a second at first, then every 5 s, for up to 3 minutes, and says "Reconnecting" meanwhile.
The relay recognises them by the token it gave them (`welcome`), sends every turn they missed
(`catchup`), and the game runs those turns quickly to catch up.

The relay pauses the match for everyone else while they are away: a drop shorter than 2 s does not
pause (`PAUSE_GRACE_MS`), and after 60 s (`RECONNECT_WAIT_MS`) the match goes on without them,
their units standing idle until they return. The others see "Paused: waiting for Ben to
reconnect (0:42)" (`paused` and `resumed` messages).

Restarting the game, or reloading the page, during a match also takes the same seat again: the
game saves the seat (`net::Seat`) in `online-seat.json` on the desktop and in the browser's storage
on the web, and the host's page address changes to the match's join link so that a reload rejoins.

## The waiting room

A match starts only when every seat is taken and every player is ready (`ready`); the relay then
counts down 3 s (`countdown`, `COUNTDOWN_MS`) and anyone who un-readies or leaves stops the count.
On the web, picking "Friends online" on the setup page opens a waiting room: the seats, who is
ready, the invite link (`/#join=<id>`) and a Ready button. The invite link opens a page that says
whose match it is and on which map, asks for a name and joins. The desktop game is ready as soon as
it joins.

A player who leaves the waiting room gives up their seat at once; one whose connection drops keeps
it for 30 s (`WAITING_SEAT_MS`). New players take the lowest free seat, so the host is always Blue.

## Rematch

When the match ends, Rematch asks the relay for another match with the same players: it makes it
the first time anyone asks (sides swapped, seed plus one) and tells everyone (`rematch`), who see
"Cody wants a rematch". Each player's seat and token carry over, so joining it needs no new
handshake; the game reloads into its waiting room already ready.

## Not yet

Team matches with AI fill, and saving the online match's replay from the game.

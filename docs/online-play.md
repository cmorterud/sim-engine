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

CI checks determinism across four native platforms, but not yet in the browser, so play between
the web build and the desktop build is not yet guaranteed to stay in step.

## Not yet

Coming back after a disconnect (the relay already keeps the turn log and sends it to a player who
returns with their token), a lobby screen, team matches with AI fill, and saving the online match's
replay from the game.

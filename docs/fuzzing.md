# Match-wide rules and the order fuzzer

Bugs that reach play are usually a rule broken in a way no unit test looked for: the Strategic
Missile Submarine replacing the dock that built it, bombers stuck past the map's edge, guns holding
fire with an enemy in reach. Two tools look for them systematically.

## The rules (`crates/sim-core/src/invariants.rs`)

`Invariants::check(&world)` runs after a tick and reports every rule broken, with the tick and the
unit. It only reads the world, so a match plays exactly the same with the checks on. Today's rules:

| Rule | What must hold |
| :-- | :-- |
| `unit-list`, `index-lists` | The unit list, and the factory, structure and silo lists, are sorted and hold only live units |
| `fresh-ids` | A new unit's id is higher than any before it |
| `health` | Every live unit has health above zero and at most its maximum |
| `economy` | Mass and energy stay between zero and storage; demand met between 0 and 1 |
| `progress` | Construction and upgrade progress stay between 0 and 1 |
| `in-play` | Nothing is past the outer margin; nothing but aircraft is off the map |
| `aircraft-off-map` | No aircraft stays off the map for 60 s |
| `blueprint-change` | A unit only turns into what it upgrades to, never a structure into a unit |
| `ownership` | A unit changes hands only by being captured, and is on its owner's team |
| `commanders` | A player still in the match has a live commander of theirs |
| `weapon-idle` | No weapon sits loaded for 20 s with an enemy it can certainly hit within 3/4 of its reach (weapons never idle, 2026-11-28) |
| `match-result` | A result, once decided, does not change |

The weapon check is careful to count only targets any weapon of the right kind can hit: seen,
finished, not cloaked, not under the water, aircraft only while airborne at height (anti-air) or
landed (ground guns), with the ground clear for the shot. It leaves out aircraft, artillery,
missiles fired on order, and broadside guns.

To add a rule: add a `Rule` variant with its name, check it in `Invariants::check`, and add a test
in `crates/sim-core/tests/invariants_test.rs` that breaks it on purpose and sees it caught.

## Where the rules run

- **Every soak match**, every tick (`--soak`, the pull-request soak and the nightly soak). A match
  that breaks a rule fails the soak, and the log names the seed, tick and rule. The CI summary
  table has a "Rules broken" column.
- **The order fuzzer**, below.
- **Tests**: `an_ai_match_keeps_every_rule` and `a_fuzzed_match_keeps_every_rule_and_replays`.

## The order fuzzer (`crates/sim-core/src/fuzz.rs`)

An AI-vs-AI match, with random orders mixed into each player's own: about 12 a minute a player,
after the first two minutes. The orders are ones a player could give, to their own units: moves,
attack-moves, formation and faced moves, patrols, builds near builders, factory queues, cancels,
upgrades, Discharge, enhancements, transports loading and unloading, teleports, missiles,
self-destruct (rarely, and the commander almost never). They draw from a generator of their own
seeded from the match seed, so a fuzzed match is as deterministic as any other.

Each match fails on a broken rule, a panic in the simulation, or a replay that plays differently.

```
sim-engine --fuzz 40 --seed 1                       # 40 matches on the skirmish map
sim-engine --map stillwater --fuzz 12 --seed 1
sim-engine --map saddleback --teams 2v2 --fuzz 8
sim-engine --fuzz 1 --seed 6 --fuzz-ticks 30000     # one match, longer
```

A failure prints the seed, tick and rule, the command that plays the same match again, and saves
the replay to `fuzz-failures/`, which the game opens with `--replay <file>` to watch it happen.

CI runs it with the soak: 8 matches on a pull request, and at night 60 on the skirmish map, 15 on
each bundled map and 8 Saddleback 2v2s, from a seed that moves with the date. By hand:
`gh workflow run ci.yml -f run=fuzz -f fuzz_matches=120`.

## What it has found

- 2026-12-09: units given a queued move while walking to a transport came off it with an empty
  order queue, and the next tick panicked (fixed in `transport.rs`, test
  `a_move_queued_before_boarding_does_not_come_off_the_transport`).
- 2026-12-09 (first pull-request soak with the rules on): a ship's extra guns, its unit ordered
  onto a target behind a cliff, kept taking that target, found the shot blocked, and never fired
  at the enemies beside it (Scattered Isles seed 3). Fixed: an extra weapon passes over a blocked
  target for 5 s, as the main weapon already did (`ExtraWeapon::blocked`).
- 2026-12-09: a commander with a Discharge order its team could not store the energy for walked
  past enemies without firing its gun, forever. The design owner's call: the gun fires until the
  Discharge can (in reach, loaded, energy stored), and a Discharge the team cannot store the
  energy for is refused, or ends if the storage is lost.

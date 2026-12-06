# Adding a campaign level

A campaign level is a mission against a scripted enemy, written entirely in [`data/campaign.toml`](../data/campaign.toml). There is no code to write: the game builds the level's world from the file, and its director ([`crates/sim-core/src/campaign.rs`](../crates/sim-core/src/campaign.rs)) runs the enemy's script by giving ordinary commands, the same commands a player gives. That is why a level plays out the same way every time, and why a replay of one plays back.

The file's header lists every field. This page walks through writing a level from scratch, using the first level, *The Narrows*, as the example.

## 1. Pick a map and lay out the bases

A level is fought on a map that comes with the game (`highland`, `twin_passes`, `saddleback`, `stillwater`, `scattered_isles`). Coordinates are in world units, with +x east and +y north; one terrain cell is 20 units. To see a map from above with its deposits:

```sh
cargo run --release --example map_picture -- twin_passes twin_passes.ppm
```

The picture's rows run from y = 0 at the top, so north in the game is the bottom of the picture.

Each side lists what it starts with. A structure stands on the open ground nearest `at`, and an extractor on the deposit nearest `at`. If the map has no deposits where you want a base, add some with `deposits` (by cell). Units stand in a block `columns` wide, its first row centred on `at`.

```toml
[level.red]
commander = [15_300, 10_200]      # without one, the enemy can't be beaten by losing it
materiel = 500
energy = 8_000
units = [
    { unit = "land_factory_t1", at = [14_600, 9_700], tags = ["red_factories", "first_factory"] },
    { unit = "t1_point_defense", at = [12_950, 13_600], tag = "north_outpost" },
    { unit = "t1_light_walker", at = [12_500, 6_550], count = 6, columns = 3, tag = "first_probe" },
]
```

A `tag` names units for the objectives and the script. The enemy's commander is always tagged `commander`.

## 2. Name the places

Areas are the places the objectives point at and the script sends units to. Each shows on the ground and the minimap when an objective or a warning marks it.

```toml
[[level.area]]
id = "south_crossing"
name = "South crossing"
at = [7_700, 6_520]
radius = 750
```

## 3. Write the objectives

Primary objectives win the level once all are done; secondary ones are optional. An objective is given at the start, or `after` another objective or beat is done. Its goal is `destroy` (every unit with a tag), `have` (finished units of some kinds, anywhere or `in_area`), `reach` (units standing in an area) or `event` (a beat completes it).

```toml
[[level.objective]]
id = "take_outpost"
kind = "primary"
title = "Take the north outpost"
text = "Two point defenses and a radar guard the far end of the north causeway..."
goal = "destroy"
tag = "north_outpost"
area = "north_outpost"
after = "hold_south"
```

The player loses if their commander is destroyed.

## 4. Script the enemy

Beats are the steps of the enemy's script. Each says when it happens and what it does: radio lines, units for a factory to build, units to send somewhere, places to flash as a warning, event objectives to complete.

```toml
# A few units a minute, sent to gather at the muster.
[[level.beat]]
id = "garrison_builds"
when = { every = 60, from = 20, until = "break_garrison" }
queue = [{ factory = "first_factory", units = [["t1_medium_tank", 1], ["t1_light_walker", 1]], rally = "red_rally" }]

# Every five minutes, whatever has gathered goes over the south causeway.
[[level.beat]]
id = "wave_south"
when = { every = 300, from = 270, until = "break_garrison" }
send = [{ gathered = "red_rally", path = ["far_south", "south_crossing", "blue_base"], at_least = 4 }]
say = [{ who = "post", text = "Another wave coming over the south causeway." }]
alert = ["south_crossing"]
```

A beat whose sends find nobody waits, saying nothing, until they do: a wave with too few units gathered doesn't announce itself.

The enemy's factories build with its own economy, so a player who raids its extractors slows its waves. Keep that in mind when choosing how much to queue: the queue sets the pace while there is materiel to pay for it.

## 5. Check it

`cargo test --release --test campaign_test` checks every level: that every unit, tag, area, speaker and id it names exists, that every structure fits, that each tag names the units it should, and that the script plays through commands alone. Then play it: `--campaign --level <id>` on the desktop, `?campaign=<id>` in the browser.

To tune the pace without playing, run the level headless with the enemy's script against an idle player, or against the Easy skirmish AI playing your side, and watch the waves and objectives go by:

```sh
cargo run --release --example campaign_pace -- the_narrows idle 20
cargo run --release --example campaign_pace -- the_narrows ai 30
```

An idle player should lose (*The Narrows*: at about 11 minutes), and the Easy AI should be able to win (about 20).

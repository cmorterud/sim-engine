# Map files

A map file is a small TOML file that names a kind of map and its settings. The game generates
the map from it with whole-number math, so the same file makes the same map on every machine,
fair to every start. The named maps that come with the game are map files themselves:
[`data/maps/saddleback.toml`](../data/maps/saddleback.toml),
[`stillwater.toml`](../data/maps/stillwater.toml) and
[`scattered_isles.toml`](../data/maps/scattered_isles.toml).

## Playing one

* **In the browser:** on the setup page pick **Your own map file**, then choose the file. The page
  keeps it in the browser's storage, so the game's address (`?map=file`) plays it again after a
  reload. Under **Generate a map**, **Save as a map file** downloads the settings chosen there as
  a map file to keep or change by hand.
* **On the command line:** `cargo run --release -- --map path/to/my_map.toml`. Any `--map` that
  ends in `.toml` is read as a map file.

A file the generator cannot make is refused with what is wrong with it, before the match starts.

## What goes in one

```toml
id = "my_lake"          # a short name: letters, digits, _ and -
name = "My Lake"        # what the game calls it
kind = "central_lake"   # passes, central_lake, or islands
size_km = 15            # 5, 10, 15, or 20
players = 4             # starts: 2; 4 at 10 km and up; 8 at 20 km; a Passes map of 10 km or more also 6
seed = 7                # another seed makes another map of the same kind
resources = "rich"      # sparse, normal, or rich: deposits and vents
reclaim = "some"        # none, some, or lots: rock fields and woods
terrain = "hilly"       # flat, hilly, or rugged
water = "lots"          # central_lake and islands only: some or lots
# valleys = 3           # passes only: 1, 3, or 5 (1 or 3 at 5 km); 3 if left out (1 at 5 km)
```

The matches a map offers follow from `players`: 2 starts hold a 1v1, 4 a 2v2, 6 a 3v3 and 8 a
4v4. The checks are `MapSettings::from_file` in `crates/sim-core/src/sim/maps.rs`, with its tests.

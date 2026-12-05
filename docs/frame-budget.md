# Frame budget

How much drawing time each part of the picture may take, and how a change to the renderer is
checked against it. Everything here is about drawing only: nothing the renderer does changes
the simulation, so none of it can change a match.

## The target

A laptop's integrated graphics at 1080p holds 60 frames a second in a large late-game fight
with bloom off: 16.7 ms a frame. High quality and bloom may cost more; low quality must not.

| Pass | Share | About |
| --- | --- | --- |
| Terrain (ground, cliffs, shore) | 40% | 6.5 ms |
| Units, scenery, shadows, effects | 35% | 6 ms |
| Water | 15% | 2.5 ms |
| Overlays, interface, bloom when on | 10% | 1.5 ms |

The shares are what a new look is weighed against: a change that adds detail to units should
pay for itself inside the units' share, not borrow from the terrain's.

## Levels of detail

A shape is drawn in one of four ways by how large it is on screen, its size over its distance
from the eye (`src/render/pipeline.rs`):

| Level | From | What is drawn |
| --- | --- | --- |
| Full model | close | every part |
| Middle model | ratio 0.024, about 32 pixels across | every part but the fine ones: a part whose longest side is under 7% of the shape's (`FINE_PART`), such as an aerial, a rail, or a bolt head. Team colors, glowing parts, and muzzle flashes always stay |
| Far model | ratio 0.006 | a few boxes of the shape's bulk and colors |
| Dot | ratio 0.003 | the strategic icon |

Fine detail added to a model (panel parts, small fittings) is left out of the middle model on
its own, so it costs triangles only on units close enough to show it. Keep new small parts as
their own pieces (one builder call each) so that they are found as fine parts.

## Checking a change

The polish views (`data/polish_views.toml`) are the same moments of the same fights, bases, and
scenery every run. With `--landscape-frames <n>`, each view is also drawn n more times and the
time per frame is printed: the whole frame from start to finish, waited for (wall-clock), on
every adapter, and the graphics card's time per pass where the adapter can write timestamps
inside a pass. Apple GPUs (Metal on Apple Silicon) cannot, so a Mac prints the whole frame only:

    xvfb-run -a cargo run --release -- --polish out --landscape-frames 20

Run it on the branch and on main on the same machine and compare the passes. On the software
renderer (CI and cloud machines) the times are many times a real card's and are only good for
comparing one build with another; the units pass in `army`, `army_wide`, and `fleet` is the one
to watch for unit detail. A pull request that adds to the picture says what it costs there.

### Where the time goes, on any card

`--profile` breaks each view's frame down by the clock, which works on every adapter, Apple's
included, and prints one table at the end to paste:

    cargo run --release -- --polish out --profile
    cargo run --release -- --polish out --polish-only fleet,forest,air --profile

Each view is drawn 20 times (or `--landscape-frames n`) for each way of drawing it, every frame
submitted and waited for, and the median kept. `empty` is clearing, submitting and waiting
with nothing drawn. Then the scene's parts are added one at a time, in the order they are
drawn, and each column is what that part adds: `terrain`, `shadows` (battle scars and every
shadow), `near` (models at full detail), `distant` (middle and far models), `water`, `wakes`,
`smoke`, `domes`. They add up to `frame`. The parts stay in the game's one render pass: one
pass each would make a tiled card (Apple's) write the picture out and read it back every
time. The `-x` columns turn one feature off at a time and give what the whole frame saves:
`-scenery` (trees, rocks, boulders), `-lowq` (quality low: the cheaper foam, swell and ground
patterns), `-bloom` (only with `--bloom on`). A part under about 0.5 ms, or a small negative
one, is within the clock's noise.

On the software renderer, 2026-12-05, `fleet` spends most of its frame on its shield domes.

Times on the software renderer, 1440x900, 2026-12-05 (ms a frame):

| View | Terrain | Units | Water | Whole frame |
| --- | --- | --- | --- | --- |
| base | 106 | 7 | 0.2 | 126 |
| army | 129 | 15 | 10 | 172 |
| army_wide | 124 | 48 | 6 | 197 |
| army_close | 243 | 44 | 7 | 311 |
| fleet | 83 | 45 | 133 | 275 |
| coast | 111 | 42 | 17 | 225 |
| forest | 66 | 0.3 | 0.2 | 79 |

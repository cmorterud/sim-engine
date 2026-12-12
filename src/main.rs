//! Application entry point, window loop, and mode switch (headless vs windowed).
#![allow(clippy::disallowed_types)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use web_time::Instant;

use sim_engine::ai::{advance_ai_vs_ai, AiBrain, Difficulty};
use sim_engine::ai_strategy::Strategy;
use sim_engine::driver::{CommandSource, DriverOptions, DriverResult, SimDriver, TICK_DURATION};
use sim_engine::replay::{MapRef, Replay};
use sim_engine::sim_worker::MatchRecipe;
use sim_engine::audio::{self, AttackAlarm, SoundEngine};
use sim_engine::game_menu::{GameMenu, MenuAction, MenuOptions};
use sim_engine::settings::{self, Settings};
use sim_engine::input::feedback::{MarkerKind, OrderFeedback};
use sim_engine::input::hotkeys;
use sim_engine::input::orders::{
    assist_orders, attack_ground_orders, capture_orders, repair_orders, launch_orders, deposit_position, formation_commands, free_deposits, site_position, line_cells, mobile_units, move_orders, discharge_orders, pending_builds, queued_commands, spread_aircraft, PendingBuild, placement_cell, placement_is_valid, placement_target, right_click_orders, PlacementMap, RightClick,
};
use sim_engine::input::selection::{group_center, ControlGroups, Selection};
use sim_engine::math::fp::{Fp, Vec2Fp};
use sim_engine::net::lockstep::OnlineStatus;
use sim_engine::net::protocol::{build_version, MatchSettings};
use sim_engine::net::{Join, OnlineMatch};
use sim_engine::player_colors::{AllyColors, PlayerColors};
use sim_engine::render::camera::{Camera, HeightField};
use sim_engine::render::climate::Climate;
use sim_engine::render::flora::Flora;
use sim_engine::icons::ICON_ALTITUDE;
use sim_engine::render::instances::{self, InstanceBatches};
use sim_engine::render::links;
use sim_engine::render::pipeline::{FrameScene, Quality, Renderer, UiFrame};
use sim_engine::render::planetfall::{self, Planetfall};
use sim_engine::render::scene::{FrameInputs, MapFeatures, WorldScene};
use sim_engine::sim::blueprints::{BlueprintDb, BlueprintId};
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::{SimId, Team};
use sim_engine::sim::config::TERRAIN_CELL_UNITS;
use sim_engine::sim::scenario::{self, advance_scripted, MapSource, Scenario};
use sim_engine::sim::terrain::HEIGHT_FRAC_BITS;
use sim_engine::sim::world::{PlanStep, PlanStepKind, SensorRangeView, ShieldView, SimSnapshot, UnitPlanView};
use sim_engine::soak::run_soak_as;
use sim_engine::sim::components::BuildTask;
use sim_engine::ui::{self, ArmedOrder, DraggableOrder, OrderHandle, QuickSelectState, UiAction};
#[cfg(not(target_arch = "wasm32"))]
use winit::dpi::LogicalSize;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, Event, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::WindowBuilder;

const DEFAULT_SEED: u64 = 0x5EED_2026;
/// The team the person at this machine plays: Blue, unless an online match seats them on Red.
static PLAYER_TEAM_CODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

fn player_team() -> Team {
    if PLAYER_TEAM_CODE.load(std::sync::atomic::Ordering::Relaxed) == 1 {
        Team::Red
    } else {
        Team::Blue
    }
}

fn set_player_team(team: Team) {
    PLAYER_TEAM_CODE.store(u8::from(team == Team::Red), std::sync::atomic::Ordering::Relaxed);
}
/// How far the camera orbits for each pixel the mouse moves with Space held: across a wide
/// screen is most of a turn.
const ORBIT_RADIANS_PER_PIXEL: f64 = 0.004;
const ORBIT_DEGREES_PER_PIXEL: f64 = 0.08;
/// A press of Space shorter than this, with no orbit, is a tap.
const SPACE_TAP: Duration = Duration::from_millis(300);
/// Frames ignored at the start of a test run, while shaders and buffers warm up.
const WARMUP_FRAMES: usize = 120;
/// At 60 Hz, a frame interval this long means a vsync was missed. Intervals near
/// the nominal 16.67 ms carry timestamp jitter, so they cannot be compared directly.
const DROPPED_FRAME_MS: f64 = 25.0;
const STARTING_ALTITUDE: f64 = 900.0;
/// How close the camera can get in a skirmish. Stress test units are far smaller, and keep the camera's own limit.
const SKIRMISH_MIN_ALTITUDE: f64 = 130.0;
/// How high a watcher who sees everything starts, as a share of the highest the camera goes.
const WATCH_ALTITUDE_FRACTION: f64 = 0.55;

/// The soak's match for a seed, played out to the soak's time limit.
/// `--ai`'s value: a difficulty, and "turtle" for Normal playing the Turtle strategy, as it was
/// once a difficulty of its own.
fn parse_opponent(name: &str) -> Option<(Difficulty, Option<String>)> {
    match name {
        "turtle" => Some((Difficulty::Normal, Some("turtle".to_string()))),
        _ => Difficulty::from_name(name).map(|difficulty| (difficulty, None)),
    }
}

/// `--teams`' value, as players a side: "2v2" is 2.
fn parse_teams(name: &str) -> Option<usize> {
    let (a, b) = name.split_once('v')?;
    let (a, b): (usize, usize) = (a.parse().ok()?, b.parse().ok()?);
    (a == b && (1..=4).contains(&a)).then_some(a)
}

/// Whether `--strategy` may be this: a strategy's id, or "random".
fn is_strategy(name: &str) -> bool {
    name == "random" || Strategy::named(name).is_some()
}

/// The strategies' ids, for messages.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn strategy_names() -> String {
    Strategy::all().iter().map(|strategy| strategy.id.as_str()).collect::<Vec<_>>().join(", ")
}

const fn watch_source(seed: u64, per_team: usize, map_units: i32) -> CommandSource {
    CommandSource::AiVsAi { seed, ticks: sim_engine::soak::match_tick_limit(per_team, map_units) }
}

/// A map's file name as players see it: `twin_passes` as Twin Passes.
fn display_name(name: &str) -> String {
    name.split('_')
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
        })
        .collect::<Vec<_>>()
        .join(" ")
}
/// A Shift-press on an order's icon that moves less than this is only a click.
const MIN_ORDER_DRAG_PIXELS: f64 = 6.0;
/// How long the Shift view of everyone's orders takes to fade after letting go, in seconds.
const ORDERS_FADE_SECONDS: f64 = 1.0;

// The browser build takes its options from the page address instead.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
const USAGE: &str = "\
Usage: sim-engine [options]

  (no options)         Play a skirmish against the scripted AI
  --battle             Use the 5,000-unit stress test scenario instead of a skirmish
  --headless <ticks>   Run with no window, with AI or scripted orders, and print the checksum
  --autotest <secs>    Run the same thing in a window, sweep the zoom, print frame times,
                       and print the checksum
  --fast-forward <n>   With --autotest, run n ticks at full speed first, to test a later match
  --capture <dir>      With --autotest, save screenshots at several zoom levels
  --look-at <x>,<y>,<altitude>
                       With --autotest, hold the camera over this point at this altitude
                       instead of sweeping the zoom, and --capture a picture of the world
                       alone, without the interface, every twentieth of the run, named by
                       its tick
  --capture-ui         With --look-at, keep the interface in the pictures, as for a
                       campaign level's objectives and markers
  --soak <matches>     Play and replay AI-vs-AI matches, and report on the exit criteria
  --threads <n>        Threads for --soak and --fuzz (default 6)
  --fuzz <matches>     Play AI-vs-AI matches with random orders mixed into each player's,
                       checking every match-wide rule after every tick (docs/fuzzing.md),
                       from --seed, on --map and --teams. A failure prints the seed, tick
                       and rule, and saves a replay that plays the match to there
  --fuzz-ticks <n>     With --fuzz, the longest a match runs (default 18000, 30 minutes)
  --fuzz-out <dir>     With --fuzz, where failures' replays go (default fuzz-failures)
  --strategies <blue>,<red>
                       With --soak, the strategies Blue and Red play (default
                       balanced,balanced)
  --factions <blue>,<red>
                       The factions Blue's and Red's players are, in a match or a
                       --soak, by their ids in data/factions.toml (default
                       garrison,garrison)
  --balance            Measure the unit data with the balance harness's duels (BALANCE.md)
  --balance-derive <t1|t2|t3|t1-air|air-bases|counters|factions|quality|structures|battle-line|domains|list|enhancements|factories|sources|stat-sources|family <name>|unit <key>|experimental <key>>
                       Derive a tier of land units' numbers, or T1 air's, from
                       data/balance_targets.toml, priced by duels against the tiers below as
                       the unit data has them; with air-bases, the Mobile Flak's gun from
                       the escort rule at T2; with counters, the Torpedo Boat's and Torpedo
                       Bomber's costs from the duels they win; with structures, the closing
                       share a structure's reach is priced at, from the T3 point defense's
                       hold, and the point defenses' prices by it; with battle-line, the T3
                       air base and the navy base from the battle line; or, with domains, measure the
                       fights between land, air, navy, and hovercraft against [domains];
                       with list, print every unit's price by the ability price list against
                       its cost; with unit <key>, one unit's price, job by job; with
                       stat-sources, what sets each family of each unit's stats
                       (data/stat_sources.toml), and with family <name>, one family's sources
  --no-tick-gate       With --soak, report tick times without failing on them, for
                       shared machines such as CI runners
  --seed <number>      Scenario seed
  --sound-check        Play each sound in turn, and exit
  --teams <1v1|2v2|3v3|4v4>
                       Players a side (default 1v1): 2v2 puts an AI ally beside you, against
                       two AIs, on a map with team starts: saddleback, which also holds 3v3,
                       stillwater, or scattered_isles, which also holds 4v4
  --map <name>         Play on a map that comes with the game: highland, twin_passes, saddleback,
                       stillwater, or scattered_isles,
                       for any of the modes above, or playtest: a sandbox with 5 of every
                       unit and no commander, against two coastal bases that a turtling
                       AI holds; or a map file of your own, a path ending in .toml laid
                       out as data/maps' files are (docs/map-files.md)
  --generate <kind>    Play on a map made for the match: passes (a mountain range crossed by
                       valleys), central_lake (a lake ringed by land), or islands (a home
                       island each, and no land route). The same settings and map seed
                       always make the same map. Its settings, each optional:
                         --map-size <5|10|15|20>      km across (default 10)
                         --map-players <2|4|8>        starts: up to 2 at 5 km, 4 at 10 and
                                                      15 km, 8 at 20 km (default: up to 4)
                         --resources <sparse|normal|rich>
                         --reclaim <none|some|lots>   rock fields and woods
                         --terrain <flat|hilly|rugged>
                         --water <some|lots>          not for passes, which has none
                         --map-seed <number>          (default 1)
  --ai <easy|normal>   How well the AI opponent plays (default easy; normal in the
                       playtest). --ai turtle is normal with --strategy turtle
  --strategy <name>    What the AI opponent plays (data/ai_strategies.toml): balanced
                       (the default; turtle in the playtest), rush, tech, air, naval,
                       turtle, which builds up and defends and never attacks, or random
  --watch              Watch the AI-vs-AI match the soak plays for --map and --seed,
                       seeing everything. V switches to Blue's or Red's sight, - and =
                       change the speed, a tap of Space pauses, and Space held
                       with the mouse turns the camera
  --view <all|blue|red>  With --watch, whose sight to start with (default all)
  --online <address>   Play another person through the relay at this address
                       (server/README.md), with --host to make a match on --map,
                       --seed, --teams and --fog and wait for them, or --join <id>
                       to join theirs. --name <name> is what they see you as
  --replay <file>      Watch a saved replay (.simreplay). Every match you play is kept in
                       replays/ (Esc, Replays lists them); Ctrl+S stars it, or keeps a
                       watched match. With --headless, play it without a window and
                       check its checksums
  --record <file>      With --headless, save the AI match as a replay
  --fog <on|off>       Fog of war, for every team and the AI too (default on)
  --quality <low|high> How much the land and sea draw (default high; low in the browser)
  --bloom <on|off|both>     A soft glow around the brightest light: sun glints, fire, engine
                       lights. Costs the graphics card more (default off). F8 in the game.
                       --bloom both saves each picture of --landscape or --capture twice,
                       without it and with it (as name_bloom.bmp)
  --entrance <on|off>  The match's opening, planetfall: each commander comes down from orbit
                       in a drop pod while the camera follows. Any key or click skips it
                       (default on; off in test runs)
  --entrance-capture <dir>  Save every frame of the opening here, a fifteenth of a second
                       apart, then exit: for pictures of it
  --landscape <dir>    Save pictures of the map's land and sea, with no units or interface,
                       from fixed views picked from its heights, then exit
  --landscape-frames <n>  With --landscape or --polish, also draw each view n more times and
                       print how long each frame took, waited for, and each pass's time on
                       the graphics card where the adapter can tell
  --polish <dir>       Save pictures of the fixed polish views in data/polish_views.toml:
                       the same moments of the same fights, bases and scenery every run, with
                       units and effects but no interface, for comparing how the game looks
                       before and after a change (scripts/polish_pairs.py), then exit
  --polish-only <names>  With --polish, only these views, comma-separated
  --set-pieces <dir>   Save the frames of the set pieces in data/set_pieces.toml: staged
                       fights filmed along a fixed camera path, the same every run, for the
                       README's animations (scripts/set_pieces.sh), then exit
  --set-pieces-only <names>  With --set-pieces, only these, comma-separated
  --set-pieces-fps <n> With --set-pieces, frames a second of animation (20 if not given); a
                       low number gives a few stills along the path
  --set-pieces-size <w>x<h>  With --set-pieces, the frames' size in pixels (1440x900 if not
                       given); the camera frames the same view at any size of the same shape
  --profile            With --polish, also time each view's parts (terrain, shadows, units,
                       water, wakes, smoke, domes) and costly features by the clock, on any graphics
                       card, and print one table at the end (docs/frame-budget.md); draws
                       each way --landscape-frames times, 20 if not given
  --scenario <id>      Play a playtest scenario from data/scenarios.toml: a balance fight,
                       with Blue's units yours and Red's scripted (README, Playtest scenarios)
  --tutorial           Play the tutorial (data/tutorial.toml): short lessons on the controls,
                       the economy, what things cost, and counters
  --lesson <id>        With --tutorial, start at this lesson instead of the first
  --campaign           Play the campaign (data/campaign.toml): missions against a scripted
                       enemy, each with a base already standing on both sides
  --level <id>         With --campaign, play this level instead of the first

Controls:
  Left-drag or click   Select your units. A box over fighting units and engineers or
                       structures selects only the fighting units. The commander is left
                       out when other fighting units are in the box: click it, or box
                       it alone (or with only engineers), to select it
  Double-click         Select all your units of that type on screen
  Shift + click        Add a unit to the selection, or remove it
  Shift (hold)         Show every unit's pending orders
  Shift + drag         Add a box of units to the selection
  Right-click          Attack an enemy, assist or repair a friend, reclaim a wreck,
                       tree, or rock, move to the ground, or set a factory's rally point.
                       Builders assist what builds or upgrades (factories, silos,
                       extractors, radars) and repair everything else. With nothing
                       selected, centers the view on the spot, at the same zoom
  Shift + a factory unit  Queue 5 at a time, by button or key
  Shift + drag an icon Move an order or rally point somewhere else
  Shift + right-click  Queue the order after what the selection is already doing
  Hold right-click     On a move, hold the button: after a moment each unit's end spot shows,
                       lightly shaded. Drag the way the group should face there; it lines
                       up across that way and turns to face it. Let go to give the move,
                       or press Esc to drop it. Works for M, F and J clicks too
  Shift + left-click   Queue a structure, and keep placing
  Shift + left-drag    Queue a row of structures, and keep placing
  M, then left-click   Move there, whatever is under the cursor
  F, then left-click   Attack-move
  Y, then left-click   Assist a friendly unit: stay with it and protect it
  Alt + right-click    Attack-move
  Ctrl + right-click   Formation move: travel together at the slowest unit's pace.
                       Add Alt to attack-move. Command works too
  J, then left-click   Formation move. Hold Alt when clicking to attack-move
  I, then left-click   Attack ground: keep firing at a spot, even out of sight.
                       Shells that land on debris destroy it, and its materiel
  P, then left-click   Patrol there, from where the units are. Shift queues it after their
                       orders, and each further Shift-click adds a point to the loop
  P + right-click      Hold P: the first right-click patrols, the rest add points
  X                    Stop
  L, then left-click   Discharge an enemy with the commander
  L, then left-click   With missile launchers: launch at an enemy or a spot on the ground.
                       The button shows the missiles stowed and how many fit, as 2/5.
                       Right-clicking an enemy launches too
  O                    Pause or resume the selected factories and construction sites,
                       or switch a cloak on and off
  R, then click        Repair: the selected builders help finish what a friendly unit or
                       structure is building, upgrading or mending now, then stop
  Ctrl + C, then click Capture an enemy unit or structure with the selected builders.
                       Right-clicking an enemy with engineers alone does it too
  Ctrl + T, then click Teleport a commander with a teleporter. Command works too
  Ctrl + K             Self-destruct the selection in 5 seconds, or stop counting.
                       Command works too
  Ctrl + 1 to 0        Save the selection as a group, or clear it if nothing is selected.
                       Command works too
  1 to 0               Select that group, and press again quickly to jump the camera to it
  W E S D A Z C V     With builders: place a structure. Related ones share a key, and
                       pressing it again moves on to the next: W factories, E materiel,
                       S energy, D defenses and anti-air, A artillery and missiles,
                       Z radar and sonar, C shields and missile defense, V support
  N                    Mute or unmute
  F8                   Bloom on or off
  F9                   In a team match: each ally in their own color, or all
                       allies in one shared ally color
  - and =              Sound quieter and louder
  Space                Tap: jump to your commander. Hold and move the mouse:
                       turn the camera round the middle of the view; let go
                       and it looks as usual again
  Right-click a transport  With land units selected, board it
  Ctrl + U             Unload the selected transports where you click next
  Ctrl + A             Select all your units that fight, or all your units if none do
  Ctrl + P             Pause or resume the game. Orders given while paused wait for
                       it to resume. Command works too, and so does the Pause button
  Scroll               Zoom, towards the cursor
  Arrow keys           Pan
  Esc                  Cancel placement or attack-move, or clear the selection; with
                       nothing to cancel, open the menu (settings, save replay, leave)
  F10                  Open the menu

A marker and a line of text confirm each order. A click that shows nothing never reached
the game.";

#[derive(Default)]
struct Options {
    /// The relay to play an online match through, and whether to host one or which to join.
    online: Option<String>,
    host: bool,
    join: Option<String>,
    name: Option<String>,
    battle: bool,
    headless_ticks: Option<u32>,
    autotest_seconds: Option<u32>,
    fast_forward: u32,
    capture_dir: Option<PathBuf>,
    /// With --autotest, a fixed view to hold instead of the zoom sweep: where, and how high.
    look_at: Option<[f64; 3]>,
    /// With --look-at, keep the interface in the pictures.
    capture_ui: bool,
    soak: Option<u64>,
    /// Fuzzed matches to play (`sim_core::fuzz`), how long each may run, and where failures go.
    fuzz: Option<u64>,
    fuzz_ticks: Option<u32>,
    fuzz_out: Option<PathBuf>,
    /// Print the balance harness's measurements of today's unit data (BALANCE.md).
    balance: bool,
    /// Print T1 land's first-pass numbers, derived from the balance targets.
    balance_derive: Option<String>,
    threads: Option<usize>,
    no_tick_gate: bool,
    seed: Option<u64>,
    sound_check: bool,
    map: Option<PathBuf>,
    /// A map made for the match from these choices, instead of one that comes with the game.
    generate: Option<sim_engine::sim::maps::Choices>,
    /// How hard the AI opponent plays: easy unless asked otherwise.
    difficulty: Option<Difficulty>,
    /// What it plays, by its id in data/ai_strategies.toml, or "random": balanced unless asked.
    strategy: Option<String>,
    /// What Blue and Red play in a soak.
    soak_strategies: Option<[&'static Strategy; 2]>,
    /// Blue's and Red's factions (`--factions`, `?factions=`), by their keys in
    /// data/factions.toml: for a match against the AI, a watched match, or a soak.
    factions: Option<[String; 2]>,
    /// Players a side: 1, a 1v1, unless asked for a team match on a map with the starts for it.
    per_team: usize,
    /// Watch the soak's AI-vs-AI match for the map and seed instead of playing.
    watch: bool,
    /// Whose sight a watched match starts in: `None` for everything.
    view: Option<Team>,
    /// Play with fog of war turned off, for every team. It is on unless asked otherwise.
    no_fog: bool,
    /// Play a playtest scenario from data/scenarios.toml instead of a match.
    scenario: Option<String>,
    /// Watch a saved replay: a file on the desktop; in the browser, `upload` for the one the
    /// page was given, or the address of one.
    replay: Option<String>,
    /// With --headless, save the match as a replay here.
    record: Option<PathBuf>,
    /// Play the tutorial (data/tutorial.toml) instead of a match, from this lesson, or the first.
    tutorial: Option<Option<String>>,
    /// Play the campaign (data/campaign.toml) instead of a match, this level, or the first.
    campaign: Option<Option<String>>,
    /// How much the land and sea draw, if not the platform's default.
    quality: Option<Quality>,
    /// Whether a match opens with planetfall (`render::planetfall`), if said.
    entrance: Option<bool>,
    /// Save each frame of the opening here, then exit. Not in the browser.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    entrance_capture: Option<PathBuf>,
    /// Draw with bloom, which is off unless asked for (render/bloom.rs).
    /// In the browser, keep the simulation on the page's thread instead of in a worker.
    no_worker: bool,
    bloom: bool,
    /// Whether bloom was asked for or against (`--bloom`, `?bloom=`), rather than left to the
    /// player's settings.
    bloom_given: bool,
    /// Save each picture twice, without bloom and with it, for comparing (--bloom both).
    bloom_both: bool,
    /// Save pictures of the land and sea here, then exit. Not in the browser.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    landscape_dir: Option<PathBuf>,
    /// With `landscape_dir`, how many more times to draw each view to time it.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    landscape_frames: u32,
    /// Where to save the polish views (`run_polish`), and which of them, if not all. The
    /// browser has no files to save them to.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    polish_dir: Option<PathBuf>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    polish_only: Option<Vec<String>>,
    /// Where to save the set pieces' frames (`run_set_pieces`), which of them, and how many
    /// frames a second.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    set_pieces_dir: Option<PathBuf>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    set_pieces_only: Option<Vec<String>>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    set_pieces_fps: Option<f64>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    set_pieces_size: Option<[u32; 2]>,
    /// With `polish_dir`, also profile each view: what each part of the scene and each costly
    /// feature costs, by the clock, in one table at the end.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    profile: bool,
}

/// On or off, for --fog and ?fog=.
fn parse_switch(name: &str) -> Option<bool> {
    match name {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// A view by name, for --view and ?view=: everything, or one team's sight.
fn parse_view(name: &str) -> Option<Option<Team>> {
    match name {
        "all" => Some(None),
        "blue" => Some(Some(Team::Blue)),
        "red" => Some(Some(Team::Red)),
        _ => None,
    }
}

/// In the browser, options come from the page's address instead: `?map=highland`, `?seed=7`,
/// `?battle` for the stress test, and `?watch` with `&view=blue` to watch an AI match. `map=skirmish` is the generated map, as no map is. An
/// address without options shows the page's map choice (index.html), so the game waits.
#[cfg(target_arch = "wasm32")]
fn parse_options() -> Result<Option<Options>, String> {
    let mut options = Options::default();
    let search = web_sys::window().and_then(|window| window.location().search().ok()).unwrap_or_default();
    if search.trim_start_matches('?').is_empty() {
        return Ok(None);
    }
    let params = web_sys::UrlSearchParams::new_with_str(&search).map_err(|_| "the page address cannot be read".to_string())?;
    options.map = params.get("map").filter(|name| name != "skirmish").map(PathBuf::from);
    if params.get("map").as_deref() == Some("generate") {
        options.map = None;
        options.generate = Some(sim_engine::sim::maps::Choices {
            kind: params.get("kind").unwrap_or_default(),
            size_km: params.get("size").and_then(|size| size.parse().ok()),
            players: params.get("players").and_then(|players| players.parse().ok()),
            resources: params.get("resources"),
            reclaim: params.get("reclaim"),
            terrain: params.get("terrain"),
            water: params.get("water"),
            seed: params.get("mapseed").and_then(|seed| seed.parse().ok()),
        });
    }
    options.seed = params.get("seed").and_then(|seed| seed.parse().ok());
    options.battle = params.has("battle");
    if let Some(name) = params.get("ai") {
        (options.difficulty, options.strategy) = parse_opponent(&name).map_or((None, None), |(difficulty, strategy)| (Some(difficulty), strategy));
    }
    options.strategy = params.get("strategy").filter(|name| is_strategy(name)).or(options.strategy);
    options.per_team = params.get("teams").and_then(|name| parse_teams(&name)).unwrap_or(1);
    // Blue's and Red's factions, as `--factions`: a key that is not a faction leaves both the
    // Garrison Corps.
    options.factions = params.get("factions").and_then(|names| match names.split(',').collect::<Vec<_>>().as_slice() {
        [blue, red] if resolve_factions(Some(&[blue.to_string(), red.to_string()])).is_ok() => Some([blue.to_string(), red.to_string()]),
        _ => None,
    });
    options.watch = params.has("watch");
    options.online = params.get("online").filter(|address| !address.is_empty());
    options.host = params.has("host");
    options.join = params.get("join").filter(|id| !id.is_empty());
    options.name = params.get("name");
    options.view = params.get("view").and_then(|name| parse_view(&name)).flatten();
    options.no_fog = params.get("fog").and_then(|name| parse_switch(&name)) == Some(false);
    options.scenario = params.get("scenario");
    options.replay = params.get("replay");
    // `?tutorial` starts at the first lesson, and `?tutorial=<id>` at that one.
    options.tutorial = params.has("tutorial").then(|| params.get("tutorial").filter(|id| !id.is_empty()));
    // `?campaign` starts at the first level, and `?campaign=<id>` at that one.
    options.campaign = params.has("campaign").then(|| params.get("campaign").filter(|id| !id.is_empty()));
    options.quality = params.get("quality").and_then(|name| Quality::parse(&name));
    options.bloom = params.get("bloom").and_then(|name| parse_switch(&name)) == Some(true);
    options.bloom_given = params.get("bloom").and_then(|name| parse_switch(&name)).is_some();
    options.entrance = params.get("entrance").and_then(|name| parse_switch(&name));
    options.no_worker = params.get("worker").and_then(|name| parse_switch(&name)) == Some(false);
    Ok(Some(options))
}

/// In the browser, `?units` shows the unit database instead of a game: the page of every unit's
/// numbers, which the game writes from the blueprints built into it, the ones it plays with, so
/// that what the page says is what the game does. Whether it did.
#[cfg(target_arch = "wasm32")]
fn show_unit_database() -> bool {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return false;
    };
    let search = window.location().search().unwrap_or_default();
    let wanted = web_sys::UrlSearchParams::new_with_str(&search).is_ok_and(|params| params.has("units"));
    let Some(document) = window.document().and_then(|document| document.dyn_into::<web_sys::HtmlDocument>().ok()).filter(|_| wanted) else {
        return false;
    };
    let html = sim_engine::unit_database::page(&BlueprintDb::standard());
    if document.open().is_err() || document.write_1(&html).is_err() {
        log::error!("the unit database could not be written");
    }
    let _ = document.close();
    true
}

/// In the browser, `?scenarios` shows the playtest scenarios page instead of a game, written
/// from the scenarios and blueprints built into the game, the ones it plays. Whether it did.
#[cfg(target_arch = "wasm32")]
fn show_scenario_page() -> bool {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return false;
    };
    let search = window.location().search().unwrap_or_default();
    let wanted = web_sys::UrlSearchParams::new_with_str(&search).is_ok_and(|params| params.has("scenarios"));
    let Some(document) = window.document().and_then(|document| document.dyn_into::<web_sys::HtmlDocument>().ok()).filter(|_| wanted) else {
        return false;
    };
    let html = sim_engine::scenario_page::page(&sim_engine::sim::playtest_scenarios::all(), &BlueprintDb::standard());
    if document.open().is_err() || document.write_1(&html).is_err() {
        log::error!("the playtest scenarios page could not be written");
    }
    let _ = document.close();
    true
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_options() -> Result<Option<Options>, String> {
    let mut options = Options::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
        let number = |name: &str, text: String| text.parse::<u64>().map_err(|_| format!("{name} needs a number"));
        match arg.as_str() {
            "--battle" => options.battle = true,
            "--headless" => options.headless_ticks = Some(number("--headless", value("--headless")?)? as u32),
            "--autotest" => options.autotest_seconds = Some(number("--autotest", value("--autotest")?)? as u32),
            "--fast-forward" => options.fast_forward = number("--fast-forward", value("--fast-forward")?)? as u32,
            "--capture" => options.capture_dir = Some(PathBuf::from(value("--capture")?)),
            "--capture-ui" => options.capture_ui = true,
            "--look-at" => {
                let given = value("--look-at")?;
                let numbers: Vec<f64> = given.split(',').map(|part| part.trim().parse::<f64>()).collect::<Result<_, _>>().map_err(|_| format!("--look-at takes x,y,altitude, not {given}"))?;
                let [x, y, altitude] = numbers[..] else {
                    return Err(format!("--look-at takes x,y,altitude, not {given}"));
                };
                options.look_at = Some([x, y, altitude]);
            }
            "--soak" => options.soak = Some(number("--soak", value("--soak")?)?),
            "--fuzz" => options.fuzz = Some(number("--fuzz", value("--fuzz")?)?),
            "--fuzz-ticks" => options.fuzz_ticks = Some(u32::try_from(number("--fuzz-ticks", value("--fuzz-ticks")?)?).map_err(|_| "--fuzz-ticks is too large".to_string())?),
            "--fuzz-out" => options.fuzz_out = Some(PathBuf::from(value("--fuzz-out")?)),
            "--balance" => options.balance = true,
            "--balance-derive" => {
                let what = value("--balance-derive")?;
                options.balance_derive = Some(match what.as_str() {
                    "unit" => format!("unit {}", value("--balance-derive unit")?),
                    "family" => format!("family {}", value("--balance-derive family")?),
                    "experimental" => format!("experimental {}", value("--balance-derive experimental")?),
                    _ => what,
                });
            }
            "--threads" => options.threads = Some(number("--threads", value("--threads")?)? as usize),
            "--no-tick-gate" => options.no_tick_gate = true,
            "--seed" => options.seed = Some(number("--seed", value("--seed")?)?),
            "--sound-check" => options.sound_check = true,
            "--map" => options.map = Some(PathBuf::from(value("--map")?)),
            "--generate" => options.generate.get_or_insert_default().kind = value("--generate")?,
            "--map-size" => options.generate.get_or_insert_default().size_km = Some(number("--map-size", value("--map-size")?)? as u32),
            "--map-players" => options.generate.get_or_insert_default().players = Some(number("--map-players", value("--map-players")?)? as u32),
            "--map-seed" => options.generate.get_or_insert_default().seed = Some(number("--map-seed", value("--map-seed")?)?),
            "--resources" => options.generate.get_or_insert_default().resources = Some(value("--resources")?),
            "--reclaim" => options.generate.get_or_insert_default().reclaim = Some(value("--reclaim")?),
            "--terrain" => options.generate.get_or_insert_default().terrain = Some(value("--terrain")?),
            "--water" => options.generate.get_or_insert_default().water = Some(value("--water")?),
            "--ai" => {
                let (difficulty, strategy) = parse_opponent(&value("--ai")?).ok_or("--ai needs easy or normal, or turtle")?;
                options.difficulty = Some(difficulty);
                options.strategy = strategy.or(options.strategy.take());
            }
            "--teams" => {
                options.per_team = parse_teams(&value("--teams")?).ok_or("--teams needs 1v1, 2v2, 3v3, or 4v4")?;
            }
            "--strategies" => {
                let names = value("--strategies")?;
                let pair: Vec<Option<&'static Strategy>> = names.split(',').map(Strategy::named).collect();
                match pair.as_slice() {
                    [Some(blue), Some(red)] => options.soak_strategies = Some([blue, red]),
                    _ => return Err(format!("--strategies needs two of {}, with a comma between", strategy_names())),
                }
            }
            "--factions" => {
                let names = value("--factions")?;
                match names.split(',').collect::<Vec<_>>().as_slice() {
                    [blue, red] => options.factions = Some([blue.to_string(), red.to_string()]),
                    _ => return Err("--factions needs two factions from data/factions.toml, with a comma between, such as breakers,garrison".to_string()),
                }
            }
            "--strategy" => {
                let name = value("--strategy")?;
                if !is_strategy(&name) {
                    return Err(format!("--strategy needs one of {}, or random", strategy_names()));
                }
                options.strategy = Some(name);
            }
            "--watch" => options.watch = true,
            "--online" => options.online = Some(value("--online")?),
            "--host" => options.host = true,
            "--join" => options.join = Some(value("--join")?),
            "--name" => options.name = Some(value("--name")?),
            "--view" => options.view = parse_view(&value("--view")?).ok_or("--view needs all, blue, or red")?,
            "--bloom" => match value("--bloom")?.as_str() {
                "both" => (options.bloom, options.bloom_both, options.bloom_given) = (true, true, true),
                name => (options.bloom, options.bloom_given) = (parse_switch(name).ok_or("--bloom needs on, off, or both")?, true),
            },
            "--fog" => options.no_fog = !parse_switch(&value("--fog")?).ok_or("--fog needs on or off")?,
            "--entrance" => options.entrance = Some(parse_switch(&value("--entrance")?).ok_or("--entrance needs on or off")?),
            "--entrance-capture" => options.entrance_capture = Some(PathBuf::from(value("--entrance-capture")?)),
            "--landscape" => options.landscape_dir = Some(PathBuf::from(value("--landscape")?)),
            "--polish" => options.polish_dir = Some(PathBuf::from(value("--polish")?)),
            "--profile" => options.profile = true,
            "--polish-only" => options.polish_only = Some(value("--polish-only")?.split(',').map(str::to_string).collect()),
            "--set-pieces" => options.set_pieces_dir = Some(PathBuf::from(value("--set-pieces")?)),
            "--set-pieces-only" => options.set_pieces_only = Some(value("--set-pieces-only")?.split(',').map(str::to_string).collect()),
            "--set-pieces-size" => {
                let given = value("--set-pieces-size")?;
                let size = given.split_once('x').and_then(|(w, h)| Some([w.parse::<u32>().ok()?, h.parse::<u32>().ok()?])).filter(|[w, h]| (64..=8192).contains(w) && (64..=8192).contains(h));
                options.set_pieces_size = Some(size.ok_or("--set-pieces-size needs a size like 1920x1200")?);
            }
            "--set-pieces-fps" => options.set_pieces_fps = Some(value("--set-pieces-fps")?.parse::<f64>().ok().filter(|fps| *fps > 0.0).ok_or("--set-pieces-fps needs a number above 0")?),
            "--landscape-frames" => options.landscape_frames = number("--landscape-frames", value("--landscape-frames")?)? as u32,
            "--quality" => options.quality = Some(Quality::parse(&value("--quality")?).ok_or("--quality needs low or high")?),
            "--scenario" => options.scenario = Some(value("--scenario")?),
            "--replay" => options.replay = Some(value("--replay")?),
            "--record" => options.record = Some(PathBuf::from(value("--record")?)),
            "--tutorial" => options.tutorial = Some(options.tutorial.flatten()),
            "--lesson" => options.tutorial = Some(Some(value("--lesson")?)),
            "--campaign" => options.campaign = Some(options.campaign.flatten()),
            "--level" => options.campaign = Some(Some(value("--level")?)),
            "--help" | "-h" => return Err(USAGE.to_string()),
            other => return Err(format!("unknown option {other}\n\n{USAGE}")),
        }
    }
    Ok(Some(options))
}

/// The text of a map file (`MapSettings::from_file`), where `--map` names one: a path ending
/// in `.toml`. Nothing where it names a map that comes with the game.
#[cfg(not(target_arch = "wasm32"))]
fn map_file_text(name: &std::path::Path) -> Option<Result<String, String>> {
    let is_file = name.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("toml"));
    is_file.then(|| std::fs::read_to_string(name).map_err(|error| format!("the map file {} cannot be read: {error}", name.display())))
}

/// The storage key the page keeps a picked map file under.
#[cfg(target_arch = "wasm32")]
const MAP_FILE_KEY: &str = "sim-engine-map-file";

/// In the browser, `?map=file` plays the map file the player picked on the page, which keeps
/// it in the browser's storage (index.html), so that reloading plays it again.
#[cfg(target_arch = "wasm32")]
fn map_file_text(name: &std::path::Path) -> Option<Result<String, String>> {
    (name.to_str() == Some("file")).then(|| {
        web_sys::window()
            .and_then(|window| window.local_storage().ok().flatten())
            .and_then(|storage| storage.get_item(MAP_FILE_KEY).ok().flatten())
            .ok_or_else(|| "no map file was picked: pick one on the setup page".to_string())
    })
}

/// The frame rate, the last tick's time and what draws, as `window.simEngineStats` on the page,
/// for measuring the browser build from outside (a test script, or the console).
#[cfg(target_arch = "wasm32")]
fn publish_frame_stats(fps: f64, tick_ms: f64, tick: u32, backend: wgpu::Backend) {
    let stats = js_sys::Object::new();
    let backend = match backend {
        wgpu::Backend::BrowserWebGpu => "webgpu",
        wgpu::Backend::Gl => "webgl2",
        _ => "other",
    };
    for (key, value) in [("fps", fps.into()), ("tickMs", tick_ms.into()), ("tick", f64::from(tick).into()), ("backend", backend.into())] {
        let _ = js_sys::Reflect::set(&stats, &key.into(), &value);
    }
    let _ = js_sys::Reflect::set(&js_sys::global(), &"simEngineStats".into(), &stats);
}

/// The browser's simulation worker starts here (`sim_worker`), with the messages that came
/// while the game was loading.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn sim_worker_main(queued: js_sys::Array) {
    sim_engine::sim_worker::worker_main(queued);
}

/// Why a match cannot start, from options that ask for one that cannot be: a map or scenario
/// that does not exist, or a map that cannot be generated. In a terminal it is printed, and the
/// program exits failing. In the browser, where the page has already put up its loading line
/// and would show it for good, the reason goes on the page in its place.
fn cannot_start(message: &str) {
    println!("{message}");
    #[cfg(not(target_arch = "wasm32"))]
    std::process::exit(1);
    #[cfg(target_arch = "wasm32")]
    show_why_it_cannot_start(message);
}

/// The page's loading line (index.html, `#status`) replaced by why the game cannot start, and a
/// link back to the setup. The reason can quote the address, so it goes in as text, never markup.
#[cfg(target_arch = "wasm32")]
fn show_why_it_cannot_start(message: &str) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let Some(status) = document.get_element_by_id("status") else {
        return;
    };
    let shown = (|| {
        let reason = document.create_element("p")?;
        reason.set_text_content(Some(&format!("The game cannot start: {message}.")));
        let back = document.create_element("a")?;
        // The page without its options, at its match setup (#play).
        let page = web_sys::window().and_then(|window| window.location().pathname().ok()).unwrap_or_else(|| "./".into());
        back.set_attribute("href", &format!("{page}#play"))?;
        back.set_text_content(Some("Back to the setup"));
        let line = document.create_element("p")?;
        line.append_child(&back)?;
        // One block, so that the page's centering keeps the two lines together.
        let block = document.create_element("div")?;
        block.append_child(&reason)?;
        block.append_child(&line)?;
        status.set_text_content(None);
        status.append_child(&block)?;
        status.set_attribute("role", "alert")
    })();
    if shown.is_err() {
        log::error!("the game cannot start: {message}");
    }
}

fn main() {
    #[cfg(target_arch = "wasm32")]
    {
        console_error_panic_hook::set_once();
        let _ = console_log::init_with_level(log::Level::Warn);
        if show_unit_database() || show_scenario_page() {
            return;
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    env_logger::init();
    let options = match parse_options() {
        Ok(Some(options)) => options,
        // The page is asking which map to play.
        Ok(None) => return,
        Err(message) => {
            println!("{message}");
            #[cfg(target_arch = "wasm32")]
            show_why_it_cannot_start(&message);
            return;
        }
    };
    let seed = options.seed.unwrap_or(DEFAULT_SEED);
    let bundled = options.map.as_ref().and_then(|name| name.to_str()).and_then(sim_engine::sim::maps::bundled);
    let scenario = match options.scenario.as_deref() {
        None => None,
        Some(id) => match sim_engine::sim::playtest_scenarios::find(id) {
            Some(scenario) => Some(scenario),
            None => {
                let ids: Vec<String> = sim_engine::sim::playtest_scenarios::all().into_iter().map(|scenario| scenario.id).collect();
                return cannot_start(&format!("unknown scenario {id}: the scenarios are {}", ids.join(", ")));
            }
        },
    };
    // The tutorial's first lesson, or the one asked for.
    let tutorial_start = match &options.tutorial {
        None => None,
        Some(None) => Some(0),
        Some(Some(id)) => match sim_engine::sim::lessons::find(id) {
            Some(index) => Some(index),
            None => {
                let ids: Vec<String> = sim_engine::sim::lessons::all().into_iter().map(|lesson| lesson.id).collect();
                return cannot_start(&format!("unknown lesson {id}: the lessons are {}", ids.join(", ")));
            }
        },
    };
    // The campaign's first level, or the one asked for.
    let campaign_start = match &options.campaign {
        None => None,
        Some(None) => Some(0),
        Some(Some(id)) => match sim_engine::sim::campaign::position(id) {
            Some(index) => Some(index),
            None => {
                let ids: Vec<&str> = sim_engine::sim::campaign::all().iter().map(|level| level.id.as_str()).collect();
                return cannot_start(&format!("unknown campaign level {id}: the levels are {}", ids.join(", ")));
            }
        },
    };
    let generated = match options.generate.as_ref().map(sim_engine::sim::maps::MapSettings::chosen) {
        None => None,
        Some(Ok(settings)) => Some(settings),
        Some(Err(problem)) => return cannot_start(&format!("cannot generate that map: {problem}")),
    };
    let describe = |map: &sim_engine::sim::scenario::MapData| {
        let trees = map.scenery.iter().filter(|(kind, _)| *kind == sim_engine::sim::components::WreckKind::Tree).count();
        println!("map {}: {} km, {} materiel deposits, {} trees and {} rocks", map.name, map.map_units / 1024, map.deposits.len(), trees, map.scenery.len() - trees);
    };
    let map_source = match &options.map {
        _ if campaign_start.is_some() => MapSource::campaign(campaign_start.expect("just checked")),
        _ if tutorial_start.is_some() => MapSource::Lesson(Arc::new(sim_engine::sim::lessons::all().swap_remove(tutorial_start.expect("just checked")))),
        _ if scenario.is_some() => MapSource::Scenario(Arc::new(scenario.expect("just checked"))),
        _ if generated.is_some() => {
            let settings = generated.expect("just checked");
            let map = sim_engine::sim::maps::generate(&settings);
            println!(
                "generated: {} of {} km for {} players, {} resources, {} reclaim, {} terrain{}, map seed {}",
                settings.kind,
                settings.size_km,
                settings.players,
                settings.resources,
                settings.reclaim,
                settings.terrain,
                if settings.water.is_empty() { String::new() } else { format!(", {} water", settings.water) },
                settings.seed
            );
            describe(&map);
            MapSource::Map(Arc::new(map))
        }
        None => MapSource::Skirmish,
        Some(name) if name.to_str() == Some("playtest") => MapSource::Playtest,
        Some(name) if map_file_text(name).is_some() => {
            let settings = match map_file_text(name).expect("just checked").and_then(|text| sim_engine::sim::maps::MapSettings::from_file(&text)) {
                Ok(settings) => settings,
                Err(problem) => return cannot_start(&problem),
            };
            println!("map file: {} ({}), a {} map of {} km for {} players, map seed {}", settings.name, settings.id, settings.kind, settings.size_km, settings.players, settings.seed);
            let map = sim_engine::sim::maps::generate(&settings);
            describe(&map);
            MapSource::Map(Arc::new(map))
        }
        Some(_) if bundled.is_some() => {
            let map = bundled.expect("just checked");
            describe(&map);
            MapSource::Map(Arc::new(map))
        }
        Some(name) => {
            return cannot_start(&format!("unknown map {}: the maps are {}, and the playtest sandbox", name.display(), sim_engine::sim::maps::BUNDLED.join(", ")));
        }
    };
    // A team match, on a map with starts for that many a side (GAME_SPECIFICATION.md §17.2).
    let per_team = options.per_team.max(1);
    let map_source = match map_source.clone().teams(per_team) {
        Some(source) => source,
        None => {
            return cannot_start(&format!(
                "this map has no starts for {per_team}v{per_team}: Saddleback holds 2v2 and 3v3, Stillwater 2v2, Scattered Isles 2v2 and 4v4, and a generated map 2v2 with 4 starts and 4v4 with 8"
            ));
        }
    };
    let map_ref = map_ref_of(&options);
    if options.sound_check {
        sound_check();
        return;
    }
    if let Some(tier) = options.balance_derive.as_deref() {
        match tier {
            "t1" => sim_engine::balance::derive_t1_report(),
            "t2" => sim_engine::balance::derive_t2_report(),
            "t3" => sim_engine::balance::derive_t3_report(),
            "t1-air" => sim_engine::balance::derive_t1_air_report(),
            "air-bases" => sim_engine::balance::derive_air_bases_report(),
            "counters" => sim_engine::balance::derive_counters_report(),
            "factions" => sim_engine::factions::derive_factions_report(),
            "quality" => sim_engine::factions::derive_quality_report(),
            "structures" => sim_engine::balance::derive_structures_report(),
            "battle-line" => sim_engine::balance::derive_battle_line_report(),
            "domains" => sim_engine::balance::derive_domains_report(),
            "list" => sim_engine::price_list::list_report(&sim_engine::sim::blueprints::BlueprintDb::standard()),
            "enhancements" => sim_engine::price_list::enhancement_report(&sim_engine::sim::blueprints::BlueprintDb::standard()),
            "factories" => sim_engine::price_list::factory_report(&sim_engine::sim::blueprints::BlueprintDb::standard()),
            "sources" => sim_engine::price_list::sources_report(&sim_engine::sim::blueprints::BlueprintDb::standard()),
            "stat-sources" => sim_engine::stat_sources::sources_report(&sim_engine::sim::blueprints::BlueprintDb::standard(), None),
            other if other.starts_with("family ") => sim_engine::stat_sources::sources_report(&sim_engine::sim::blueprints::BlueprintDb::standard(), Some(&other["family ".len()..])),
            other if other.starts_with("experimental ") => sim_engine::experimentals::report(&other["experimental ".len()..]),
            other if other.starts_with("unit ") => sim_engine::price_list::unit_report(&sim_engine::sim::blueprints::BlueprintDb::standard(), &other["unit ".len()..]),
            other => println!("--balance-derive takes t1, t2, t3, t1-air, air-bases, counters, factions, quality, structures, battle-line, domains, list, enhancements, factories, sources, stat-sources, family <name>, unit <key>, or experimental <key>, not {other}"),
        }
        return;
    }
    if options.balance {
        sim_engine::balance::report(&std::sync::Arc::new(sim_engine::sim::blueprints::BlueprintDb::standard()));
        return;
    }
    if let Some(matches) = options.fuzz {
        let defaults = sim_engine::fuzz::FuzzSettings::default();
        let settings = sim_engine::fuzz::FuzzSettings { map: map_ref.clone(), per_team, max_ticks: options.fuzz_ticks.unwrap_or(defaults.max_ticks), ..defaults };
        let out = options.fuzz_out.clone().unwrap_or_else(|| PathBuf::from("fuzz-failures"));
        if !sim_engine::fuzz_runs::run_fuzz(options.seed.unwrap_or(1), matches, options.threads.unwrap_or(6), &settings, &out) {
            std::process::exit(1);
        }
        return;
    }
    if let Some(matches) = options.soak {
        let strategies = options.soak_strategies.unwrap_or([Strategy::balanced(); 2]);
        println!("strategies: blue {}, red {}", strategies[0].id, strategies[1].id);
        if map_source.per_team() > 1 {
            println!("teams: {0}v{0}", map_source.per_team());
        }
        let factions = match resolve_factions(options.factions.as_ref()) {
            Ok(factions) => factions,
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(2);
            }
        };
        if options.factions.is_some() {
            let db = BlueprintDb::standard();
            println!("factions: blue {}, red {}", db.faction(factions[0]).key, db.faction(factions[1]).key);
        }
        let mut report = run_soak_as(options.seed.unwrap_or(1), matches, options.threads.unwrap_or(6), &map_source, strategies, factions);
        if !report.print(!options.no_tick_gate) {
            std::process::exit(1);
        }
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let (Some(_), Some(path)) = (options.headless_ticks, &options.replay) {
        check_replay(path);
        return;
    }
    if let Some(ticks) = options.headless_ticks {
        let record = options.record.as_ref().map(|path| (path.as_path(), map_ref.clone()));
        run_headless(seed, ticks, options.battle, &map_source, !options.no_fog, record);
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(directory) = &options.polish_dir {
        run_polish(&options, directory);
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(directory) = &options.set_pieces_dir {
        run_set_pieces(&options, directory);
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(directory) = &options.landscape_dir {
        run_landscape(seed, &options, &map_source, directory);
        return;
    }
    if options.online.is_some() {
        let join = match online_join(seed, &options, per_team) {
            Ok(join) => join,
            Err(message) => return cannot_start(&message),
        };
        #[cfg(not(target_arch = "wasm32"))]
        play_online(options, &join);
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(play_online(options, join));
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(path) = &options.replay {
        let opened = std::fs::read(path).map_err(|error| format!("cannot read {path}: {error}")).and_then(|bytes| open_replay(&bytes));
        match opened {
            Ok((replay, source)) => pollster::block_on(run_windowed(replay.header.seed, options, source, replay.header.map.clone(), Some(replay), None)),
            Err(message) => cannot_start(&message),
        }
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    pollster::block_on(run_windowed(seed, options, map_source, map_ref, None, None));
    // The browser cannot block while the graphics device starts, so the game starts once it has.
    // A replay is fetched first, from the page (index.html, `simLoadReplay`).
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(async move {
        if let Some(which) = options.replay.clone() {
            match web_replay::load(&which).await.and_then(|bytes| open_replay(&bytes)) {
                Ok((replay, source)) => run_windowed(replay.header.seed, options, source, replay.header.map.clone(), Some(replay), None).await,
                Err(message) => cannot_start(&message),
            }
        } else {
            run_windowed(seed, options, map_source, map_ref, None, None).await;
        }
    });
}

/// Which online match to play: a new one on the chosen map, or the one with the id given.
fn online_join(seed: u64, options: &Options, per_team: usize) -> Result<Join, String> {
    if options.watch || options.battle || options.autotest_seconds.is_some() {
        return Err("an online match is played, not watched, scripted or tested".into());
    }
    match (&options.join, options.host) {
        (Some(id), false) => Ok(Join::Match(id.clone())),
        (None, true) => {
            if seed > (1 << 53) {
                return Err("an online match's seed must be at most 2^53".into());
            }
            let units_hash = BlueprintDb::standard().content_hash();
            Ok(Join::Host(MatchSettings { seed, map: map_ref_of(options), per_team, fog: !options.no_fog, version: build_version(units_hash) }))
        }
        _ => Err("--online needs either --host, to make a match, or --join <id>, to join one".into()),
    }
}

/// Connects, waits for the match to start, and plays it.
#[cfg(not(target_arch = "wasm32"))]
fn play_online(options: Options, join: &Join) {
    let server = options.online.clone().expect("checked by the caller");
    let name = options.name.clone().unwrap_or_else(|| "Player".into());
    let units_hash = BlueprintDb::standard().content_hash();
    println!("connecting to {server}");
    let online = match sim_engine::net::connect_and_wait(&server, join, &name, units_hash, saved_token(&server, join)) {
        Ok(online) => online,
        Err(message) => return cannot_start(&format!("the online match cannot start: {message}")),
    };
    save_seat(&online.seat());
    let map_source = match online.settings.map.resolve(online.settings.per_team) {
        Ok(source) => source,
        Err(message) => return cannot_start(&message),
    };
    println!("online match {} started: you are player {}", online.match_id, online.player.0 + 1);
    pollster::block_on(run_windowed(online.settings.seed, options, map_source, online.settings.map.clone(), None, Some(online)));
}

/// Connects, waits for the match to start, showing how the wait goes on the page, and plays it.
#[cfg(target_arch = "wasm32")]
async fn play_online(options: Options, join: Join) {
    use sim_engine::net::{Connecting, Step, Waiting};
    let server = options.online.clone().expect("checked by the caller");
    let name = options.name.clone().unwrap_or_else(|| "Player".into());
    show_status(&format!("Connecting to {server}…"));
    let mut connecting = match Connecting::start(&server, &join, &name, BlueprintDb::standard().content_hash(), saved_token(&server, &join)) {
        Ok(connecting) => connecting,
        Err(message) => return cannot_start(&format!("the online match cannot start: {message}")),
    };
    // The waiting room is the page's (index.html, `simOnlineLobby`), which keeps whether this
    // player is ready in `simOnlineReady`. Coming from a rematch is being ready already.
    let window = web_sys::window().expect("a page");
    if web_sys::Url::new(&window.location().href().unwrap_or_default()).is_ok_and(|url| url.search_params().has("ready")) {
        let _ = js_sys::Reflect::set(&window, &"simOnlineReady".into(), &true.into());
    }
    let mut told_ready = None;
    let online = loop {
        connecting = match connecting.poll() {
            Err(message) => {
                online_lobby(None);
                return cannot_start(&format!("the online match cannot start: {message}"));
            }
            Ok(Step::Started(online)) => break *online,
            Ok(Step::Waiting(mut connecting, news)) => {
                if let Some(Waiting::Joined { match_id, slot, players, capacity, countdown }) = news {
                    // Reloading the page comes back to this seat, not a new match.
                    if let Some(seat) = connecting.seat() {
                        save_seat(&seat);
                    }
                    let href = window.location().href().unwrap_or_default();
                    replace_page_address(&rejoin_link(&href, &match_id));
                    let origin = window.location().origin().unwrap_or_default();
                    let lobby = serde_json::json!({ "match_id": match_id, "slot": slot, "players": players, "capacity": capacity, "countdown": countdown, "invite": format!("{origin}/#join={match_id}") });
                    if !online_lobby(Some(&lobby.to_string())) {
                        let names: Vec<&str> = players.iter().map(|player| player.name.as_str()).collect();
                        show_status(&format!("Waiting for players: {} of {capacity} ({}). Send this link to your opponent: {}", players.len(), names.join(", "), join_link(&href, &match_id)));
                    }
                }
                let ready = js_sys::Reflect::get(&window, &"simOnlineReady".into()).ok().and_then(|value| value.as_bool()).unwrap_or(false);
                // Without the page's waiting room, joining is being ready.
                let ready = ready || !page_has_lobby();
                if told_ready != Some(ready) {
                    connecting.set_ready(ready);
                    told_ready = Some(ready);
                }
                connecting
            }
        };
        sleep_ms(50).await;
    };
    online_lobby(None);
    let map_source = match online.settings.map.resolve(online.settings.per_team) {
        Ok(source) => source,
        Err(message) => return cannot_start(&message),
    };
    show_status("Starting the match…");
    run_windowed(online.settings.seed, options, map_source, online.settings.map.clone(), None, Some(online)).await;
}

/// This page's address with `host` swapped for `join=<id>`, for the other player.
#[cfg(target_arch = "wasm32")]
fn join_link(href: &str, match_id: &str) -> String {
    let Ok(url) = web_sys::Url::new(&rejoin_link(href, match_id)) else { return String::new() };
    url.search_params().delete("name");
    url.href()
}

/// This page's address with `host` swapped for `join=<id>`, keeping this player's name: the
/// address to reload this match by.
#[cfg(target_arch = "wasm32")]
fn rejoin_link(href: &str, match_id: &str) -> String {
    let Ok(url) = web_sys::Url::new(href) else { return String::new() };
    let params = url.search_params();
    params.delete("host");
    params.set("join", match_id);
    url.href()
}

/// Whether the page has a waiting room to show (index.html's `simOnlineLobby`).
#[cfg(target_arch = "wasm32")]
fn page_has_lobby() -> bool {
    web_sys::window().and_then(|window| js_sys::Reflect::get(&window, &"simOnlineLobby".into()).ok()).is_some_and(|value| value.is_function())
}

/// Shows the waiting room on the page with this state (JSON), or hides it (`None`). False if
/// the page has none.
#[cfg(target_arch = "wasm32")]
fn online_lobby(state: Option<&str>) -> bool {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else { return false };
    let Some(show) = js_sys::Reflect::get(&window, &"simOnlineLobby".into()).ok().and_then(|value| value.dyn_into::<js_sys::Function>().ok()) else { return false };
    let argument = state.map_or(wasm_bindgen::JsValue::NULL, wasm_bindgen::JsValue::from_str);
    show.call1(&wasm_bindgen::JsValue::NULL, &argument).is_ok()
}

/// Where a match on this machine reports to the world tally: the page's own site in the
/// browser, the published site on the desktop.
fn tally_server() -> String {
    #[cfg(target_arch = "wasm32")]
    if let Some(origin) = web_sys::window().and_then(|window| window.location().origin().ok()) {
        return origin;
    }
    sim_engine::site::site().url.clone()
}

/// Changes the address bar without loading anything.
#[cfg(target_arch = "wasm32")]
fn replace_page_address(href: &str) {
    if let Some(history) = web_sys::window().and_then(|window| window.history().ok()) {
        let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(href));
    }
}

/// Where this player's last online seat is kept, so that restarting the game (or reloading the
/// page) during a match takes the same seat again: `online-seat.json` on the desktop, beside
/// replays/, and the browser's storage on the web.
#[cfg(not(target_arch = "wasm32"))]
const SEAT_FILE: &str = "online-seat.json";
#[cfg(target_arch = "wasm32")]
const SEAT_KEY: &str = "calculus-belli-online-seat";

fn save_seat(seat: &sim_engine::net::Seat) {
    let Ok(text) = serde_json::to_string(seat) else { return };
    #[cfg(not(target_arch = "wasm32"))]
    let _ = std::fs::write(SEAT_FILE, text);
    #[cfg(target_arch = "wasm32")]
    if let Some(storage) = web_sys::window().and_then(|window| window.local_storage().ok().flatten()) {
        let _ = storage.set_item(SEAT_KEY, &text);
    }
}

/// The saved token for joining this match again, if the last seat saved was in it.
fn saved_token(server: &str, join: &Join) -> Option<String> {
    let Join::Match(id) = join else { return None };
    #[cfg(not(target_arch = "wasm32"))]
    let text = std::fs::read_to_string(SEAT_FILE).ok()?;
    #[cfg(target_arch = "wasm32")]
    let text = web_sys::window()?.local_storage().ok()??.get_item(SEAT_KEY).ok()??;
    let seat: sim_engine::net::Seat = serde_json::from_str(&text).ok()?;
    (seat.server.trim_end_matches('/') == server.trim_end_matches('/') && seat.match_id == id.trim().to_lowercase()).then_some(seat.token)
}

#[cfg(target_arch = "wasm32")]
async fn sleep_ms(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// The page's loading line (index.html, `#status`) set to `message`.
#[cfg(target_arch = "wasm32")]
fn show_status(message: &str) {
    if let Some(status) = web_sys::window().and_then(|window| window.document()).and_then(|document| document.get_element_by_id("status")) {
        status.set_text_content(Some(message));
    }
}

/// What an online match's end needs: this player's seat (whose token also seats them in the
/// rematch), their slot and name, and the switch that asks the relay for a rematch.
struct OnlineEnd {
    seat: sim_engine::net::Seat,
    slot: u8,
    name: String,
    rematch: Arc<std::sync::atomic::AtomicBool>,
    /// Set once this player is on their way into the rematch.
    joining: std::cell::Cell<bool>,
}

/// The end of an online match: Rematch instead of Play again. The first to ask makes the
/// rematch (same map, sides swapped, a new seed) and goes into its waiting room; the others see
/// who wants it, and join with the same button.
fn online_match_end_window(ctx: &egui::Context, result: sim_engine::sim::world::MatchResult, player: Team, status: &OnlineStatus, end: &OnlineEnd, actions: &mut Vec<UiAction>) {
    use sim_engine::sim::world::MatchResult;
    let title = match result {
        MatchResult::Winner(team) if team == player => "Victory",
        MatchResult::Winner(_) => "Defeat",
        MatchResult::Draw => "Draw",
    };
    let asked: &[u8] = status.rematch.as_ref().map_or(&[], |(_, asked)| asked.as_slice());
    if let Some((match_id, _)) = &status.rematch {
        if asked.contains(&end.slot) && !end.joining.get() {
            end.joining.set(true);
            join_rematch(end, match_id);
        }
    }
    let others: Vec<&str> = asked.iter().filter(|&&slot| slot != end.slot).filter_map(|&slot| status.players.iter().find(|player| player.slot == slot)).map(|player| player.name.as_str()).collect();
    egui::Window::new(title).anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.label(match title {
            "Victory" => "The enemy commander has been destroyed.",
            "Defeat" => "Your commander has been destroyed.",
            _ => "Both commanders were destroyed.",
        });
        if !others.is_empty() {
            ui.label(format!("{} want{} a rematch.", others.join(" and "), if others.len() == 1 { "s" } else { "" }));
        }
        ui.horizontal(|ui| {
            if end.joining.get() || asked.contains(&end.slot) {
                ui.add_enabled(false, egui::Button::new("Joining the rematch…"));
            } else if ui.button("Rematch").on_hover_text("The same map and players, sides swapped, a new seed").clicked() {
                end.rematch.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            if ui.button("Save replay").clicked() {
                actions.push(UiAction::SaveReplay);
            }
        });
    });
}

/// Goes into the rematch's waiting room, ready: the page loads again with its join link, or the
/// desktop game starts again joining it. Either way the saved seat's token seats this player.
fn join_rematch(end: &OnlineEnd, match_id: &str) {
    let seat = sim_engine::net::Seat { server: end.seat.server.clone(), match_id: match_id.to_string(), token: end.seat.token.clone() };
    save_seat(&seat);
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = web_sys::window() {
        let href = window.location().href().unwrap_or_default();
        if let Ok(url) = web_sys::Url::new(&rejoin_link(&href, match_id)) {
            url.search_params().set("ready", "1");
            url.search_params().set("name", &end.name);
            let _ = window.location().set_href(&url.href());
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        // The same options, joining the rematch instead of hosting or joining the last match.
        let mut args: Vec<String> = Vec::new();
        let mut given = std::env::args().skip(1);
        while let Some(arg) = given.next() {
            match arg.as_str() {
                "--host" => {}
                "--join" | "--name" | "--seed" => {
                    given.next();
                }
                _ => args.push(arg),
            }
        }
        args.extend(["--join".to_string(), match_id.to_string(), "--name".to_string(), end.name.clone()]);
        match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(&args).spawn()) {
            Ok(_) => std::process::exit(0),
            Err(error) => eprintln!("cannot start the rematch: {error}; join it with --online {} --join {match_id}", end.seat.server),
        }
    }
}

/// A line at the top of the screen about an online match's connection, when there is
/// something to say: who has dropped out, a desync, or the end.
fn online_banner(ctx: &egui::Context, status: &OnlineStatus) {
    let away: Vec<&str> = status.players.iter().filter(|player| !player.connected).map(|player| player.name.as_str()).collect();
    let mut lines = Vec::new();
    if let Some(tick) = status.desync {
        lines.push((format!("Out of sync since {}:{:02}: the players' games no longer match", tick / 600, tick / 10 % 60), egui::Color32::from_rgb(255, 120, 100)));
    }
    let clock = |seconds: u64| format!("{}:{:02}", seconds / 60, seconds % 60);
    let now = web_time::Instant::now();
    if let Some(reason) = &status.ended {
        lines.push((format!("Online match over: {reason}"), egui::Color32::from_rgb(255, 200, 120)));
    } else if let Some(since) = status.reconnecting {
        lines.push((format!("Connection lost. Reconnecting… {}", clock(now.saturating_duration_since(since).as_secs())), egui::Color32::from_rgb(255, 200, 120)));
    } else if !status.paused_for.is_empty() {
        for (name, until) in &status.paused_for {
            let left = until.saturating_duration_since(now).as_secs();
            lines.push((format!("Paused: waiting for {name} to reconnect ({}). The match goes on without them after that.", clock(left)), egui::Color32::from_rgb(255, 200, 120)));
        }
    } else if !away.is_empty() {
        lines.push((format!("Disconnected: {}. Their units stand idle until they rejoin.", away.join(", ")), egui::Color32::from_rgb(255, 200, 120)));
    }
    if status.backlog > 5 {
        lines.push((format!("Catching up: {} turns behind", status.backlog), egui::Color32::LIGHT_GRAY));
    }
    if lines.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::new("online-banner")).anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 48.0)).interactable(false).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            for (text, color) in lines {
                ui.colored_label(color, text);
            }
        });
    });
}

/// The map the options choose, as settings that make it again, for a replay. A map file's
/// text goes in whole, so that the replay plays without the file. Options that do not make a
/// map, a bad map file among them, come out as the skirmish map; `main` has refused them already.
fn map_ref_of(options: &Options) -> MapRef {
    if let Some(level) = &options.campaign {
        let id = level.clone().unwrap_or_else(|| sim_engine::sim::campaign::all()[0].id.clone());
        return MapRef::Campaign { id };
    }
    match (&options.scenario, &options.generate, options.map.as_deref()) {
        (Some(id), _, _) => MapRef::Scenario { id: id.clone() },
        (None, Some(choices), _) => MapRef::Generated { choices: choices.clone() },
        (None, None, None) => MapRef::Skirmish,
        (None, None, Some(name)) if name.to_str() == Some("playtest") => MapRef::Playtest,
        (None, None, Some(name)) => match map_file_text(name) {
            Some(Ok(toml)) => MapRef::Custom { toml },
            Some(Err(_)) => MapRef::Skirmish,
            None => MapRef::Bundled { name: name.to_string_lossy().into_owned() },
        },
    }
}

/// A replay file read, checked that this game plays it, and kept for the rest of the run, with
/// its map.
fn open_replay(bytes: &[u8]) -> Result<(&'static Replay, MapSource), String> {
    let replay = Replay::from_bytes(bytes).map_err(|error| error.to_string())?;
    replay.scenario().map_err(|error| error.to_string())?;
    let source = replay.header.map.resolve(replay.header.per_team)?;
    // Watched until the program ends, and a watcher opens few.
    Ok((Box::leak(Box::new(replay)), source))
}

/// When `keep_in_vault` saves.
#[derive(Copy, Clone, PartialEq, Eq)]
enum VaultSave {
    /// When one is due: every so often while the match goes on, and once it ends.
    WhenDue,
    /// Now, if there is anything new: leaving, or starting again.
    Now,
    /// Now, starred: the person saved it.
    Star,
}

/// Keeps the match in the replay vault: on the desktop in replays/, in the browser in the
/// page's store. Where it went, or why it could not, or nothing when nothing was saved.
fn keep_in_vault(session: &mut Session, when: VaultSave) -> Option<Result<String, String>> {
    let driver = session.driver.as_ref()?;
    let recorder = session.vault.as_mut()?;
    let tick = session.current.tick;
    if when == VaultSave::Star {
        recorder.starred = true;
    } else if !recorder.due(tick, session.current.match_result.is_some(), when == VaultSave::Now) {
        return None;
    }
    let replay = driver.replay()?;
    let bytes = replay.to_bytes();
    let entry = recorder.entry(&replay, bytes.len() as u64);
    recorder.saved(replay.end.tick.max(tick), replay.end.result.is_some());
    #[cfg(not(target_arch = "wasm32"))]
    return Some(sim_engine::replay_vault::disk::save(&sim_engine::replay_vault::disk::folder(), entry, &bytes).map(|path| path.display().to_string()));
    #[cfg(target_arch = "wasm32")]
    return Some(sim_engine::replay_vault::web::save(&entry, &bytes).map(|()| entry.file));
}

/// Says why an automatic save to the vault failed, if it did.
fn report_vault(saved: Option<Result<String, String>>) {
    if let Some(Err(why)) = saved {
        eprintln!("the replay vault could not keep this match: {why}");
    }
}

/// Carries out what the person did in the replays list (the desktop's game menu).
fn vault_action(session: &mut Session, menu: &mut GameMenu, action: sim_engine::replay_vault::BrowserAction) {
    #[cfg(target_arch = "wasm32")]
    let _ = (session, menu, action);
    #[cfg(not(target_arch = "wasm32"))]
    {
        use sim_engine::replay_vault::{current_units, disk, BrowserAction};
        let dir = disk::folder();
        let current = session.vault.as_ref().map(|recorder| recorder.id.clone());
        let changed = match action {
            BrowserAction::Watch(id) => {
                report_vault(keep_in_vault(session, VaultSave::Now));
                let Some(entry) = disk::open(&dir).get(&id).cloned() else { return };
                watch_replay_file(&dir.join(entry.file));
                return;
            }
            BrowserAction::Star(id, starred) => {
                if let Some(recorder) = session.vault.as_mut().filter(|recorder| recorder.id == id) {
                    recorder.starred = starred;
                }
                disk::update(&dir, |vault| {
                    vault.star(&id, starred);
                    Vec::new()
                })
            }
            BrowserAction::Delete(id) => {
                // The match under way, deleted, stays deleted.
                if let Some(recorder) = session.vault.as_mut().filter(|recorder| recorder.id == id) {
                    recorder.automatic = false;
                    recorder.starred = false;
                }
                disk::update(&dir, |vault| vault.remove(&id).into_iter().collect())
            }
            BrowserAction::DeleteUnplayable => disk::update(&dir, |vault| vault.remove_unplayable(current_units())),
            BrowserAction::Share(id) => {
                let Some(entry) = disk::open(&dir).get(&id).cloned() else { return };
                let slot = menu.start_share(&id);
                let server = sim_engine::site::site().url.clone();
                std::thread::spawn(move || {
                    let result = std::fs::read(dir.join(&entry.file)).map_err(|error| error.to_string()).and_then(|bytes| disk::share(&server, &bytes));
                    if let Ok(link) = &result {
                        let _ = disk::update(&dir, |vault| {
                            vault.set_shared(&id, link);
                            Vec::new()
                        });
                    }
                    if let Ok(mut slot) = slot.lock() {
                        *slot = Some((id, result));
                    }
                });
                return;
            }
            BrowserAction::Keep(keep) => disk::update(&dir, |vault| {
                vault.keep = keep;
                vault.prune(current.as_deref())
            }),
        };
        match changed {
            Ok(vault) => menu.set_vault(vault),
            Err(why) => eprintln!("the replay vault could not change: {why}"),
        }
    }
}

/// Starts the game again watching a replay file, and closes this one.
#[cfg(not(target_arch = "wasm32"))]
fn watch_replay_file(path: &std::path::Path) {
    match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg("--replay").arg(path).spawn()) {
        Ok(_) => std::process::exit(0),
        Err(error) => eprintln!("cannot open {}: {error}; watch it with --replay {}", path.display(), path.display()),
    }
}

/// The page's side of replays (index.html): it reads one from the replay vault or an upload,
/// and fetches one by address.
#[cfg(target_arch = "wasm32")]
mod web_replay {
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::js_sys;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = simLoadReplay, catch)]
        fn sim_load_replay(which: &str) -> Result<js_sys::Promise, JsValue>;
    }

    /// The replay's bytes: `upload` for the one the page was given, `vault:<id>` for one in the
    /// replay vault, or else its address.
    pub async fn load(which: &str) -> Result<Vec<u8>, String> {
        let why = |error: JsValue| error.as_string().unwrap_or_else(|| format!("{error:?}"));
        let promise = sim_load_replay(which).map_err(why)?;
        let value = wasm_bindgen_futures::JsFuture::from(promise).await.map_err(why)?;
        Ok(js_sys::Uint8Array::new(&value).to_vec())
    }
}

/// The match for the seed, or the scripted battle, with fog of war on or off. The battle shows
/// everything either way.
/// Blue's and Red's factions from their keys in data/factions.toml: the Garrison Corps for both
/// when none are given.
fn resolve_factions(keys: Option<&[String; 2]>) -> Result<[sim_engine::sim::blueprints::FactionId; 2], String> {
    let Some(keys) = keys else { return Ok([sim_engine::sim::blueprints::FactionId::GARRISON; 2]) };
    let db = BlueprintDb::standard();
    let find = |key: &String| db.find_faction(key).ok_or_else(|| format!("--factions: no faction {key:?} in data/factions.toml"));
    Ok([find(&keys[0])?, find(&keys[1])?])
}

fn make_scenario(seed: u64, battle: bool, map: &MapSource, fog: bool) -> Scenario {
    if battle {
        scenario::default_battle(seed)
    } else {
        map.scenario(seed).with_fog_of_war(fog)
    }
}

fn run_headless(seed: u64, ticks: u32, battle: bool, map: &MapSource, fog: bool, record: Option<(&std::path::Path, MapRef)>) {
    let scenario = make_scenario(seed, battle, map, fog);
    let opening = scenario.opening_commands;
    let mut world = scenario.world;
    let mut brains: Vec<AiBrain> = (0..world.players.len()).map(|player| AiBrain::for_player(&world, sim_engine::sim::components::PlayerId(player as u8), seed, Difficulty::Normal, Strategy::balanced())).collect();
    let mut replay = record.as_ref().filter(|_| !battle).map(|(_, map_ref)| Replay::new(Replay::header_for(&world, seed, map_ref.clone(), map.per_team(), |slot| sim_engine::observer::default_name(&world.players, slot, false))));
    let started = Instant::now();
    while world.current_tick < ticks && world.match_result.is_none() {
        if battle {
            advance_scripted(&mut world, &opening, seed);
        } else if let Some(replay) = &mut replay {
            let commands = sim_engine::ai::ai_commands(&world, &mut brains);
            replay.record(world.current_tick, &commands);
            world.advance_tick(&commands.into_iter().map(|given| given.command).collect::<Vec<_>>());
            replay.after_tick(&world);
        } else {
            advance_ai_vs_ai(&mut world, &mut brains);
        }
    }
    if let (Some(mut replay), Some((path, _))) = (replay, record) {
        replay.finish(&world);
        let bytes = replay.to_bytes();
        match std::fs::write(path, &bytes) {
            Ok(()) => println!("replay saved: {} ({} KB, {} ticks with orders)", path.display(), bytes.len() / 1024, replay.ticks.len()),
            Err(error) => println!("cannot write {}: {error}", path.display()),
        }
    }
    println!(
        "headless: tick {} checksum {:016x} ({} units, {} projectiles, {:.2} ms per tick)",
        world.current_tick,
        world.compute_checksum(),
        world.units.len(),
        world.projectiles.len(),
        started.elapsed().as_secs_f64() * 1000.0 / f64::from(world.current_tick.max(1)),
    );
}

/// Plays a replay file without a window, checks every checksum, and exits with failure if it
/// cannot be read or plays out differently.
#[cfg(not(target_arch = "wasm32"))]
fn check_replay(path: &str) {
    let started = Instant::now();
    let checked = std::fs::read(path).map_err(|error| format!("cannot read {path}: {error}")).and_then(|bytes| Replay::from_bytes(&bytes).map_err(|error| error.to_string())).and_then(|replay| {
        let verdict = replay.verify().map_err(|error| error.to_string())?;
        Ok((replay, verdict))
    });
    match checked {
        Ok((replay, None)) => println!("replay: {} ticks, every checksum matches ({:.1} s)", replay.end.tick, started.elapsed().as_secs_f64()),
        Ok((_, Some(tick))) => {
            println!("replay: parts ways with the recording by tick {tick}");
            std::process::exit(1);
        }
        Err(why) => {
            println!("replay: {why}");
            std::process::exit(1);
        }
    }
}

/// What a test run measures and which screenshots it still owes.
struct Autotest {
    duration: Duration,
    started: Option<Instant>,
    frame_times: Vec<Duration>,
    /// Frame time with the wait for a drawable removed: the work this program actually does.
    work_times: Vec<Duration>,
    /// Frame time paired with altitude, for finding which zoom levels are slow.
    frames_by_altitude: Vec<(f64, Duration)>,
    capture_dir: Option<PathBuf>,
    capture_points: Vec<f64>,
    /// A fixed view held instead of the zoom sweep (`--look-at`).
    look_at: Option<[f64; 3]>,
    peak_projectiles: usize,
    peak_instances: usize,
}

impl Autotest {
    fn new(seconds: u32, capture_dir: Option<PathBuf>, look_at: Option<[f64; 3]>) -> Self {
        Self {
            duration: Duration::from_secs(u64::from(seconds)),
            started: None,
            frame_times: Vec::new(),
            work_times: Vec::new(),
            frames_by_altitude: Vec::new(),
            capture_dir,
            // Progress through the run at which to take screenshots: over the zoom sweep, or
            // every twentieth of the run from a fixed view.
            capture_points: if look_at.is_some() { (1..20).map(|step| f64::from(step) / 20.0).collect() } else { vec![0.02, 0.15, 0.22, 0.30, 0.42, 0.50] },
            look_at,
            peak_projectiles: 0,
            peak_instances: 0,
        }
    }

    /// Zooms from the minimum to the maximum altitude and back over the whole run.
    fn altitude_at(progress: f64, min_altitude: f64, max_altitude: f64) -> f64 {
        let sweep = 1.0 - (progress * 2.0 - 1.0).abs();
        (min_altitude.ln() + (max_altitude.ln() - min_altitude.ln()) * sweep).exp()
    }

    fn report(&mut self, result: DriverResult) {
        let mut times = self.frame_times.clone();
        times.sort_unstable();
        // The checksum says the match played, whether or not a frame was drawn in time.
        if times.is_empty() {
            println!("autotest: no frames recorded");
            println!("autotest: tick {} checksum {:016x}", result.tick, result.checksum);
            return;
        }
        let at = |percent: usize| times[(times.len() * percent / 100).min(times.len() - 1)].as_secs_f64() * 1000.0;
        let total: f64 = times.iter().map(Duration::as_secs_f64).sum();
        let average_fps = times.len() as f64 / total;
        let dropped = times.iter().filter(|time| time.as_secs_f64() * 1000.0 > DROPPED_FRAME_MS).count();
        let mut work = self.work_times.clone();
        work.sort_unstable();
        let work_p99 = work[(work.len() * 99 / 100).min(work.len() - 1)].as_secs_f64() * 1000.0;
        let verdict = |passed: bool| if passed { "PASS" } else { "FAIL" };
        println!("autotest: {} frames over {total:.1} s", times.len());
        println!("  average FPS {average_fps:.1}   limit 59.5: {}", verdict(average_fps >= 59.5));
        println!(
            "  frame interval p50 {:.2} ms   p99 {:.2} ms   max {:.2} ms   p99 limit {DROPPED_FRAME_MS:.0} ms: {}",
            at(50),
            at(99),
            times[times.len() - 1].as_secs_f64() * 1000.0,
            verdict(at(99) <= DROPPED_FRAME_MS),
        );
        println!("  dropped frames (over {DROPPED_FRAME_MS:.0} ms): {dropped}");
        println!("  work per frame p99 {work_p99:.2} ms   limit 16.70 ms: {}", verdict(work_p99 <= 16.7));
        let bands = [(0.0, 100.0), (100.0, 1_000.0), (1_000.0, 10_000.0), (10_000.0, f64::MAX)];
        for (low, high) in bands {
            let mut band: Vec<Duration> = self
                .frames_by_altitude
                .iter()
                .filter(|(altitude, _)| *altitude >= low && *altitude < high)
                .map(|(_, time)| *time)
                .collect();
            band.sort_unstable();
            if !band.is_empty() {
                let at = |percent: usize| band[(band.len() * percent / 100).min(band.len() - 1)].as_secs_f64() * 1000.0;
                println!("  altitude {low:>6.0}+  {:>5} frames   p50 {:>5.2} ms   p99 {:>5.2} ms", band.len(), at(50), at(99));
            }
        }
        println!("  peak {} instances, {} projectiles", self.peak_instances, self.peak_projectiles);
        println!("autotest: tick {} checksum {:016x}", result.tick, result.checksum);
    }
}

fn raw_to_world(raw: i32) -> f64 {
    f64::from(raw) / 4096.0
}

/// The parts of a scenario that never change, for drawing and placement previews.
struct MapInfo {
    heights: HeightField,
    map_units: f64,
    cells_per_side: u32,
    /// Terrain cells covered by walls: the lower corners for drawing, and sorted (y, x) for lookups.
    wall_cells: Vec<([f64; 2], f64)>,
    blocked_cells: Vec<(u32, u32)>,
    water_cells: Vec<(u32, u32)>,
    deposits: Vec<(u32, u32)>,
    vents: Vec<(u32, u32)>,
    blueprints: Arc<BlueprintDb>,
    fog_side: Option<usize>,
    /// Below this height, ground is drawn as water.
    water_level: f32,
    /// Whether any of the map is under water, which changes how amphibians route (`formation::arrival_spots`).
    has_water: bool,
    /// Where each kind of mover can go, to refuse attacks it could never carry out.
    reach: sim_engine::input::reach::ReachMap,
}

/// The colors a map is drawn in (render/climate.rs), by its name.
fn climate_of(source: &MapSource) -> Climate {
    match source {
        MapSource::Map(map) | MapSource::Teams(map, _) | MapSource::Campaign(_, map) => Climate::for_map(&map.name),
        MapSource::Skirmish | MapSource::Playtest | MapSource::Scenario(_) | MapSource::Lesson(_) => Climate::default(),
    }
}

/// What grows on a map, and what its rocks are like (render/flora.rs), by its name.
fn flora_of(source: &MapSource) -> Flora {
    match source {
        MapSource::Map(map) | MapSource::Teams(map, _) | MapSource::Campaign(_, map) => Flora::for_map(&map.name),
        MapSource::Skirmish | MapSource::Playtest | MapSource::Scenario(_) | MapSource::Lesson(_) => Flora::default(),
    }
}

fn read_map(scenario: &Scenario) -> MapInfo {
    let world = &scenario.world;
    let cell = f64::from(TERRAIN_CELL_UNITS);
    let heights = HeightField::new(
        world.terrain.samples_per_side(),
        world.terrain.heights().to_vec(),
        cell,
        1.0 / f64::from(1 << HEIGHT_FRAC_BITS),
    );
    let mut wall_cells = Vec::new();
    let mut blocked_cells = Vec::new();
    // Walls are drawn one terrain cell at a time, so that they follow the hills.
    for rect in &world.obstacles {
        let raw = |value: Fp| raw_to_world(value.to_bits());
        let mut y = (raw(rect.min.y) / cell).floor();
        while y * cell < raw(rect.max.y) {
            let mut x = (raw(rect.min.x) / cell).floor();
            while x * cell < raw(rect.max.x) {
                let top = heights.height_at((x + 0.5) * cell, (y + 0.5) * cell) + 1.0;
                wall_cells.push(([x * cell, y * cell], top));
                blocked_cells.push((y as u32, x as u32));
                x += 1.0;
            }
            y += 1.0;
        }
    }
    // Ground too steep or too deep to build on, from maps that have it.
    let cells = world.terrain.cells_per_side() as u32;
    for y in 0..cells {
        for x in 0..cells {
            if !world.terrain.cell_is_open(x, y) {
                blocked_cells.push((y, x));
            }
        }
    }
    blocked_cells.sort_unstable();
    blocked_cells.dedup();
    let water_cells: Vec<(u32, u32)> = (0..cells).flat_map(|y| (0..cells).map(move |x| (y, x))).filter(|&(y, x)| world.terrain.cell_is_navigable(x, y)).collect();
    MapInfo {
        reach: sim_engine::input::reach::ReachMap::new(&world.terrain),
        water_level: world.terrain.water_level().to_num::<f32>(),
        has_water: world.terrain.has_water(),
        map_units: f64::from(world.terrain.map_units()),
        cells_per_side: world.terrain.cells_per_side() as u32,
        wall_cells,
        blocked_cells,
        water_cells,
        deposits: world.deposits.clone(),
        vents: world.vents.clone(),
        blueprints: Arc::clone(&world.blueprints),
        fog_side: world.config.fog_of_war.then(|| world.visibility.side()),
        heights,
    }
}

impl MapInfo {
    /// What on the map the world scene draws every frame.
    fn features(&self, flora: Flora) -> MapFeatures {
        MapFeatures {
            flora,
            wall_cells: self.wall_cells.clone(),
            deposits: self.deposits.clone(),
            vents: self.vents.clone(),
            water: self.water(),
            water_level: f64::from(self.water_level),
            cell: f64::from(TERRAIN_CELL_UNITS),
        }
    }

    /// The water's height, if the map has any.
    fn water(&self) -> Option<f64> {
        (self.water_level > -1.0e5).then_some(f64::from(self.water_level))
    }

    fn placement_map(&self) -> PlacementMap<'_> {
        PlacementMap {
            cells_per_side: self.cells_per_side,
            blocked_cells: &self.blocked_cells,
            deposits: &self.deposits,
            vents: &self.vents,
            water_cells: &self.water_cells,
            blueprints: &self.blueprints,
        }
    }
}

/// Everything the window needs from the running simulation.
struct Session {
    /// Each player's color, given out before the match starts (`player_colors`).
    colors: PlayerColors,
    driver: Option<SimDriver>,
    previous: Arc<SimSnapshot>,
    current: Arc<SimSnapshot>,
    current_arrived: Instant,
    /// An online match's connection state; the clock then belongs to the relay.
    online: Option<Arc<std::sync::Mutex<OnlineStatus>>>,
    /// An online match's seat and rematch switch, for its end.
    online_end: Option<OnlineEnd>,
    /// Reports the match to the world tally, where it counts (`world_tally`).
    tally: Option<sim_engine::world_tally::Reporter>,
    /// Keeps the match in the replay vault as it is played (`replay_vault`).
    vault: Option<sim_engine::replay_vault::Recorder>,
}

/// What a recorded match is, for its replay's header.
#[derive(Clone)]
struct RecordAs {
    map: MapRef,
    seed: u64,
    per_team: usize,
    /// Whether player 0 is a person rather than an AI.
    human: bool,
    /// The map's name as the match shows it, for the replay vault's list.
    map_name: String,
}

impl Session {
    /// `recipe` is what built `scenario`, where it can be built again: in the browser, the
    /// match then runs in a worker, off the page's thread (`sim_worker`).
    fn start(scenario: Scenario, source: CommandSource, options: DriverOptions, record: Option<RecordAs>, recipe: Option<MatchRecipe>) -> Self {
        // A match the person plays is kept in the vault as it goes; a watched one once saved.
        let vault = record.as_ref().map(|record| sim_engine::replay_vault::Recorder::new(&record.map_name, record.per_team, record.human.then(|| scenario.world.players[0])));
        let header = record.map(|record| {
            let players = scenario.world.players.clone();
            Replay::header_for(&scenario.world, record.seed, record.map, record.per_team, |slot| if slot == 0 && record.human { "Player".to_string() } else { sim_engine::observer::default_name(&players, slot, false) })
        });
        let colors = PlayerColors::assign(&scenario.world.players);
        #[cfg(target_arch = "wasm32")]
        let driver = match recipe {
            Some(recipe) => SimDriver::start_in_worker(recipe, scenario, source, true, options, header),
            None => SimDriver::start_recorded(scenario, source, true, options, header),
        };
        #[cfg(not(target_arch = "wasm32"))]
        let driver = {
            let _ = recipe;
            SimDriver::start_recorded(scenario, source, true, options, header)
        };
        Self {
            colors,
            driver: Some(driver),
            previous: Arc::new(SimSnapshot::default()),
            current: Arc::new(SimSnapshot::default()),
            current_arrived: Instant::now(),
            online: None,
            online_end: None,
            tally: None,
            vault,
        }
    }

    fn start_online(scenario: Scenario, online: OnlineMatch, viewer: Option<Team>) -> Self {
        let status = online.status();
        let online_end = OnlineEnd { seat: online.seat(), slot: online.player.0, name: online.name().to_string(), rematch: online.rematch_switch(), joining: std::cell::Cell::new(false) };
        Self {
            online_end: Some(online_end),
            colors: PlayerColors::assign(&scenario.world.players),
            driver: Some(SimDriver::start_online(scenario, online, viewer)),
            previous: Arc::new(SimSnapshot::default()),
            current: Arc::new(SimSnapshot::default()),
            current_arrived: Instant::now(),
            online: Some(status),
            tally: None,
            vault: None,
        }
    }

    fn send(&self, command: SimCommand) {
        if let Some(driver) = &self.driver {
            driver.send(command);
        }
    }
}

/// The sound of a moment in the match's opening.
fn entrance_sound(cue: planetfall::Cue) -> audio::SoundEvent {
    let (sound, gain) = match cue {
        planetfall::Cue::Reentry => (audio::OneShot::Reentry, 1.0),
        planetfall::Cue::Retro => (audio::OneShot::RetroBurn, 1.0),
        planetfall::Cue::Touchdown { followed: true } => (audio::OneShot::Touchdown, 1.0),
        // Another commander landing, further off.
        planetfall::Cue::Touchdown { followed: false } => (audio::OneShot::Touchdown, 0.3),
        planetfall::Cue::Open => (audio::OneShot::PodOpen, 1.0),
    };
    audio::SoundEvent { sound, gain, pan: 0.0 }
}

/// Stops or restarts the game clock, which only the one human player controls for now.
fn toggle_pause(session: &Session) {
    // Online, the relay keeps the time for everyone.
    if session.online.is_some() {
        return;
    }
    if let Some(driver) = &session.driver {
        driver.set_paused(!driver.is_paused());
    }
}

/// Opens the game menu, stopping the clock if it is running and the match is not online, where
/// the relay keeps the time.
fn open_menu(menu: &mut GameMenu, session: &Session) {
    if menu.is_open() {
        return;
    }
    let pause = session.online.is_none() && session.driver.as_ref().is_some_and(|driver| !driver.is_paused());
    if pause {
        if let Some(driver) = &session.driver {
            driver.set_paused(true);
        }
    }
    menu.open(pause);
}

/// Closes the game menu, starting the clock again if opening it stopped it.
fn close_menu(menu: &mut GameMenu, session: &Session) {
    if menu.close() {
        if let Some(driver) = &session.driver {
            driver.set_paused(false);
        }
    }
}

/// Leaves the game: in the browser, back to the site's front page; on the desktop, it quits.
fn leave_game(target: &winit::event_loop::EventLoopWindowTarget<()>) {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = target;
        if let Some(location) = web_sys::window().map(|window| window.location()) {
            let page = location.pathname().unwrap_or_else(|_| "/".to_string());
            // Once the page has kept the match in the replay vault.
            if !sim_engine::replay_vault::web::then_go(&page) {
                let _ = location.set_href(&page);
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    target.exit();
}

/// The builders in a selection that can build a blueprint.
fn builders_for(selected: &[SimId], snapshot: &SimSnapshot, blueprints: &BlueprintDb, blueprint: BlueprintId) -> Vec<SimId> {
    selected
        .iter()
        .copied()
        .filter(|id| {
            snapshot.units.binary_search_by_key(id, |unit| unit.id).is_ok_and(|index| {
                let unit = &snapshot.units[index];
                unit.blueprint != u16::MAX && blueprints.get(BlueprintId(unit.blueprint)).builds.contains(&blueprint)
            })
        })
        .collect()
}

fn commander_of(snapshot: &SimSnapshot, blueprints: &BlueprintDb) -> Option<SimId> {
    snapshot
        .units
        .iter()
        .find(|unit| unit.team == player_team() && unit.blueprint != u16::MAX && blueprints.get(BlueprintId(unit.blueprint)).is_commander())
        .map(|unit| unit.id)
}

/// Puts an order that was dragged where the cursor is now, if the normal rules allow it there.
/// Saves a picture of the scene to `path`, and with `both`, once without bloom there and once
/// with it beside it, named with _bloom, leaving bloom on.
fn capture(renderer: &mut Renderer, scene: &FrameScene<'_>, ui: Option<&UiFrame>, path: &std::path::Path, both: bool) -> std::io::Result<()> {
    if !both {
        return renderer.capture(scene, ui, path);
    }
    renderer.set_bloom(false);
    renderer.capture(scene, ui, path)?;
    if !renderer.set_bloom(true) {
        return Ok(());
    }
    let stem = path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    renderer.capture(scene, ui, &path.with_file_name(format!("{stem}_bloom.bmp")))
}

fn drop_order(session: &Session, selection: &Selection, camera: &Camera, map: &MapInfo, feedback: &mut OrderFeedback, handle: &OrderHandle, pixels_per_point: f64) {
    let cursor = selection.cursor();
    let ground = camera.screen_to_ground(cursor, &map.heights);
    let Some(point) = ground else {
        feedback.show_rejected(None, "Can't move an order off the map");
        return;
    };
    let goal = Vec2Fp::new(Fp::from_num(point[0]), Fp::from_num(point[1]));
    let position = ground_point(ground, &map.heights);
    let orders = match &handle.order {
        DraggableOrder::Walk { units, task } => vec![SimCommand::MoveOrder { units: units.clone(), task: *task, goal }],
        DraggableOrder::Rally { factories } => factories.iter().map(|factory| SimCommand::SetRally { factory: *factory, point: goal }).collect(),
        DraggableOrder::Build { units, task } => {
            let BuildTask::Build { blueprint, .. } = *task else {
                return;
            };
            let pending = pending_without(pending_builds(&session.current), handle);
            let target = placement_target(&map.placement_map(), blueprint, cursor, ground, camera, &map.heights, &session.current.units, &pending, pixels_per_point);
            match target.filter(|cell| placement_is_valid(&map.placement_map(), blueprint, *cell, &session.current.units, &pending)) {
                Some((cell_x, cell_y)) => vec![SimCommand::MoveBuild { units: units.clone(), task: *task, cell_x, cell_y }],
                // The order stays where it was.
                None => {
                    feedback.show_rejected(position, "Can't build there");
                    return;
                }
            }
        }
    };
    feedback.show_orders(&orders, position, &map.blueprints, "");
    for order in orders {
        session.send(order);
    }
}

/// Queued builds, apart from the one being dragged, which must not block its own new spot.
fn pending_without(mut pending: Vec<PendingBuild>, handle: &OrderHandle) -> Vec<PendingBuild> {
    pending.retain(|build| (build.center[0] - handle.position[0]).abs() + (build.center[1] - handle.position[1]).abs() > 0.01);
    pending
}

/// Plays each sound in turn, to hear them without playing a match.
fn sound_check() {
    let engine = match SoundEngine::start() {
        Ok(engine) => engine,
        Err(error) => {
            eprintln!("sound could not start: {error}");
            std::process::exit(1);
        }
    };
    engine.set_volume(Settings::default().master_gain());
    let wait = |seconds: u64| std::thread::sleep(std::time::Duration::from_secs(seconds));
    let quiet = [audio::BedLevel::default(); audio::BEDS];
    // Each continuous sound in turn, zoomed all the way in: a few, then a crowd, and the sea
    // from the left, then the right.
    let sounds = [
        ("one builder", audio::Bed::Build, audio::BedLevel::new(1.0, 0.0, 0.33)),
        ("ten builders", audio::Bed::Build, audio::BedLevel::new(1.0, 0.0, 0.83)),
        ("one factory", audio::Bed::Factory, audio::BedLevel::new(1.0, 0.0, 0.33)),
        ("ten factories", audio::Bed::Factory, audio::BedLevel::new(1.0, 0.0, 0.83)),
        ("the sea, from the left", audio::Bed::Ocean, audio::BedLevel::new(1.0, -1.0, 0.0)),
        ("the sea, from the right", audio::Bed::Ocean, audio::BedLevel::new(1.0, 1.0, 0.0)),
        ("one ship under way", audio::Bed::Sailing, audio::BedLevel::new(0.5, 0.0, 0.0)),
        ("a fleet under way", audio::Bed::Sailing, audio::BedLevel::new(0.85, 0.0, 0.0)),
        ("tanks moving", audio::Bed::Engines, audio::BedLevel::new(0.75, 0.0, 0.0)),
        ("aircraft passing", audio::Bed::Aircraft, audio::BedLevel::new(0.75, 0.0, 0.0)),
        ("Directorate vehicles gliding", audio::Bed::Glide, audio::BedLevel::new(0.75, 0.0, 0.0)),
    ];
    for (name, bed, level) in sounds {
        println!("{name}");
        let mut beds = quiet;
        beds[bed as usize] = level;
        engine.set_beds(&beds);
        wait(4);
    }
    engine.set_beds(&quiet);
    wait(1);
    // Then each sound that plays once, the fighting first and the great explosions last.
    let once = |sound: audio::OneShot| audio::SoundEvent { sound, gain: 1.0, pan: 0.0 };
    let shots = [
        ("a light gun", audio::OneShot::Gun(0.1)),
        ("a heavy gun", audio::OneShot::Gun(0.9)),
        ("a laser", audio::OneShot::Laser),
        ("a cruise missile launched", audio::OneShot::Missile),
        ("a T2 artillery installation firing", audio::OneShot::Artillery { size: 0.55, far: 0.0 }),
        ("a T3 artillery installation firing", audio::OneShot::Artillery { size: 1.0, far: 0.0 }),
        ("a T3 artillery installation firing, far off", audio::OneShot::Artillery { size: 1.0, far: 0.6 }),
        ("a Directorate light gun", audio::OneShot::SurveyGun(0.1)),
        ("a Directorate heavy gun", audio::OneShot::SurveyGun(0.9)),
        ("a shell striking", audio::OneShot::Impact(0.2)),
        ("a heavy blast", audio::OneShot::Impact(0.9)),
        ("a tank destroyed", audio::OneShot::Destroyed(0.3)),
        ("a large unit destroyed", audio::OneShot::Destroyed(0.9)),
        ("a strategic missile launched", audio::OneShot::LaunchWarning),
    ];
    for (name, sound) in shots {
        println!("{name}");
        engine.play(once(sound));
        wait(2);
    }
    println!("a commander blowing up");
    engine.play(once(audio::OneShot::CommanderExplosion));
    wait(5);
    println!("a strategic missile striking");
    engine.play(once(audio::OneShot::Nuke));
    wait(11);
    println!("selecting a unit");
    engine.play_select();
    wait(1);
    println!("Commander under attack");
    engine.play_alarm();
    wait(2);
    println!("{} frames played", engine.frames_played());
}

/// Orders the selection from a click using `plan`, and shows what happened.
/// Returns whether anything was ordered.
#[allow(clippy::too_many_arguments)]
fn issue_planned_orders(
    session: &Session,
    selection: &Selection,
    camera: &Camera,
    map: &MapInfo,
    feedback: &mut OrderFeedback,
    attack_move: bool,
    queued: bool,
    formation: bool,
    reason: &str,
    plan: fn(&RightClick<'_>) -> Vec<SimCommand>,
) -> bool {
    let (orders, ground) = plan_click_orders(session, selection, camera, map, attack_move, queued, formation, plan);
    send_orders(session, selection, map, feedback, orders, ground, reason)
}

/// The orders a click gives the selection using `plan`, and the ground under the cursor.
#[allow(clippy::too_many_arguments)]
fn plan_click_orders(
    session: &Session,
    selection: &Selection,
    camera: &Camera,
    map: &MapInfo,
    attack_move: bool,
    queued: bool,
    formation: bool,
    plan: fn(&RightClick<'_>) -> Vec<SimCommand>,
) -> (Vec<SimCommand>, Option<[f64; 2]>) {
    let ground = camera.screen_to_ground(selection.cursor(), &map.heights);
    let orders = plan(&RightClick {
        selected: selection.selected(),
        units: &session.current.units,
        wrecks: &session.current.wrecks,
        blueprints: &map.blueprints,
        team: player_team(),
        camera,
        cursor: selection.cursor(),
        ground,
        attack_move,
        contacts: &session.current.contacts,
        surfaced: &session.current.surfaced,
        water: map.water(),
        reach: Some(&map.reach),
    });
    let orders = if queued { queued_commands(orders) } else { orders };
    let orders = if formation { formation_commands(orders) } else { orders };
    let orders = if attack_move && !formation { spread_aircraft(orders, &session.current.units, &map.blueprints) } else { orders };
    (orders, ground)
}

/// Why a right-click would give no orders: over an enemy that nothing selected can ever fire
/// at, from anywhere it can go, it is out of reach.
fn right_click_refusal(session: &Session, selection: &Selection, camera: &Camera, map: &MapInfo) -> &'static str {
    let click = RightClick {
        selected: selection.selected(),
        units: &session.current.units,
        wrecks: &session.current.wrecks,
        blueprints: &map.blueprints,
        team: player_team(),
        camera,
        cursor: selection.cursor(),
        ground: None,
        attack_move: false,
        contacts: &session.current.contacts,
        surfaced: &session.current.surfaced,
        water: map.water(),
        reach: Some(&map.reach),
    };
    match sim_engine::input::orders::right_click_target(&click) {
        Some(sim_engine::input::orders::PointerTarget::OutOfReach) => "Out of reach: the selected units cannot hit that from anywhere they can go",
        _ => "The selected units cannot do that",
    }
}

/// Sends orders planned from a click, and shows what happened. Returns whether anything was ordered.
fn send_orders(session: &Session, selection: &Selection, map: &MapInfo, feedback: &mut OrderFeedback, orders: Vec<SimCommand>, ground: Option<[f64; 2]>, reason: &str) -> bool {
    let (orders, held) = spare_enhancing(session, orders);
    let reason = if selection.selected().is_empty() {
        "No units selected"
    } else if held && orders.is_empty() {
        sim_engine::input::orders::ENHANCING_HELD
    } else {
        reason
    };
    feedback.show_orders(&orders, ground_point(ground, &map.heights), &map.blueprints, reason);
    let ordered = !orders.is_empty();
    for order in orders {
        session.send(order);
    }
    ordered
}

/// The orders, made safe for your units being enhanced or upgraded in place, such as a
/// commander: only Stop cancels that.
fn spare_enhancing(session: &Session, orders: Vec<SimCommand>) -> (Vec<SimCommand>, bool) {
    let upgrading = session.current.units.iter().filter(|unit| unit.team == player_team() && !unit.is_structure && unit.upgrade.is_some()).map(|unit| unit.id);
    let enhancing: Vec<SimId> = session.current.enhancing.iter().map(|&(id, _, _)| id).chain(upgrading).collect();
    sim_engine::input::orders::leave_enhancing_alone(orders, &enhancing)
}

/// A move whose button is still down: it goes when the button comes up. Held past
/// `MOVE_PREVIEW_HOLD_SECONDS`, or dragged, it shows where each unit will end up, and the way
/// the pointer is dragged from where it was pressed turns the group to face that way.
struct HeldMove {
    button: MouseButton,
    orders: Vec<SimCommand>,
    /// Where the move goes, on the ground.
    ground: [f64; 2],
    /// Where on the screen the button went down.
    pressed_at: [f64; 2],
    /// When the button went down, on the selection clock.
    since: f64,
    reason: &'static str,
}

impl HeldMove {
    /// Plans a click's orders and, if they are moves to a place, holds them until the button
    /// comes up. Anything else is sent at once, as before. Returns the held move, if any, and
    /// whether anything was ordered.
    #[allow(clippy::too_many_arguments)]
    fn press(
        session: &Session,
        selection: &Selection,
        camera: &Camera,
        map: &MapInfo,
        feedback: &mut OrderFeedback,
        button: MouseButton,
        now: f64,
        (attack_move, queued, formation): (bool, bool, bool),
        reason: &'static str,
        plan: fn(&RightClick<'_>) -> Vec<SimCommand>,
    ) -> (Option<Self>, bool) {
        let (orders, ground) = plan_click_orders(session, selection, camera, map, attack_move, queued, formation, plan);
        match ground {
            Some(ground) if orders.iter().any(sim_engine::input::orders::takes_facing) => (Some(Self { button, orders, ground, pressed_at: selection.cursor(), since: now, reason }), true),
            _ => (None, send_orders(session, selection, map, feedback, orders, ground, reason)),
        }
    }

    /// The way dragged, if the pointer has moved far enough.
    fn facing(&self, camera: &Camera, map: &MapInfo, cursor: [f64; 2]) -> Option<[f64; 2]> {
        sim_engine::input::orders::drag_facing(self.ground, camera.screen_to_ground(cursor, &map.heights), self.pressed_at, cursor)
    }

    /// Whether to show where the units will end up: held long enough, or dragged.
    fn previewing(&self, camera: &Camera, map: &MapInfo, cursor: [f64; 2], now: f64) -> bool {
        now - self.since >= sim_engine::input::orders::MOVE_PREVIEW_HOLD_SECONDS || self.facing(camera, map, cursor).is_some()
    }

    /// The button came up: a quick click's move goes as it always has, and one held long
    /// enough to show its preview, or dragged, goes just as the preview showed it.
    fn release(self, session: &Session, selection: &Selection, camera: &Camera, map: &MapInfo, feedback: &mut OrderFeedback, now: f64) {
        let orders = if self.previewing(camera, map, selection.cursor(), now) {
            let facing = self.facing(camera, map, selection.cursor());
            sim_engine::input::orders::held_commands(self.orders, facing, &session.current.units, &map.blueprints)
        } else {
            self.orders
        };
        send_orders(session, selection, map, feedback, orders, Some(self.ground), self.reason);
    }
}

/// Orders the selection to a point picked on the minimap: a move, or with Alt an attack-move.
/// Nothing on the map is under the cursor, so it never attacks, assists, or reclaims.
#[allow(clippy::too_many_arguments)]
fn issue_minimap_order(session: &Session, selection: &Selection, camera: &Camera, map: &MapInfo, feedback: &mut OrderFeedback, point: [f64; 2], attack_move: bool, queued: bool, formation: bool) {
    let ground = Some(point);
    let click = RightClick {
        selected: selection.selected(),
        units: &session.current.units,
        wrecks: &session.current.wrecks,
        blueprints: &map.blueprints,
        team: player_team(),
        camera,
        cursor: [f64::MIN, f64::MIN],
        ground,
        attack_move,
        contacts: &[],
        surfaced: &session.current.surfaced,
        water: map.water(),
        reach: Some(&map.reach),
    };
    let orders = if attack_move { right_click_orders(&click) } else { move_orders(&click) };
    let orders = if queued { queued_commands(orders) } else { orders };
    let orders = if formation { formation_commands(orders) } else { orders };
    let orders = if attack_move && !formation { spread_aircraft(orders, &session.current.units, &map.blueprints) } else { orders };
    let (orders, held) = spare_enhancing(session, orders);
    let reason = if selection.selected().is_empty() {
        "No units selected"
    } else if held && orders.is_empty() {
        sim_engine::input::orders::ENHANCING_HELD
    } else {
        "The selected units cannot move"
    };
    feedback.show_orders(&orders, ground_point(ground, &map.heights), &map.blueprints, reason);
    for order in orders {
        session.send(order);
    }
}

/// Adds a patrol point under the cursor, and shows what to do next.
/// Sends the selection on patrol to the point under the cursor: from where each unit is, or with
/// `queued`, from where its queue ends, or, if it is already on patrol, onto the end of its loop.
/// Returns whether there was ground there.
fn patrol_to_cursor(session: &Session, selection: &Selection, camera: &Camera, map: &MapInfo, feedback: &mut OrderFeedback, queued: bool) -> bool {
    let ground = camera.screen_to_ground(selection.cursor(), &map.heights);
    let Some(point) = ground else {
        return false;
    };
    if let Some(position) = ground_point(ground, &map.heights) {
        feedback.add_marker(MarkerKind::Patrol, position, None);
    }
    let mut points = vec![Vec2Fp::new(Fp::from_num(point[0]), Fp::from_num(point[1]))];
    start_patrol(session, selection, map, feedback, &mut points, queued);
    true
}

/// Sends the selection on patrol through the points so far.
/// Sends a patrol through the clicked points, starting where each unit is, or with Shift, where
/// it will be once its queued orders are done, so that it walks back there each time round.
fn start_patrol(session: &Session, selection: &Selection, map: &MapInfo, feedback: &mut OrderFeedback, points: &mut Vec<Vec2Fp>, queued: bool) {
    let units = mobile_units(selection.selected(), &session.current.units, &map.blueprints);
    let points = std::mem::take(points);
    if units.is_empty() {
        feedback.show_rejected(None, "No units selected that can patrol");
        return;
    }
    let (orders, held) = spare_enhancing(session, sim_engine::input::orders::patrol_commands(&units, &session.current, &points, queued));
    let units: Vec<SimId> = units.into_iter().filter(|id| orders.iter().any(|order| matches!(order, SimCommand::Patrol { units, .. } if units.contains(id)))).collect();
    if units.is_empty() {
        feedback.show_rejected(None, if held { sim_engine::input::orders::ENHANCING_HELD } else { "No units selected that can patrol" });
        return;
    }
    // One line for the whole group, as if it were one order, counting each unit's own start.
    let summary = SimCommand::Patrol { units: units.clone(), points: std::iter::once(Vec2Fp::ZERO).chain(points.iter().copied()).collect(), queued };
    feedback.show_orders(std::slice::from_ref(&summary), None, &map.blueprints, "");
    for order in orders {
        session.send(order);
    }
}

fn stop_selection(session: &Session, selection: &Selection, feedback: &mut OrderFeedback) {
    if selection.selected().is_empty() {
        feedback.show_rejected(None, "No units selected");
    } else {
        feedback.set_label(MarkerKind::Move, format!("Stop: {} units", selection.selected().len()));
        session.send(SimCommand::Stop { units: selection.selected().to_vec() });
    }
}

/// Orders structures at each cell that can take one, and shows what happened.
/// Returns whether anything was ordered.
fn place_structures(
    session: &Session,
    selection: &Selection,
    map: &MapInfo,
    feedback: &mut OrderFeedback,
    blueprint: BlueprintId,
    cells: &[(u32, u32)],
    queued: bool,
) -> bool {
    let unit = map.blueprints.get(blueprint);
    let cell_units = f64::from(TERRAIN_CELL_UNITS);
    let position_of = |cell: (u32, u32)| {
        let half = f64::from(unit.footprint) * cell_units * 0.5;
        let (x, y) = (f64::from(cell.0) * cell_units + half, f64::from(cell.1) * cell_units + half);
        [x, y, map.heights.height_at(x, y)]
    };
    let last = cells[cells.len() - 1];
    let builders = builders_for(selection.selected(), &session.current, &map.blueprints, blueprint);
    if builders.is_empty() {
        feedback.show_rejected(Some(position_of(last)), "No selected unit can build that");
        return false;
    }
    let pending = pending_builds(&session.current);
    let valid: Vec<(u32, u32)> = cells
        .iter()
        .copied()
        .filter(|cell| placement_is_valid(&map.placement_map(), blueprint, *cell, &session.current.units, &pending))
        .collect();
    if valid.is_empty() {
        // Placement stays active, so that the player can try the next spot over.
        feedback.show_rejected(Some(position_of(last)), "Can't build there");
        return false;
    }
    // Only the first can replace existing orders, or each would cancel the one before it. The
    // whole selection goes, so that builders that cannot build it help those that can.
    let units = selection.selected().to_vec();
    for (index, &(cell_x, cell_y)) in valid.iter().enumerate() {
        feedback.add_marker(MarkerKind::Build, position_of((cell_x, cell_y)), None);
        // A unit being enhanced is queued it, so that the enhancement goes on.
        for order in spare_enhancing(session, vec![SimCommand::Build { units: units.clone(), blueprint, cell_x, cell_y, queued: queued || index > 0 }]).0 {
            session.send(order);
        }
    }
    let blocked = cells.len() - valid.len();
    let mut label = match valid.len() {
        1 => format!("Build: {}", unit.name),
        count => format!("Build: {count} x {}", unit.name),
    };
    if blocked > 0 {
        label.push_str(&format!(" ({blocked} blocked)"));
    }
    feedback.set_label(MarkerKind::Build, label);
    true
}

/// A ground position with its height, for placing a marker.
fn ground_point(ground: Option<[f64; 2]>, heights: &HeightField) -> Option<[f64; 3]> {
    ground.map(|ground| [ground[0], ground[1], heights.height_at(ground[0], ground[1])])
}

/// Saves pictures of the map's land and sea from the views `landscape_views` picks, with no
/// units, scenery, fog, or interface, and the waves stopped at the same moment each time, so
/// that pictures from before and after a change to the shaders can be laid side by side.
#[cfg(not(target_arch = "wasm32"))]
fn run_landscape(seed: u64, options: &Options, map_source: &MapSource, directory: &std::path::Path) {
    use sim_engine::render::landscape::landscape_views;
    /// The moment the waves are stopped at, in seconds.
    const WAVE_TIME: f32 = 10.0;
    let scenario = make_scenario(seed, false, map_source, false);
    let map = read_map(&scenario);
    let climate = climate_of(map_source);
    if let Err(error) = std::fs::create_dir_all(directory) {
        return cannot_start(&format!("cannot make {}: {error}", directory.display()));
    }
    let event_loop = EventLoop::new().expect("event loop starts");
    let window = Arc::new(WindowBuilder::new().with_title(format!("{} landscape", sim_engine::site::site().name)).with_inner_size(LogicalSize::new(1440.0, 900.0)).build(&event_loop).expect("window opens"));
    let size = window.inner_size();
    let mut renderer = Renderer::new(Arc::clone(&window), &map.heights, None);
    renderer.set_water_level(map.water_level);
    renderer.set_climate(&climate);
    if let Some(quality) = options.quality {
        renderer.set_quality(quality);
    }
    if options.bloom {
        renderer.set_bloom(true);
    }
    let instances = InstanceBatches::default();
    for view in landscape_views(&map.heights, f64::from(map.water_level)) {
        let mut camera = Camera::new(map.map_units, [f64::from(size.width.max(1)), f64::from(size.height.max(1))]);
        camera.look_at(view.focus[0], view.focus[1], view.altitude);
        if view.low_angle {
            camera.orbit(0.0, -90.0);
        }
        // The camera eases onto the ground's height under it.
        for _ in 0..100 {
            camera.update(0.1, &map.heights);
        }
        let scene = FrameScene { camera: &camera, instances: &instances, selection_box: None, time: WAVE_TIME };
        let path = directory.join(format!("{}.bmp", view.name));
        match capture(&mut renderer, &scene, None, &path, options.bloom_both) {
            Ok(()) => println!("landscape: {} at ({:.0}, {:.0}), altitude {:.0}", path.display(), view.focus[0], view.focus[1], camera.altitude()),
            Err(error) => println!("landscape: {} failed: {error}", path.display()),
        }
        if options.landscape_frames > 0 {
            match renderer.time_scene(&scene, options.landscape_frames) {
                (Some([terrain, _, water]), wall) => println!("landscape: {} gpu ms per frame: terrain {terrain:.2}, water {water:.2}; whole frame {wall:.2}", view.name),
                (None, wall) => println!("landscape: {} whole frame {wall:.2} ms wall-clock (this adapter cannot time each pass on the graphics card)", view.name),
            }
        }
    }
}

/// One of the fixed views in data/polish_views.toml.
#[cfg(not(target_arch = "wasm32"))]
#[derive(serde::Deserialize)]
struct PolishView {
    name: String,
    scenario: Option<String>,
    map: Option<String>,
    seed: Option<u64>,
    tick: u32,
    #[serde(default = "one")]
    frames: u32,
    #[serde(default = "one")]
    every: u32,
    look_at: [f64; 3],
    /// Turns and tilts the camera round the point it looks at, as orbiting does: degrees
    /// clockwise from looking north, and degrees down from the horizontal (optional; the usual
    /// view otherwise).
    orbit: Option<[f64; 2]>,
    /// Blue's and Red's factions, by their keys in data/factions.toml (optional; the Garrison
    /// Corps for both otherwise).
    factions: Option<[String; 2]>,
}

#[cfg(not(target_arch = "wasm32"))]
const fn one() -> u32 {
    1
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(serde::Deserialize)]
struct PolishViews {
    view: Vec<PolishView>,
}

/// Saves the polish views (data/polish_views.toml): each plays its match or scenario, ticking
/// the simulation here rather than on a clock, and draws the world as the game does
/// (`render::scene`), from a fixed camera, on the view's ticks, with no interface and the waves
/// set by the tick, so that a run before a change and one after give the same moments.
#[cfg(not(target_arch = "wasm32"))]
fn run_polish(options: &Options, directory: &std::path::Path) {
    use sim_engine::render::scene::{FrameInputs, WorldScene};
    /// How long before a view's first picture its effects start being followed, in ticks: a
    /// minute, so that craters, smoke, wakes and tracks from just before are there to see.
    const LEAD_TICKS: u32 = 600;
    let views: PolishViews = match toml::from_str(include_str!("../data/polish_views.toml")) {
        Ok(views) => views,
        Err(error) => return cannot_start(&format!("data/polish_views.toml: {error}")),
    };
    let wanted = |name: &str| options.polish_only.as_ref().is_none_or(|only| only.iter().any(|one| one == name));
    if let Some(only) = &options.polish_only {
        if let Some(unknown) = only.iter().find(|name| views.view.iter().all(|view| &view.name != *name)) {
            return cannot_start(&format!("no polish view named {unknown}"));
        }
    }
    let event_loop = EventLoop::new().expect("event loop starts");
    let window = Arc::new(WindowBuilder::new().with_title(format!("{} polish", sim_engine::site::site().name)).with_inner_size(LogicalSize::new(1440.0, 900.0)).build(&event_loop).expect("window opens"));
    let size = window.inner_size();
    let mut profiles = Vec::new();
    for view in views.view.iter().filter(|view| wanted(&view.name)) {
        let source = match (&view.scenario, &view.map) {
            (Some(id), None) => match sim_engine::sim::playtest_scenarios::find(id) {
                Some(scenario) => MapSource::Scenario(Arc::new(scenario)),
                None => return cannot_start(&format!("polish view {}: no scenario {id}", view.name)),
            },
            (None, Some(name)) => match sim_engine::sim::maps::bundled(name) {
                Some(map) => MapSource::Map(Arc::new(map)),
                None => return cannot_start(&format!("polish view {}: no map {name}", view.name)),
            },
            _ => return cannot_start(&format!("polish view {} needs a scenario or a map, not both", view.name)),
        };
        let seed = view.seed.unwrap_or(DEFAULT_SEED);
        let scripted = view.scenario.is_some();
        let factions = match resolve_factions(view.factions.as_ref()) {
            Ok(factions) => factions,
            Err(message) => return cannot_start(&format!("polish view {}: {message}", view.name)),
        };
        let scenario = make_scenario(seed, false, &source, false).with_team_factions(factions);
        let map = read_map(&scenario);
        let opening = scenario.opening_commands;
        let mut world = scenario.world;
        let mut brains: Vec<AiBrain> = (0..world.players.len()).map(|player| AiBrain::for_player(&world, sim_engine::sim::components::PlayerId(player as u8), seed, Difficulty::Normal, Strategy::balanced())).collect();
        // A scenario's Blue stands idle and its Red follows its opening orders, as `--scenario`
        // plays them; a map is the match `--watch` shows.
        let mut step = |world: &mut sim_engine::sim::world::SimWorld| {
            if scripted {
                let pending = if world.current_tick == 0 { opening.clone() } else { Vec::new() };
                world.advance_tick(&pending);
            } else {
                advance_ai_vs_ai(world, &mut brains);
            }
        };
        let last = view.tick + view.every.max(1) * view.frames.max(1).saturating_sub(1);
        let lead = view.tick.saturating_sub(LEAD_TICKS);
        while world.current_tick < lead && world.match_result.is_none() {
            step(&mut world);
        }
        let colors = PlayerColors::assign(&world.players);
        let palette = colors.shown(AllyColors::default());
        let mut renderer = Renderer::new(Arc::clone(&window), &map.heights, None);
        renderer.set_water_level(map.water_level);
        renderer.set_climate(&climate_of(&source));
        if let Some(quality) = options.quality {
            renderer.set_quality(quality);
        }
        if options.bloom {
            renderer.set_bloom(true);
        }
        let mut camera = Camera::new(map.map_units, [f64::from(size.width.max(1)), f64::from(size.height.max(1))]);
        camera.look_at(view.look_at[0], view.look_at[1], view.look_at[2]);
        if let Some([yaw, pitch]) = view.orbit {
            camera.orbit(yaw.to_radians(), pitch - camera.pitch_degrees());
        }
        // The camera eases onto the ground's height under it.
        for _ in 0..100 {
            camera.update(0.1, &map.heights);
        }
        let out = directory.join(&view.name);
        if let Err(error) = std::fs::create_dir_all(&out) {
            return cannot_start(&format!("cannot make {}: {error}", out.display()));
        }
        let features = map.features(flora_of(&source));
        let mut scene = WorldScene::new(instances::unit_looks(&map.blueprints), &map.heights);
        let mut previous = world.snapshot();
        let mut instances = InstanceBatches::default();
        let mut taken = 0;
        while world.current_tick < last && world.match_result.is_none() {
            step(&mut world);
            let current = world.snapshot();
            let tick = current.tick;
            let eye = camera.eye();
            instances.clear();
            let frame = FrameInputs {
                previous: &previous,
                current: &current,
                alpha: 1.0,
                eye,
                selected: &[],
                palette: &palette,
                shown: &current,
                beams: Some(links::work_beams(&previous, &current, 1.0)),
                beam_time: f64::from(tick) * TICK_DURATION.as_secs_f64(),
                wave_time: f64::from(tick) * TICK_DURATION.as_secs_f64(),
                ground_cover: renderer.quality() == sim_engine::render::pipeline::Quality::High,
            };
            scene.build(&frame, &features, &mut instances);
            let picture = tick >= view.tick && (tick - view.tick).is_multiple_of(view.every.max(1));
            if picture {
                let drawn = FrameScene { camera: &camera, instances: &instances, selection_box: None, time: (f64::from(tick) * TICK_DURATION.as_secs_f64()) as f32 };
                let path = out.join(format!("tick_{tick:05}.bmp"));
                match capture(&mut renderer, &drawn, None, &path, options.bloom_both) {
                    Ok(()) => println!("polish: {} ({} units, {} projectiles)", path.display(), current.units.len(), current.projectiles.len()),
                    Err(error) => println!("polish: {} failed: {error}", path.display()),
                }
                taken += 1;
                if tick == view.tick && options.landscape_frames > 0 {
                    // Against the frame budget (docs/frame-budget.md): 16.7 ms is 60 frames a second.
                    let [width, height] = renderer.picture_size();
                    match renderer.time_scene(&drawn, options.landscape_frames) {
                        (Some([terrain, units, water]), wall) => println!("polish: {} gpu ms per frame: terrain {terrain:.2}, units {units:.2}, water {water:.2}; whole frame {wall:.2} ({:.0} fps at {width}x{height}; budget 16.7 ms)", view.name, 1000.0 / wall.max(0.001)),
                        (None, wall) => println!("polish: {} whole frame {wall:.2} ms ({:.0} fps at {width}x{height}; budget 16.7 ms; wall-clock, this adapter cannot time each pass on the graphics card)", view.name, 1000.0 / wall.max(0.001)),
                    }
                }
                if tick == view.tick && options.profile {
                    let frames = if options.landscape_frames > 0 { options.landscape_frames } else { 20 };
                    profiles.push((view.name.clone(), renderer.profile_scene(&drawn, frames)));
                    println!("polish: {} profiled", view.name);
                }
            }
            previous = current;
        }
        if taken < view.frames {
            println!("polish: {} took {taken} of {} pictures: the match ended at tick {}", view.name, view.frames, world.current_tick);
        }
    }
    if !profiles.is_empty() {
        print!("{}", profile_table(&profiles, [size.width, size.height], options.quality, options.bloom));
    }
}

/// The polish views' profiles as one Markdown table, to paste: wall-clock ms a frame, the median
/// of the frames drawn. `empty` is clearing, submitting and waiting with nothing drawn; each part
/// after it is what drawing it adds on top of the parts to its left, so that they add up to
/// `frame`; each `-feature` column is what turning that one feature off saves from `frame`.
#[cfg(not(target_arch = "wasm32"))]
fn profile_table(profiles: &[(String, sim_engine::render::pipeline::Profile)], size: [u32; 2], quality: Option<Quality>, bloom: bool) -> String {
    use sim_engine::render::pipeline::{PROFILE_FEATURES, PROFILE_PARTS};
    use std::fmt::Write;
    let mut table = format!(
        "\nprofile: wall-clock ms a frame at {}x{}, quality {}, bloom {}; parts add up to frame, -x is what turning x off saves\n\n| view | frame | empty |",
        size[0],
        size[1],
        if quality == Some(Quality::Low) { "low" } else { "high" },
        if bloom { "on" } else { "off" },
    );
    for (name, _) in PROFILE_PARTS {
        let _ = write!(table, " {name} |");
    }
    for name in PROFILE_FEATURES {
        let _ = write!(table, " {name} |");
    }
    table.push_str("\n|---|");
    table.push_str(&"---:|".repeat(2 + PROFILE_PARTS.len() + PROFILE_FEATURES.len()));
    table.push('\n');
    for (name, profile) in profiles {
        let _ = write!(table, "| {name} | {:.1} | {:.1} |", profile.frame, profile.empty);
        for cost in profile.parts {
            let _ = write!(table, " {cost:.1} |");
        }
        for save in profile.saves {
            match save {
                Some(save) => {
                    let _ = write!(table, " {save:.1} |");
                }
                None => table.push_str(" - |"),
            }
        }
        table.push('\n');
    }
    table
}

/// Saves the set pieces' frames (data/set_pieces.toml, `sim_engine::set_pieces`): each plays its
/// scenario with both sides fighting if it says, fires its launches on their ticks, and draws the
/// world as the game does from the camera on its path, at fixed fractions of a tick, with no
/// interface, so that every run gives the same frames. Frames are `frame_00000.bmp` and on, in
/// `<dir>/<name>/`.
#[cfg(not(target_arch = "wasm32"))]
fn run_set_pieces(options: &Options, directory: &std::path::Path) {
    use sim_engine::render::scene::{FrameInputs, WorldScene};
    use sim_engine::set_pieces::{self, CameraKey, OrderKind, Side, TICKS_PER_SECOND};
    use sim_engine::sim::commands::SimCommand;
    use sim_engine::sim::components::Team;
    /// As the polish views: effects are followed from a minute before the first frame.
    const LEAD_TICKS: u32 = 600;
    let pieces = set_pieces::all();
    if let Some(problem) = pieces.iter().flat_map(set_pieces::SetPiece::problems).next() {
        return cannot_start(&format!("data/set_pieces.toml: {problem}"));
    }
    let wanted = |name: &str| options.set_pieces_only.as_ref().is_none_or(|only| only.iter().any(|one| one == name));
    if let Some(only) = &options.set_pieces_only {
        if let Some(unknown) = only.iter().find(|name| pieces.iter().all(|piece| &piece.name != *name)) {
            return cannot_start(&format!("no set piece named {unknown}"));
        }
    }
    let fps = options.set_pieces_fps.unwrap_or(20.0);
    let event_loop = EventLoop::new().expect("event loop starts");
    let [width, height] = options.set_pieces_size.unwrap_or([1440, 900]);
    let window = Arc::new(WindowBuilder::new().with_title(format!("{} set pieces", sim_engine::site::site().name)).with_inner_size(winit::dpi::PhysicalSize::new(width, height)).build(&event_loop).expect("window opens"));
    let size = window.inner_size();
    for piece in pieces.iter().filter(|piece| wanted(&piece.name)) {
        // A map's own looks (climate, trees, rocks) go with it, on a map.
        let source = match piece.map_data() {
            Some(map) => MapSource::Map(Arc::new(map)),
            None => MapSource::Scenario(Arc::new(piece.playtest().expect("checked above"))),
        };
        let scenario = piece.scenario(DEFAULT_SEED).expect("checked above");
        let map = read_map(&scenario);
        let opening = scenario.opening_commands;
        let mut world = scenario.world;
        let team_of = |side: Side| if side == Side::Blue { Team::Blue } else { Team::Red };
        // A side's units of some kinds (all its mobile units if none), or its structures.
        let pick = |world: &sim_engine::sim::world::SimWorld, side: Side, kinds: &[String], structures: bool| -> Vec<_> {
            let wanted: Vec<u16> = kinds.iter().filter_map(|key| world.blueprints.find(key)).map(|id| id.0).collect();
            world.snapshot().units.iter().filter(|unit| unit.team == team_of(side) && unit.is_structure == structures && (wanted.is_empty() || wanted.contains(&unit.blueprint))).map(|unit| unit.id).collect()
        };
        let point = |at: [i32; 2]| Vec2Fp::new(Fp::from_num(at[0]), Fp::from_num(at[1]));
        let step = |world: &mut sim_engine::sim::world::SimWorld| {
            let tick = world.current_tick;
            let mut pending = if tick == 0 { opening.clone() } else { Vec::new() };
            for order in piece.order.iter().filter(|order| order.tick == tick) {
                let units = pick(world, order.side, &order.units, false);
                let goal = point(order.at);
                let queued = order.queued;
                pending.push(match order.kind {
                    OrderKind::Move if queued => SimCommand::QueueMove { units, goal, attack: false },
                    OrderKind::Move => SimCommand::Move { units, goal },
                    OrderKind::AttackMove if queued => SimCommand::QueueMove { units, goal, attack: true },
                    OrderKind::AttackMove => SimCommand::AttackMove { units, goal },
                    OrderKind::SpreadAttack => SimCommand::SpreadAttack { units, goal, queued },
                    OrderKind::FormationMove => SimCommand::FormationMove { units, goal, attack: true, queued },
                    OrderKind::Patrol => SimCommand::Patrol { units, points: std::iter::once(order.at).chain(order.via.iter().copied()).map(point).collect(), queued },
                });
            }
            for launch in piece.launch.iter().filter(|launch| launch.tick == tick) {
                pending.push(SimCommand::AttackGround { units: pick(world, Side::Blue, &[], true), point: point(launch.at) });
            }
            world.advance_tick(&pending);
        };
        let lead = piece.start.saturating_sub(LEAD_TICKS);
        while world.current_tick < lead && world.match_result.is_none() {
            step(&mut world);
        }
        let colors = PlayerColors::assign(&world.players);
        let palette = colors.shown(AllyColors::default());
        let mut renderer = Renderer::new(Arc::clone(&window), &map.heights, None);
        renderer.set_water_level(map.water_level);
        renderer.set_climate(&climate_of(&source));
        if let Some(quality) = options.quality {
            renderer.set_quality(quality);
        }
        if options.bloom {
            renderer.set_bloom(true);
        }
        let mut camera = Camera::new(map.map_units, [f64::from(size.width.max(1)), f64::from(size.height.max(1))]);
        // The middle of what each followed key follows, eased so that the camera glides as units
        // fall or break away rather than jumping, keyed by the key's index.
        let mut followed: Vec<Option<[f64; 2]>> = vec![None; piece.camera.len()];
        let mut place = |camera: &mut Camera, tick: f64, snapshot: &sim_engine::sim::world::SimSnapshot, blueprints: &sim_engine::sim::blueprints::BlueprintDb, dt: f64| {
            for (index, key) in piece.camera.iter().enumerate() {
                let Some(follow) = &key.follow else { continue };
                let wanted: Vec<u16> = follow.units.iter().filter_map(|unit| blueprints.find(unit)).map(|id| id.0).collect();
                let middle = if follow.side == Side::Fight {
                    fight_focus(snapshot, blueprints)
                } else {
                    let (mut x, mut y, mut n) = (0.0, 0.0, 0.0);
                    for unit in snapshot.units.iter().filter(|unit| unit.team == team_of(follow.side) && !unit.is_structure && (wanted.is_empty() || wanted.contains(&unit.blueprint))) {
                        x += f64::from(unit.x);
                        y += f64::from(unit.y);
                        n += 1.0;
                    }
                    (n > 0.0).then(|| [x / n / 4096.0, y / n / 4096.0])
                };
                if let Some(middle) = middle {
                    let ease = 1.0 - (-dt / 0.8).exp();
                    followed[index] = Some(followed[index].map_or(middle, |was| [was[0] + (middle[0] - was[0]) * ease, was[1] + (middle[1] - was[1]) * ease]));
                }
            }
            let ground = |key: &CameraKey| {
                let index = piece.camera.iter().position(|other| std::ptr::eq(other, key)).expect("one of the piece's keys");
                let base = if key.follow.is_some() { followed[index].unwrap_or([0.0, 0.0]) } else { [0.0, 0.0] };
                [base[0] + key.look_at[0], base[1] + key.look_at[1]]
            };
            let (at, altitude, yaw, pitch) = piece.camera_at(tick, ground);
            camera.look_at(at[0], at[1], altitude);
            camera.set_view(yaw, pitch);
        };
        place(&mut camera, f64::from(piece.start), &world.snapshot(), &world.blueprints, 10.0);
        // The camera eases onto the ground's height under it.
        for _ in 0..100 {
            camera.update(0.1, &map.heights);
        }
        let out = directory.join(&piece.name);
        if let Err(error) = std::fs::create_dir_all(&out) {
            return cannot_start(&format!("cannot make {}: {error}", out.display()));
        }
        let features = map.features(flora_of(&source));
        let mut scene = WorldScene::new(instances::unit_looks(&map.blueprints), &map.heights);
        let mut instances = InstanceBatches::default();
        let mut previous = world.snapshot();
        let mut current = previous.clone();
        let mut saved = 0usize;
        let seconds = |time: f64| time / TICKS_PER_SECOND;
        'frames: for time in piece.frame_ticks(fps) {
            // A frame at `time` is drawn between the ticks either side of it. The ticks before
            // it that no frame falls between are drawn too, unseen, so that smoke, craters and
            // wrecks carry on as they do in the game.
            let wanted_tick = (time.ceil() as u32).max(1);
            while current.tick < wanted_tick {
                if world.match_result.is_some() {
                    break 'frames;
                }
                step(&mut world);
                previous = std::mem::replace(&mut current, world.snapshot());
                if current.tick < wanted_tick {
                    let at = f64::from(current.tick);
                    place(&mut camera, at, &current, &world.blueprints, TICKS_PER_SECOND.recip());
                    camera.update(TICKS_PER_SECOND.recip(), &map.heights);
                    instances.clear();
                    let frame = FrameInputs { previous: &previous, current: &current, alpha: 1.0, eye: camera.eye(), selected: &[], palette: &palette, shown: &current, beams: Some(links::work_beams(&previous, &current, 1.0)), beam_time: seconds(at), wave_time: seconds(at), ground_cover: renderer.quality() == sim_engine::render::pipeline::Quality::High };
                    scene.build(&frame, &features, &mut instances);
                }
            }
            let alpha = (time - f64::from(previous.tick)).clamp(0.0, 1.0);
            place(&mut camera, time, &current, &world.blueprints, piece.speed / fps);
            camera.update(piece.speed / fps, &map.heights);
            instances.clear();
            let frame = FrameInputs { previous: &previous, current: &current, alpha, eye: camera.eye(), selected: &[], palette: &palette, shown: &current, beams: Some(links::work_beams(&previous, &current, alpha)), beam_time: seconds(time), wave_time: seconds(time), ground_cover: renderer.quality() == sim_engine::render::pipeline::Quality::High };
            scene.build(&frame, &features, &mut instances);
            let drawn = FrameScene { camera: &camera, instances: &instances, selection_box: None, time: seconds(time) as f32 };
            let path = out.join(format!("frame_{saved:05}.bmp"));
            if let Err(error) = capture(&mut renderer, &drawn, None, &path, false) {
                println!("set piece: {} failed: {error}", path.display());
            }
            saved += 1;
        }
        println!("set piece: {} saved {saved} frames in {} (ticks {} to {}, {} units at the end)", piece.name, out.display(), piece.start, current.tick, current.units.len());
    }
}

/// Where a set piece's two sides are fighting: the middle of the units and structures with an
/// enemy within `FIGHT_REACH`, or before any are, halfway between the closest two. Aircraft count
/// only where nothing on the ground or at sea is fighting yet, so that a few planes deep over
/// the enemy do not pull the camera off the battle line.
#[cfg(not(target_arch = "wasm32"))]
fn fight_focus(snapshot: &sim_engine::sim::world::SimSnapshot, blueprints: &BlueprintDb) -> Option<[f64; 2]> {
    const FIGHT_REACH: f64 = 700.0;
    let surface = |unit: &&sim_engine::sim::world::UnitView| unit.blueprint == u16::MAX || !blueprints.get(BlueprintId(unit.blueprint)).is_air();
    let at = |unit: &sim_engine::sim::world::UnitView| [f64::from(unit.x) / 4096.0, f64::from(unit.y) / 4096.0];
    let distance2 = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2);
    let focus = |only_surface: bool| {
        let side = |team: Team| -> Vec<[f64; 2]> { snapshot.units.iter().filter(|unit| unit.team == team && (!only_surface || surface(unit))).map(at).collect() };
        let (blue, red) = (side(Team::Blue), side(Team::Red));
        let (mut sum, mut n, mut closest) = ([0.0, 0.0], 0.0, (f64::MAX, [0.0, 0.0]));
        for (mine, theirs) in [(&blue, &red), (&red, &blue)] {
            for &a in mine {
                let mut near = f64::MAX;
                for &b in theirs {
                    let d = distance2(a, b);
                    near = near.min(d);
                    if d < closest.0 {
                        closest = (d, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
                    }
                }
                if near <= FIGHT_REACH * FIGHT_REACH {
                    sum = [sum[0] + a[0], sum[1] + a[1]];
                    n += 1.0;
                }
            }
        }
        (n > 0.0).then(|| [sum[0] / n, sum[1] / n]).ok_or((closest.0 < f64::MAX).then_some(closest.1))
    };
    match focus(true) {
        Ok(fighting) => Some(fighting),
        Err(surface_closest) => focus(false).ok().or(surface_closest),
    }
}

async fn run_windowed(mut seed: u64, mut options: Options, mut map_source: MapSource, map_ref: MapRef, replay: Option<&'static Replay>, online: Option<OnlineMatch>) {
    // A replay is watched like an AI match, with its own fog setting.
    if let Some(replay) = replay {
        options.watch = true;
        options.battle = false;
        options.no_fog = !replay.header.fog;
    }
    let battle = options.battle;
    // Watching plays the soak's match for the seed, with no player, seen from any side.
    let watching = options.watch && !battle;
    let mut watch_view = options.view;
    let map_name = match &map_source {
        MapSource::Skirmish => "Skirmish".to_string(),
        MapSource::Map(map) => display_name(&map.name),
        MapSource::Teams(map, per_team) => format!("{} ({per_team}v{per_team})", display_name(&map.name)),
        MapSource::Playtest => "Playtest".to_string(),
        MapSource::Scenario(scenario) => scenario.title.clone(),
        MapSource::Lesson(_) => "Tutorial".to_string(),
        MapSource::Campaign(level, _) => sim_engine::sim::campaign::all()[*level].title.clone(),
    };
    // The campaign level's briefing, objectives and radio (`sim_engine::campaign_panel`).
    // Not for a replay of a level, which plays the recording back as any replay does.
    let mut campaign = match &map_source {
        MapSource::Campaign(level, _) if replay.is_none() => Some(sim_engine::campaign_panel::CampaignPanel::new(*level)),
        _ => None,
    };
    // The tutorial walking the player through its lessons, each a match of its own on the same
    // ground (`sim_engine::tutorial`).
    let mut tutorial = match &map_source {
        MapSource::Lesson(lesson) => {
            let lessons = sim_engine::sim::lessons::all();
            let index = lessons.iter().position(|other| other.id == lesson.id).unwrap_or(0);
            Some(sim_engine::tutorial::Tutorial::new(lessons, index))
        }
        _ => None,
    };
    // A playtest scenario's materiel on each side at the start, at its tier's prices, and the
    // tier, for its score.
    let scenario_start = match &map_source {
        MapSource::Scenario(scenario) => {
            let db = BlueprintDb::standard();
            let tier = scenario.tier(&db);
            Some((sim_engine::scenario_page::side_materiel(&db, &scenario.blue, tier), sim_engine::scenario_page::side_materiel(&db, &scenario.red, tier), tier))
        }
        _ => None,
    };
    // A lesson shows everything, as its steps talk about what is there.
    let fog = !options.no_fog && tutorial.is_none();
    // Each team's faction (`--factions`, `?factions=`): the Garrison Corps unless chosen.
    let factions = match resolve_factions(options.factions.as_ref()) {
        Ok(factions) => factions,
        Err(message) => return cannot_start(&message),
    };
    let scenario = match (replay, &online) {
        (Some(replay), _) => replay.scenario().expect("checked when opened"),
        // Online, everyone builds the match from the host's settings, and plays their own seat.
        (None, Some(online)) => match online.scenario() {
            Ok(scenario) => {
                set_player_team(online.team(&scenario.world));
                scenario
            }
            Err(message) => return cannot_start(&message),
        },
        (None, None) if battle => make_scenario(seed, battle, &map_source, fog),
        (None, None) => make_scenario(seed, battle, &map_source, fog).with_team_factions(factions),
    };
    // A watcher seeing through one team's eyes starts at its base, as its player would.
    let player_start = scenario.world.starts[if watching { watch_view.unwrap_or(player_team()) } else { player_team() }.index()];
    let map = read_map(&scenario);
    let climate = climate_of(&map_source);
    let is_match = !battle;
    let autotest_seconds = options.autotest_seconds;
    let fast_forward = options.fast_forward;
    let testing_scenario = autotest_seconds.is_some() && scenario_start.is_some();
    // The playtest sandbox is played against a turtle unless asked otherwise.
    let playtest = matches!(map_source, MapSource::Playtest);
    let difficulty = options.difficulty.unwrap_or(if playtest { Difficulty::Normal } else { Difficulty::Easy });
    let strategy = match options.strategy.as_deref() {
        Some("random") => Strategy::random(seed, 1),
        Some(name) => Strategy::named(name).expect("checked when read"),
        None if playtest => Strategy::named("turtle").expect("data/ai_strategies.toml has turtle"),
        None => Strategy::balanced(),
    };

    let mut autotest = autotest_seconds.map(|seconds| Autotest::new(seconds, options.capture_dir.clone(), options.look_at));
    let source = match (autotest_seconds, battle) {
        _ if replay.is_some() => CommandSource::Replay(replay.expect("just checked")),
        // Playtest captures use the same opening orders as interactive play.
        (_, false) if scenario_start.is_some() || tutorial.is_some() => CommandSource::Player,
        (_, false) if campaign.is_some() => CommandSource::Campaign(campaign.as_ref().map_or(0, sim_engine::campaign_panel::CampaignPanel::index)),
        (Some(seconds), true) => CommandSource::Script { seed, ticks: fast_forward + seconds * 10 },
        (Some(seconds), false) => CommandSource::AiVsAi { seed, ticks: fast_forward + seconds * 10 },
        (None, true) => CommandSource::Player,
        (None, false) if watching => watch_source(seed, map_source.per_team(), map_source.map_units()),
        (None, false) => CommandSource::PlayerVsAi { seed, difficulty, strategy },
    };
    let viewer = if watching { watch_view } else { is_match.then_some(player_team()) };
    // A campaign level waits behind its briefing.
    let briefing = campaign.is_some() && (autotest_seconds.is_none() || fast_forward == 0);
    // A match opens with planetfall (`render::planetfall`): not a lesson, which starts over what
    // it teaches, nor a scenario, nor one joined part way through, nor a test run, unless asked.
    let entrance_wanted = is_match && tutorial.is_none() && scenario_start.is_none() && fast_forward == 0 && options.entrance.unwrap_or(autotest_seconds.is_none() || options.entrance_capture.is_some());
    // Played on this machine, the match waits for it, so that nobody loses a moment of play.
    // Online, the relay keeps the time, and the pods come down as the match begins.
    let entrance_holds = entrance_wanted && online.is_none();
    let mut driver_options = DriverOptions { viewer, fast_forward_ticks: fast_forward, start_paused: testing_scenario || briefing || entrance_holds, linger: watching && autotest_seconds.is_none() };
    // Every match and watched AI match is recorded, for saving as a replay; a replay itself,
    // the battle and the playtest scenarios are not.
    let players_of_match = scenario.world.players.clone();
    let record = (is_match && replay.is_none() && online.is_none() && scenario_start.is_none() && tutorial.is_none()).then(|| RecordAs { map: map_ref.clone(), seed, per_team: map_source.per_team(), human: !watching, map_name: map_name.clone() });
    // What built the match, to build it again in a worker in the browser. Not for test runs,
    // which report the world's own checksum, nor the tutorial or a campaign level, whose
    // scripts run on the page, nor online play, whose ticks come from the relay, nor where the page is asked to keep it (`?worker=off`).
    let worker_map = (autotest_seconds.is_none() && tutorial.is_none() && campaign.is_none() && online.is_none() && !options.no_worker).then(|| map_ref.clone());
    let per_team = map_source.per_team();
    let recipe_for = move |seed: u64, battle: bool| worker_map.clone().map(|map| MatchRecipe { map, seed, per_team, fog, battle, factions });
    // A person's match against the AI, a campaign level, or an online match adds to the world
    // tally: not a watched match, a replay, the tutorial, a playtest scenario, the battle, or a
    // test run. Each player of an online match reports it under its id, and it counts once.
    let tally_counts = is_match && !watching && replay.is_none() && tutorial.is_none() && scenario_start.is_none() && autotest_seconds.is_none() && fast_forward == 0;
    let online_seat = online.as_ref().map(OnlineMatch::seat);
    let tally_server = options.online.clone().unwrap_or_else(tally_server);
    let new_tally = move || tally_counts.then(|| sim_engine::world_tally::Reporter::local(&tally_server));
    let mut session = match online {
        Some(online) => Session::start_online(scenario, online, viewer),
        None => Session::start(scenario, source, driver_options, record.clone(), recipe_for(seed, battle)),
    };
    session.tally = match &online_seat {
        Some(seat) => tally_counts.then(|| sim_engine::world_tally::Reporter::online(&seat.server, &seat.match_id)),
        None => new_tally(),
    };
    // The tick a replay's timeline is being dragged to, while it is.
    let mut scrub: Option<u32> = None;
    // Observer mode (observer.rs): each player's name, the player picked, what the graph shows,
    // and each player's figures over the match.
    let player_names: Vec<String> = match replay {
        Some(replay) => replay.header.players.iter().map(|player| player.name.clone()).collect(),
        None => (0..players_of_match.len()).map(|slot| sim_engine::observer::default_name(&players_of_match, slot, !watching)).collect(),
    };
    let mut watch_focus: Option<usize> = None;
    let mut observer_measure = sim_engine::observer::Measure::default();
    let mut observer_history = sim_engine::observer::History::default();
    let mut summary_state = sim_engine::match_summary::SummaryState::default();
    #[cfg(not(target_arch = "wasm32"))]
    let replay_figures = replay.map(sim_engine::observer::backfill);

    let event_loop = EventLoop::new().expect("event loop starts");
    let builder = WindowBuilder::new().with_title(sim_engine::site::site().name.as_str());
    #[cfg(not(target_arch = "wasm32"))]
    let builder = builder.with_inner_size(LogicalSize::new(1440.0, 900.0));
    // In the browser, a canvas the page sizes, which keeps the keys and right-clicks it is given.
    #[cfg(target_arch = "wasm32")]
    let builder = {
        use winit::platform::web::WindowBuilderExtWebSys;
        builder.with_append(true).with_prevent_default(true).with_focusable(true)
    };
    let window = Arc::new(builder.build(&event_loop).expect("window opens"));
    let size = window.inner_size();
    let mut renderer = Renderer::new_async(Arc::clone(&window), &map.heights, map.fog_side).await;
    renderer.set_water_level(map.water_level);
    renderer.set_climate(&climate);
    if let Some(quality) = options.quality {
        renderer.set_quality(quality);
    }
    if options.bloom {
        renderer.set_bloom(true);
    }
    // Timing on the graphics card, for the autotest's report. Not while capturing, which
    // disturbs frame timing anyway.
    if autotest.is_some() && options.capture_dir.is_none() {
        renderer.start_gpu_timing();
    }
    let mut camera = Camera::new(map.map_units, [f64::from(size.width.max(1)), f64::from(size.height.max(1))]);
    if is_match {
        camera.set_min_altitude(SKIRMISH_MIN_ALTITUDE);
        camera.look_at(raw_to_world(player_start.x.to_bits()), raw_to_world(player_start.y.to_bits()), STARTING_ALTITUDE);
    }
    // A watcher who sees everything starts over the middle, high enough for both bases.
    if watching && watch_view.is_none() {
        camera.look_at(map.map_units / 2.0, map.map_units / 2.0, camera.max_altitude() * WATCH_ALTITUDE_FRACTION);
    }
    // A lesson starts over what it is about.
    if let Some([x, y, altitude]) = tutorial.as_ref().and_then(|tutorial| tutorial.lesson().camera) {
        camera.look_at(f64::from(x), f64::from(y), f64::from(altitude));
    }
    if let Some([x, y, altitude]) = campaign.as_ref().map(|campaign| campaign.level().camera) {
        camera.look_at(f64::from(x), f64::from(y), f64::from(altitude));
    }
    if let Some([x, y, altitude]) = autotest.as_ref().and_then(|test| test.look_at) {
        camera.look_at(x, y, altitude);
    }
    // Where the match's opening hands the camera back: where it would have started.
    let opening_view = [camera.focus()[0], camera.focus()[1], camera.altitude()];
    // The opening: waiting for the first snapshot (a campaign level's, for its briefing to
    // close), then under way, with whether it holds the camera and the match's clock.
    let mut entrance_pending = entrance_wanted && campaign.is_none();
    let mut entrance: Option<Planetfall> = None;
    let mut entrance_camera = false;
    let mut entrance_held = entrance_holds;
    #[cfg(not(target_arch = "wasm32"))]
    let mut entrance_frames = 0_u32;
    // Whether the fog has been cleared for seeing everything, since snapshots then carry none.
    let mut fog_cleared = false;
    // Which kinds of range are outlined for all the viewer's units, and those outlines' rings,
    // gathered again only when the snapshot, the toggles, or the view changes.
    let mut range_toggles = ui::RangeToggles::default();
    // Whether allies each show in their own color or all in one, which the person switches with
    // F9 or the button at the top. It lasts through a restart.
    let mut ally_colors = AllyColors::default();
    let mut overlay_cache: ((u32, ui::RangeToggles, Option<Team>), ui::RangeRings) = ((u32::MAX, range_toggles, None), Vec::new());

    let egui_context = egui::Context::default();
    ui::install_fonts(&egui_context);
    ui::install_style(&egui_context);
    sim_engine::hud::install_portraits(&egui_context);
    let mut minimap = sim_engine::minimap::Minimap::default();
    let mut egui_state = egui_winit::State::new(
        egui_context.clone(),
        egui::ViewportId::ROOT,
        &window,
        Some(window.scale_factor() as f32),
        None,
    );

    let mut selection = Selection::default();
    selection.set_armed(sim_engine::input::selection::army_table(&map.blueprints));
    selection.set_commanders(sim_engine::input::selection::commander_table(&map.blueprints));
    let mut placing: Option<BlueprintId> = None;
    let mut armed: Option<ArmedOrder> = None;
    // Where a Shift-drag row of structures began, while the button is held.
    let mut line_start: Option<(u32, u32)> = None;
    let mut orders_view_strength = 0.0_f32;
    let clock = Instant::now();
    let mut feedback = OrderFeedback::default();
    // One entry for each patrol point right-clicked while P is held: once there is one, the
    // patrol is under way, and the rest join its loop.
    let mut patrol_points: Vec<Vec2Fp> = Vec::new();
    // Whether P is held down.
    let mut patrol_held = false;
    let mut pause_chord = false;
    let mut last_frame = Instant::now();
    let mut frames_seen = 0usize;
    let mut held_keys = [false; 4];
    // Space held: when it went down, whether the mouse has turned the camera since, and where
    // the cursor last was.
    let mut orbit_key: Option<(Instant, bool, [f64; 2])> = None;
    let (mut alt_held, mut shift_held, mut command_held) = (false, false, false);
    let mut hotkey_actions: Vec<UiAction> = Vec::new();
    let mut quick_select = QuickSelectState::default();
    let mut control_groups = ControlGroups::default();
    // An order being dragged, and where the drag started.
    let mut order_drag: Option<(OrderHandle, [f64; 2])> = None;
    // A move whose button is still down, previewed and turned by dragging (`HeldMove`).
    let mut held_move: Option<HeldMove> = None;
    // How many cancelled orders the player has been told about.
    let mut cancelled_seen = 0;
    // The selection last frame, so that a new one opens the build bars at its highest level.
    let mut last_selected: Vec<SimId> = Vec::new();
    let mut attack_alarm = AttackAlarm::default();
    // The player's settings, kept between matches (src/settings.rs), and the menu that changes
    // them. What was last saved and put into effect, to see what changed.
    // Test runs neither read nor keep them, so that their pictures never depend on the machine.
    let keep_settings = autotest.is_none();
    let mut settings = if keep_settings { settings::load() } else { Settings::default() };
    let mut saved_settings = settings.clone();
    // Graphics asked for on the command line, or by the page's match setup, hold over the
    // settings. The page's choices become the settings, as the page is where they are picked;
    // the command line's are for this run only.
    if let Some(quality) = options.quality {
        settings.quality = match quality {
            Quality::Low => settings::QualityChoice::Low,
            Quality::High => settings::QualityChoice::High,
        };
    }
    if options.bloom_given {
        settings.bloom = options.bloom;
    }
    if !cfg!(target_arch = "wasm32") {
        saved_settings.quality = settings.quality;
        saved_settings.bloom = settings.bloom;
    }
    let mut game_menu = GameMenu::default();
    // Which letter key does which letter's work, and the keys put into effect.
    let mut keymap = settings.keymap();
    hotkeys::show_keymap(keymap);
    let mut applied_keys = settings.keys.clone();
    // The interface size in effect: a new size waits until the mouse button is let go, so that
    // the slider does not move under the pointer while being dragged.
    let mut ui_scale = settings.ui_scale;
    // The graphics settings put into effect, none at first.
    let mut applied_quality = None;
    let mut applied_bloom = None;
    let mut cursor_inside = true;
    egui_context.options_mut(|options| options.zoom_with_keyboard = false);
    // How fast each unit in view is moving, for the sound of ships, engines, and aircraft.
    let mut movement = audio::Movement::default();
    // The snapshot whose one-shot sounds have been played: each is heard once.
    let mut heard_tick = None;
    // The last tick checked for guns that shake the view.
    let mut jolt_tick = None;
    // Whether the player has clicked or pressed a key yet, which the browser waits for before it
    // plays any sound.
    let mut sound_unlocked = false;
    // Test runs stay silent. The game plays on without sound if there is no device. Browsers
    // only let sound start once the page has been clicked or typed on: the first click or key
    // press resumes it (`sound_unlocked`).
    let sound = (is_match && !watching && autotest_seconds.is_none()).then(SoundEngine::start).and_then(|started| match started {
        Ok(engine) => Some(engine),
        Err(error) => {
            eprintln!("playing without sound: {error}");
            None
        }
    });
    let mut scene_instances = InstanceBatches::default();
    // The waves move on wall time, so that they keep moving while the game is paused and do
    // not race when it runs fast.
    let wave_clock = Instant::now();
    let mut title_timer = Instant::now();
    let mut title_frames = 0u32;
    let mut autotest_selected = false;
    // The stress test's units have no blueprints, and stay plain cubes.
    let mut world_scene = WorldScene::new(instances::unit_looks(&map.blueprints), &map.heights);
    let map_features = map.features(flora_of(&map_source));

    #[cfg(not(target_arch = "wasm32"))]
    event_loop.set_control_flow(ControlFlow::Poll);
    #[cfg(target_arch = "wasm32")]
    event_loop.set_control_flow(ControlFlow::Wait);
    let handle_event = move |event: Event<()>, target: &winit::event_loop::EventLoopWindowTarget<()>| match event {
            #[cfg(target_arch = "wasm32")]
            Event::NewEvents(winit::event::StartCause::Init) => window.request_redraw(),
            #[cfg(not(target_arch = "wasm32"))]
            Event::AboutToWait => window.request_redraw(),
            Event::WindowEvent { event, .. } => {
                let response = egui_state.on_window_event(&window, &event);
                // The browser lets sound start only from a click or key press on the page.
                let gesture = matches!(event, WindowEvent::MouseInput { state: ElementState::Pressed, .. })
                    || matches!(&event, WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed);
                if gesture && !sound_unlocked {
                    sound_unlocked = true;
                    if let Some(engine) = &sound {
                        engine.resume();
                    }
                }
                // Any key or click skips the match's opening, and does nothing else.
                if gesture && entrance_camera {
                    if let Some(opening) = entrance.as_mut() {
                        opening.skip();
                    }
                    return;
                }
                // With the menu open, keys go to it: Esc or F10 steps back or closes it, and no
                // key gives orders. Keys let go still count, so that none stays held.
                if game_menu.is_open() {
                    if let WindowEvent::KeyboardInput { event: key, .. } = &event {
                        // The Keys page waiting for a key: a letter key takes the letter asked about.
                        let letter = match key.physical_key {
                            PhysicalKey::Code(code) => hotkeys::LETTER_CODES.iter().position(|&letter| letter == code).map(|index| (b'A' + index as u8) as char),
                            PhysicalKey::Unidentified(_) => None,
                        };
                        if let (Some(letter), true, true) = (letter, game_menu.capturing().is_some(), key.state == ElementState::Pressed) {
                            game_menu.capture(&mut settings, letter);
                            return;
                        }
                        if key.state == ElementState::Pressed && !key.repeat && matches!(key.physical_key, PhysicalKey::Code(KeyCode::Escape | KeyCode::F10)) {
                            let still_open = key.physical_key == PhysicalKey::Code(KeyCode::Escape) && game_menu.back();
                            if !still_open {
                                close_menu(&mut game_menu, &session);
                            }
                        }
                        return;
                    }
                }
                match event {
                    WindowEvent::CloseRequested => {
                        report_vault(keep_in_vault(&mut session, VaultSave::Now));
                        target.exit();
                    }
                    WindowEvent::Resized(new_size) => {
                        renderer.resize(new_size.width, new_size.height);
                        camera.set_viewport([f64::from(new_size.width.max(1)), f64::from(new_size.height.max(1))]);
                        #[cfg(target_arch = "wasm32")]
                        window.request_redraw();
                    }
                    WindowEvent::ModifiersChanged(modifiers) => {
                        alt_held = modifiers.state().alt_key();
                        command_held = modifiers.state().super_key() || modifiers.state().control_key();
                        shift_held = modifiers.state().shift_key();
                    }
                    WindowEvent::CursorMoved { position, .. } => {
                        // With Space held, the mouse turns the camera round the middle of the view.
                        if let Some((_, moved, last)) = &mut orbit_key {
                            let (dx, dy) = (position.x - last[0], position.y - last[1]);
                            if dx != 0.0 || dy != 0.0 {
                                camera.orbit(dx * ORBIT_RADIANS_PER_PIXEL, -dy * ORBIT_DEGREES_PER_PIXEL);
                                *moved = true;
                            }
                            *last = [position.x, position.y];
                        }
                        selection.move_cursor([position.x, position.y]);
                    }
                    WindowEvent::CursorLeft { .. } => cursor_inside = false,
                    WindowEvent::CursorEntered { .. } => cursor_inside = true,
                    // Space let go while the window was elsewhere: back to the usual view.
                    WindowEvent::Focused(false) => {
                        held_move = None;
                        orbit_key = None;
                        camera.end_orbit();
                    }
                    WindowEvent::MouseWheel { delta, .. } if !response.consumed => {
                        let steps = match delta {
                            MouseScrollDelta::LineDelta(_, y) => f64::from(y),
                            MouseScrollDelta::PixelDelta(PhysicalPosition { y, .. }) => y / 40.0,
                        };
                        let anchor = camera.screen_to_ground(selection.cursor(), &map.heights);
                        camera.zoom(steps, anchor);
                    }
                    // A watcher selects nothing and gives no orders.
                    WindowEvent::MouseInput { .. } if watching => {}
                    // A held move goes when its button comes up, facing the way it was dragged.
                    WindowEvent::MouseInput { state: ElementState::Released, button, .. } if held_move.as_ref().is_some_and(|held| held.button == button) => {
                        let held = held_move.take().expect("just checked");
                        held.release(&session, &selection, &camera, &map, &mut feedback, clock.elapsed().as_secs_f64());
                        if button == MouseButton::Left {
                            selection.set_clock(clock.elapsed().as_secs_f64());
                            selection.finish_drag(&session.current.units, &camera, player_team(), shift_held);
                        }
                    }
                    WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } if order_drag.is_some() => {
                        let (handle, start) = order_drag.take().expect("just checked");
                        placing = None;
                        let cursor = selection.cursor();
                        if (cursor[0] - start[0]).hypot(cursor[1] - start[1]) < MIN_ORDER_DRAG_PIXELS {
                            // Barely moved, so this was a Shift-click on whatever is there.
                            selection.set_clock(clock.elapsed().as_secs_f64());
                            selection.begin_drag();
                            selection.finish_drag(&session.current.units, &camera, player_team(), shift_held);
                        } else {
                            drop_order(&session, &selection, &camera, &map, &mut feedback, &handle, window.scale_factor());
                        }
                    }
                    WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
                        if let (Some(start), Some(blueprint)) = (line_start.take(), placing) {
                            let unit = map.blueprints.get(blueprint);
                            let footprint = unit.footprint;
                            let end = camera.screen_to_ground(selection.cursor(), &map.heights).map_or(start, |ground| placement_cell(ground, footprint));
                            // Deposits are never in a row, so an extractor stays where it snapped.
                            let cells = if unit.requires_deposit || unit.requires_vent { vec![start] } else { line_cells(start, end, footprint) };
                            let placed = place_structures(&session, &selection, &map, &mut feedback, blueprint, &cells, true);
                            if placed && !shift_held {
                                placing = None;
                            }
                        }
                        selection.set_clock(clock.elapsed().as_secs_f64());
                        selection.finish_drag(&session.current.units, &camera, player_team(), shift_held);
                    }
                    WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } if !response.consumed => match button {
                        MouseButton::Left => {
                            if let Some(order) = armed {
                                match order {
                                    // With Shift, each click queues another, and the order stays armed.
                                    // Each goes when the button comes up, so that holding it
                                    // shows where the units end up and a drag turns them.
                                    ArmedOrder::Move => {
                                        if !shift_held {
                                            armed = None;
                                        }
                                        let now = clock.elapsed().as_secs_f64();
                                        held_move = HeldMove::press(&session, &selection, &camera, &map, &mut feedback, MouseButton::Left, now, (false, shift_held, false), "The selected units cannot move", move_orders).0;
                                    }
                                    ArmedOrder::AttackMove => {
                                        if !shift_held {
                                            armed = None;
                                        }
                                        let now = clock.elapsed().as_secs_f64();
                                        held_move = HeldMove::press(&session, &selection, &camera, &map, &mut feedback, MouseButton::Left, now, (true, shift_held, false), "The selected units cannot do that", right_click_orders).0;
                                    }
                                    ArmedOrder::Formation => {
                                        if !shift_held {
                                            armed = None;
                                        }
                                        let plan = if alt_held { right_click_orders } else { move_orders };
                                        let now = clock.elapsed().as_secs_f64();
                                        held_move = HeldMove::press(&session, &selection, &camera, &map, &mut feedback, MouseButton::Left, now, (alt_held, shift_held, true), "The selected units cannot move", plan).0;
                                    }
                                    ArmedOrder::AttackGround => {
                                        if issue_planned_orders(&session, &selection, &camera, &map, &mut feedback, false, false, false, "Nothing selected can fire at that", attack_ground_orders) && !shift_held {
                                            armed = None;
                                        }
                                    }
                                    // A click patrols there at once; with Shift, after what the units are doing,
                                    // and each further Shift-click joins the loop, with patrol still armed.
                                    ArmedOrder::Patrol => {
                                        if patrol_to_cursor(&session, &selection, &camera, &map, &mut feedback, shift_held) && !shift_held {
                                            armed = None;
                                        }
                                    }
                                    ArmedOrder::Discharge => {
                                        if issue_planned_orders(&session, &selection, &camera, &map, &mut feedback, false, false, false, "Click an enemy to Discharge", discharge_orders) {
                                            if !shift_held {
                                                armed = None;
                                            }
                                            // It waits for the energy, so say so.
                                            let needed = map.blueprints.iter().find_map(|unit| unit.discharge).map_or(0, |discharge| discharge.energy_required.to_num::<i64>());
                                            if session.current.economy.energy < needed {
                                                feedback.show_rejected(None, &format!("Discharge is waiting for {needed} energy in store"));
                                            }
                                        }
                                    }
                                    // With Shift, it stays armed for another launch.
                                    ArmedOrder::Launch => {
                                        if issue_planned_orders(&session, &selection, &camera, &map, &mut feedback, false, false, false, "Click an enemy or the ground within the launchers' reach", launch_orders) && !shift_held {
                                            armed = None;
                                        }
                                    }
                                    ArmedOrder::Capture => {
                                        if issue_planned_orders(&session, &selection, &camera, &map, &mut feedback, false, shift_held, false, "Click an enemy unit or structure to capture", capture_orders) && !shift_held {
                                            armed = None;
                                        }
                                    }
                                    ArmedOrder::Repair => {
                                        if issue_planned_orders(&session, &selection, &camera, &map, &mut feedback, false, shift_held, false, "Click a friendly unit that is being built, damaged, or building something", repair_orders) && !shift_held {
                                            armed = None;
                                        }
                                    }
                                    ArmedOrder::Unload => {
                                        let transports = ui::loaded_transports(&session.current, selection.selected());
                                        let ground = camera.screen_to_ground(selection.cursor(), &map.heights);
                                        match ground {
                                            _ if transports.is_empty() => feedback.show_rejected(None, "No transports selected with anything on board"),
                                            Some(point) => {
                                                armed = None;
                                                let order = SimCommand::Unload { transports, point: Vec2Fp::new(Fp::from_num(point[0]), Fp::from_num(point[1])) };
                                                feedback.show_orders(std::slice::from_ref(&order), ground_point(ground, &map.heights), &map.blueprints, "");
                                                session.send(order);
                                            }
                                            None => feedback.show_rejected(None, "Click the ground to unload"),
                                        }
                                    }
                                    // With Shift, it queues and stays armed for another.
                                    ArmedOrder::Spread => {
                                        let units = mobile_units(selection.selected(), &session.current.units, &map.blueprints);
                                        let ground = camera.screen_to_ground(selection.cursor(), &map.heights);
                                        match ground {
                                            _ if units.is_empty() => feedback.show_rejected(None, "No units selected that can move"),
                                            Some(point) => {
                                                if !shift_held {
                                                    armed = None;
                                                }
                                                let order = SimCommand::SpreadAttack { units, goal: Vec2Fp::new(Fp::from_num(point[0]), Fp::from_num(point[1])), queued: shift_held };
                                                let (orders, held) = spare_enhancing(&session, vec![order]);
                                                let reason = if held { sim_engine::input::orders::ENHANCING_HELD } else { "" };
                                                feedback.show_orders(&orders, ground_point(ground, &map.heights), &map.blueprints, reason);
                                                for order in orders {
                                                    session.send(order);
                                                }
                                            }
                                            None => feedback.show_rejected(None, "Click the ground to attack"),
                                        }
                                    }
                                    ArmedOrder::Teleport => {
                                        let units = ui::teleporters(&session.current, selection.selected(), &map.blueprints);
                                        let ground = camera.screen_to_ground(selection.cursor(), &map.heights);
                                        match ground {
                                            _ if units.is_empty() => feedback.show_rejected(None, "No units selected that can teleport"),
                                            Some(point) if ui::senses_spot(&session.current, point) => {
                                                armed = None;
                                                let order = SimCommand::Teleport { units, point: Vec2Fp::new(Fp::from_num(point[0]), Fp::from_num(point[1])) };
                                                feedback.show_orders(std::slice::from_ref(&order), ground_point(ground, &map.heights), &map.blueprints, "");
                                                session.send(order);
                                            }
                                            // Stays armed, so that the player can try again.
                                            _ => feedback.show_rejected(None, "Can't teleport there: out of sight and radar"),
                                        }
                                    }
                                    ArmedOrder::Assist => {
                                        // Stays armed after a miss, so that the player can try again.
                                        if issue_planned_orders(&session, &selection, &camera, &map, &mut feedback, false, shift_held, false, "Click a friendly unit to assist", assist_orders) && !shift_held {
                                            armed = None;
                                        }
                                    }
                                }
                            } else if let Some(blueprint) = placing {
                                let ground = camera.screen_to_ground(selection.cursor(), &map.heights);
                                let pending = pending_builds(&session.current);
                                let target = placement_target(
                                    &map.placement_map(),
                                    blueprint,
                                    selection.cursor(),
                                    ground,
                                    &camera,
                                    &map.heights,
                                    &session.current.units,
                                    &pending,
                                    window.scale_factor(),
                                );
                                if let Some(cell) = target {
                                    if shift_held {
                                        // Placed on release, as one building or a row if the mouse moved.
                                        line_start = Some(cell);
                                    } else if place_structures(&session, &selection, &map, &mut feedback, blueprint, &[cell], false) {
                                        placing = None;
                                    }
                                }
                            } else {
                                // With Shift held, an order's icon can be picked up.
                                let handles = if is_match && shift_held { ui::order_handles(&session.current) } else { Vec::new() };
                                match ui::handle_under_cursor(&handles, &camera, selection.cursor(), window.scale_factor()) {
                                    Some(index) => {
                                        let handle = handles[index].clone();
                                        if let DraggableOrder::Build { task: BuildTask::Build { blueprint, .. }, .. } = handle.order {
                                            // Shows the same preview, grid, and deposits as placing a new one.
                                            placing = Some(blueprint);
                                        }
                                        order_drag = Some((handle, selection.cursor()));
                                    }
                                    None => selection.begin_drag(),
                                }
                            }
                        }
                        MouseButton::Right => {
                            line_start = None;
                            if held_move.as_ref().is_some_and(|held| held.button == MouseButton::Left) {
                                // Right-click lets a held move go without giving it.
                                held_move = None;
                            } else if order_drag.take().is_some() {
                                // Right-click cancels the drag, and the order stays where it was.
                                placing = None;
                            } else if armed.take().is_some() || placing.take().is_some() {
                                // Right-click only cancels what was armed.
                                patrol_points.clear();
                            } else if patrol_held {
                                // Each right-click while P is held is a patrol point: the first starts the
                                // patrol, and the rest join its loop.
                                let queued = shift_held || !patrol_points.is_empty();
                                if patrol_to_cursor(&session, &selection, &camera, &map, &mut feedback, queued) {
                                    patrol_points.push(Vec2Fp::ZERO);
                                }
                            } else if selection.selected().is_empty() {
                                // With nothing selected there is nothing to order, so the camera
                                // jumps to put the spot clicked in the middle of the view, at the
                                // same zoom.
                                if let Some([x, y]) = camera.screen_to_ground(selection.cursor(), &map.heights) {
                                    camera.look_at(x, y, 0.0);
                                }
                            } else {
                                // Ctrl (or Cmd) makes a move a formation move. A move goes when
                                // the button comes up, so that holding it shows where the units
                                // end up and a drag turns them; anything else goes now.
                                let now = clock.elapsed().as_secs_f64();
                                let reason = if alt_held { "The selected units cannot do that" } else { right_click_refusal(&session, &selection, &camera, &map) };
                                held_move = HeldMove::press(&session, &selection, &camera, &map, &mut feedback, MouseButton::Right, now, (alt_held, shift_held, command_held), reason, right_click_orders).0;
                            }
                        }
                        _ => {}
                    },
                    WindowEvent::KeyboardInput { event, .. } if !response.consumed => {
                        let pressed = event.state == ElementState::Pressed;
                        // Letter keys the player moved do the work of the key they are on.
                        let physical_key = match event.physical_key {
                            PhysicalKey::Code(code) => PhysicalKey::Code(keymap.translate(code)),
                            other => other,
                        };
                        match physical_key {
                            PhysicalKey::Code(KeyCode::ArrowUp) => held_keys[0] = pressed,
                            PhysicalKey::Code(KeyCode::ArrowDown) => held_keys[1] = pressed,
                            PhysicalKey::Code(KeyCode::ArrowLeft) => held_keys[2] = pressed,
                            PhysicalKey::Code(KeyCode::ArrowRight) => held_keys[3] = pressed,
                            // Held, the mouse orbits the camera round the middle of the view, and
                            // letting go puts it back as it usually looks. A quick tap that does not
                            // move the mouse jumps to the commander, or pauses a watched match.
                            PhysicalKey::Code(KeyCode::Space) => {
                                if pressed {
                                    if orbit_key.is_none() {
                                        orbit_key = Some((Instant::now(), false, selection.cursor()));
                                    }
                                } else if let Some((since, moved, _)) = orbit_key.take() {
                                    camera.end_orbit();
                                    if !moved && since.elapsed() < SPACE_TAP {
                                        if watching {
                                            hotkey_actions.push(UiAction::TogglePause);
                                        } else if is_match {
                                            if let Some(commander) = commander_of(&session.current, &map.blueprints) {
                                                let index = session.current.units.binary_search_by_key(&commander, |unit| unit.id).expect("found in this list");
                                                let unit = &session.current.units[index];
                                                camera.look_at(raw_to_world(unit.x), raw_to_world(unit.y), 0.0);
                                                selection.select(vec![commander]);
                                            }
                                        }
                                    }
                                }
                            }
                            // A watcher's keys: pause, whose sight, speed, and ally colors. No other key
                            // gives orders.
                            PhysicalKey::Code(code) if watching => {
                                if pressed && !event.repeat {
                                    let speed = session.driver.as_ref().map_or(1, SimDriver::speed);
                                    match code {
                                        KeyCode::KeyS if command_held => hotkey_actions.push(UiAction::SaveReplay),
                                        KeyCode::BracketLeft if replay.is_some() => hotkey_actions.push(UiAction::Seek(session.current.tick.saturating_sub(ui::TIMELINE_JUMP_TICKS))),
                                        KeyCode::BracketRight if replay.is_some() => hotkey_actions.push(UiAction::Seek(session.current.tick + ui::TIMELINE_JUMP_TICKS)),
                                        KeyCode::KeyV => hotkey_actions.push(UiAction::SetView(ui::next_watch_view(watch_view))),
                                        KeyCode::Minus => hotkey_actions.push(UiAction::SetSpeed(ui::step_watch_speed(speed, false))),
                                        KeyCode::Equal => hotkey_actions.push(UiAction::SetSpeed(ui::step_watch_speed(speed, true))),
                                        KeyCode::F9 => hotkey_actions.push(UiAction::ToggleAllyColors),
                                        KeyCode::Escape | KeyCode::F10 => hotkey_actions.push(UiAction::OpenMenu),
                                        _ => {}
                                    }
                                }
                            }
                            // Esc lets a held move go without giving it.
                            PhysicalKey::Code(KeyCode::Escape) if pressed && held_move.is_some() => {
                                held_move = None;
                            }
                            PhysicalKey::Code(KeyCode::Escape) if pressed && order_drag.is_some() => {
                                order_drag = None;
                                placing = None;
                            }
                            // Esc lets go of what is armed or being placed, then of the selection,
                            // and with nothing left to let go of, opens the menu.
                            PhysicalKey::Code(KeyCode::Escape) if pressed => {
                                line_start = None;
                                let was_armed = armed.take().is_some();
                                patrol_points.clear();
                                if placing.take().is_none() && !was_armed {
                                    if selection.selected().is_empty() {
                                        if !event.repeat {
                                            hotkey_actions.push(UiAction::OpenMenu);
                                        }
                                    } else {
                                        selection.clear();
                                    }
                                }
                            }
                            PhysicalKey::Code(KeyCode::F10) if pressed && !event.repeat => hotkey_actions.push(UiAction::OpenMenu),
                            // Ctrl (or Cmd) + S saves a replay of the match so far.
                            PhysicalKey::Code(KeyCode::KeyS) if pressed && command_held && is_match => {
                                if !event.repeat {
                                    hotkey_actions.push(UiAction::SaveReplay);
                                }
                            }
                            // Ctrl (or Cmd) + P stops the clock. Its release is not a patrol tap.
                            PhysicalKey::Code(KeyCode::KeyP) if pressed && command_held && is_match => {
                                if !event.repeat {
                                    pause_chord = true;
                                    toggle_pause(&session);
                                }
                            }
                            PhysicalKey::Code(KeyCode::KeyP) if !pressed && pause_chord => pause_chord = false,
                            PhysicalKey::Code(KeyCode::KeyP) => {
                                if pressed {
                                    patrol_held = true;
                                } else {
                                    patrol_held = false;
                                    if !patrol_points.is_empty() {
                                        // Points were placed while it was held: the patrol is already under way.
                                        patrol_points.clear();
                                    } else if ui::has_mobile_units(&session.current, selection.selected()) {
                                        // A tap, with no points placed while holding it.
                                        armed = Some(ArmedOrder::Patrol);
                                        placing = None;
                                        line_start = None;
                                    } else if selection.selected().is_empty() {
                                        feedback.show_rejected(None, "No units selected");
                                    } else {
                                        feedback.show_rejected(None, "Not available for this selection");
                                    }
                                }
                            }
                            // Control or Command saves a group, and the number alone brings it back.
                            PhysicalKey::Code(code) if pressed && !event.repeat && is_match && hotkeys::group_for(code).is_some() => {
                                let group = hotkeys::group_for(code).expect("just checked");
                                if command_held {
                                    if selection.selected().is_empty() {
                                        // Saving nothing means forgetting what was saved.
                                        if control_groups.clear(group) {
                                            feedback.set_label(MarkerKind::Move, format!("Group {group} cleared"));
                                        } else {
                                            feedback.show_rejected(None, &format!("Group {group} is already empty"));
                                        }
                                    } else {
                                        control_groups.store(group, selection.selected());
                                        feedback.set_label(MarkerKind::Move, format!("Group {group} saved: {} units", selection.selected().len()));
                                    }
                                } else {
                                    let members = control_groups.recall(group, &session.current.units).to_vec();
                                    if members.is_empty() {
                                        feedback.show_rejected(None, &format!("Group {group} is empty"));
                                    } else {
                                        // Pressing the key again straight away jumps the camera to the group.
                                        if control_groups.recalled_twice(group, clock.elapsed().as_secs_f64()) {
                                            if let Some([x, y]) = group_center(&members, &session.current.units) {
                                                camera.look_at(x, y, 0.0);
                                            }
                                        }
                                        selection.select(members);
                                        armed = None;
                                        placing = None;
                                        line_start = None;
                                        patrol_points.clear();
                                    }
                                }
                            }
                            // Ctrl+A selects the whole army: every unit that fights, or every unit if none does.
                            PhysicalKey::Code(KeyCode::KeyA) if pressed && !event.repeat && command_held && is_match && !watching => {
                                selection.select_all(&session.current.units, player_team());
                                armed = None;
                                placing = None;
                                line_start = None;
                                patrol_points.clear();
                            }
                            // Ctrl+C arms a capture.
                            PhysicalKey::Code(KeyCode::KeyC) if pressed && !event.repeat && command_held && is_match => {
                                if ui::has_mobile_builders(&session.current, selection.selected(), &map.blueprints) {
                                    armed = Some(ArmedOrder::Capture);
                                    placing = None;
                                    line_start = None;
                                    patrol_points.clear();
                                } else {
                                    feedback.show_rejected(None, "No builders selected");
                                }
                            }
                            // Ctrl+T arms a teleport, and Ctrl+K starts or stops a self-destruct.
                            PhysicalKey::Code(KeyCode::KeyU) if pressed && !event.repeat && command_held && is_match => {
                                if ui::loaded_transports(&session.current, selection.selected()).is_empty() {
                                    feedback.show_rejected(None, "No transports selected with anything on board");
                                } else {
                                    armed = Some(ArmedOrder::Unload);
                                    placing = None;
                                    line_start = None;
                                    patrol_points.clear();
                                }
                            }
                            // Ctrl+F arms a spread attack, beside attack-move's F.
                            PhysicalKey::Code(KeyCode::KeyF) if pressed && !event.repeat && command_held && is_match => {
                                if ui::has_mobile_units(&session.current, selection.selected()) {
                                    armed = Some(ArmedOrder::Spread);
                                    placing = None;
                                    line_start = None;
                                    patrol_points.clear();
                                } else {
                                    feedback.show_rejected(None, "No units selected that can move");
                                }
                            }
                            PhysicalKey::Code(KeyCode::KeyT) if pressed && !event.repeat && command_held && is_match => {
                                if ui::teleporters(&session.current, selection.selected(), &map.blueprints).is_empty() {
                                    feedback.show_rejected(None, "No units selected that can teleport");
                                } else {
                                    armed = Some(ArmedOrder::Teleport);
                                    placing = None;
                                    line_start = None;
                                    patrol_points.clear();
                                }
                            }
                            PhysicalKey::Code(KeyCode::KeyK) if pressed && !event.repeat && command_held && is_match => {
                                let own: Vec<SimId> = selection
                                    .selected()
                                    .iter()
                                    .copied()
                                    .filter(|id| session.current.units.binary_search_by_key(id, |unit| unit.id).is_ok_and(|index| session.current.units[index].team == player_team()))
                                    .collect();
                                if own.is_empty() {
                                    feedback.show_rejected(None, "No units selected");
                                } else {
                                    let order = SimCommand::SelfDestruct { units: own };
                                    feedback.show_orders(std::slice::from_ref(&order), None, &map.blueprints, "");
                                    session.send(order);
                                }
                            }
                            PhysicalKey::Code(KeyCode::F9) if pressed && !event.repeat => {
                                ally_colors = ally_colors.toggled();
                                feedback.set_label(MarkerKind::Move, ally_colors.name().to_string());
                            }
                            PhysicalKey::Code(KeyCode::F8) if pressed && !event.repeat => {
                                let wanted = !renderer.bloom();
                                let on = renderer.set_bloom(wanted);
                                settings.bloom = on;
                                applied_bloom = Some(on);
                                let text = match (wanted, on) {
                                    (true, true) => "Bloom on",
                                    (true, false) => "Bloom is not available on this graphics card",
                                    _ => "Bloom off",
                                };
                                feedback.set_label(MarkerKind::Move, text.to_string());
                            }
                            // N builds what is in its slot of the build bar shown, and mutes otherwise.
                            PhysicalKey::Code(KeyCode::KeyN) if pressed && !event.repeat && !command_held => {
                                match ui::hotkey_action(&session.current, selection.selected(), &map.blueprints, 'N', ui::build_tiers(&egui_context), placing) {
                                    Some(action) => hotkey_actions.push(ui::with_shift(action, shift_held, &map.blueprints)),
                                    None => settings.toggle_mute(),
                                }
                            }
                            // - and = build what is in their slots of the bar shown, and set the volume otherwise.
                            PhysicalKey::Code(code @ (KeyCode::Minus | KeyCode::Equal)) if pressed && !command_held => {
                                let letter = hotkeys::letter_for(code).expect("both are panel keys");
                                match ui::hotkey_action(&session.current, selection.selected(), &map.blueprints, letter, ui::build_tiers(&egui_context), placing) {
                                    Some(action) => hotkey_actions.push(ui::with_shift(action, shift_held, &map.blueprints)),
                                    None if code == KeyCode::Minus => settings.quieter(),
                                    None => settings.louder(),
                                }
                            }
                            // ` shows the next tech level in the build bars.
                            PhysicalKey::Code(KeyCode::Backquote) if pressed && !event.repeat && !command_held => {
                                ui::cycle_build_tiers(&egui_context, &session.current, selection.selected(), &map.blueprints);
                            }
                            // Command and Control belong to the system: Command-Q must not start a factory.
                            PhysicalKey::Code(code) if pressed && !event.repeat && !command_held => {
                                if let Some(letter) = hotkeys::letter_for(code) {
                                    match ui::hotkey_action(&session.current, selection.selected(), &map.blueprints, letter, ui::build_tiers(&egui_context), placing) {
                                        Some(action) => hotkey_actions.push(ui::with_shift(action, shift_held, &map.blueprints)),
                                        None if selection.selected().is_empty() => feedback.show_rejected(None, "No units selected"),
                                        None => feedback.show_rejected(None, "Not available for this selection"),
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    WindowEvent::RedrawRequested => {
                        let size = window.inner_size();
                        if size.width == 0 || size.height == 0 {
                            return;
                        }
                        if camera.viewport() != [f64::from(size.width), f64::from(size.height)] {
                            renderer.resize(size.width, size.height);
                            camera.set_viewport([f64::from(size.width), f64::from(size.height)]);
                        }

                        let now = Instant::now();
                        let frame_time = now - last_frame;
                        last_frame = now;
                        let dt = frame_time.as_secs_f64().min(0.1);

                        // Settings changed in the menu or by a key: into effect, then kept. Not
                        // while a mouse button is down, so a slider being dragged neither saves
                        // on every step nor resizes the interface under the pointer.
                        if !egui_context.input(|input| input.pointer.any_down()) {
                            if ui_scale != settings.ui_scale {
                                // Panels laid out at the old size would keep its widths, and wrap.
                                egui_context.memory_mut(egui::Memory::reset_areas);
                            }
                            ui_scale = settings.ui_scale;
                            if settings != saved_settings {
                                if keep_settings {
                                    settings::save(&settings);
                                }
                                saved_settings = settings.clone();
                            }
                        }
                        if applied_quality != Some(settings.quality) {
                            renderer.set_quality(settings.quality.quality());
                            applied_quality = Some(settings.quality);
                        }
                        if applied_bloom != Some(settings.bloom) {
                            settings.bloom = renderer.set_bloom(settings.bloom);
                            applied_bloom = Some(settings.bloom);
                        }
                        egui_context.set_zoom_factor(ui_scale);
                        if settings.keys != applied_keys {
                            keymap = settings.keymap();
                            hotkeys::show_keymap(keymap);
                            applied_keys = settings.keys.clone();
                        }

                        // Take the newest snapshots. The frame draws between the last two.
                        if let Some(driver) = session.driver.as_ref() {
                            let mut arrived = false;
                            #[cfg(not(target_arch = "wasm32"))]
                            if let Some(figures) = &replay_figures {
                                for (second, stats) in figures.try_iter() {
                                    observer_history.insert(second, stats);
                                }
                            }
                            while let Some(snapshot) = driver.try_snapshot() {
                                // For the observer's graph, and the summary at the end of a match.
                                observer_history.note(&snapshot);
                                if settings.world_tally {
                                    if let Some(tally) = session.tally.as_mut() {
                                        tally.note(&snapshot);
                                    }
                                }
                                session.previous = std::mem::replace(&mut session.current, snapshot);
                                session.current_arrived = now;
                                arrived = true;
                            }
                            // After a seek, nothing moves between the snapshots either side of it.
                            if arrived && session.current.tick.abs_diff(session.previous.tick) > 1 {
                                session.previous = Arc::clone(&session.current);
                            }
                            if arrived {
                                match (&session.current.fog, map.fog_side) {
                                    (Some(fog), _) => {
                                        renderer.update_fog(fog);
                                        fog_cleared = false;
                                    }
                                    // Seeing everything: no fog anywhere.
                                    (None, Some(side)) if !fog_cleared => {
                                        renderer.update_fog(&vec![u8::MAX; side * side]);
                                        fog_cleared = true;
                                    }
                                    (None, _) => {}
                                }
                                let units = &session.current.units;
                                world_scene.motion.retain(|id| units.binary_search_by_key(id, |unit| unit.id).is_ok());
                            }
                        }
                        selection.retain_alive(&session.current.units);
                        // A watched match sped up has ticks closer together.
                        let speed = session.driver.as_ref().map_or(1, SimDriver::speed);
                        let alpha = ((now - session.current_arrived).as_secs_f64() * f64::from(speed) / TICK_DURATION.as_secs_f64()).clamp(0.0, 1.0);

                        let mut pan_x = f64::from(u8::from(held_keys[3])) - f64::from(u8::from(held_keys[2]));
                        let mut pan_y = f64::from(u8::from(held_keys[0])) - f64::from(u8::from(held_keys[1]));
                        // The window's edges pan too, if the player wants, but not under the menu,
                        // while selecting, orbiting, or dragging an order.
                        if settings.edge_scroll && !game_menu.is_open() && orbit_key.is_none() && order_drag.is_none() && selection.drag_box().is_none() && window.has_focus() {
                            let [edge_x, edge_y] = settings::edge_pan(selection.cursor(), camera.viewport(), window.scale_factor(), cursor_inside);
                            if pan_x == 0.0 && pan_y == 0.0 {
                                (pan_x, pan_y) = (edge_x, edge_y);
                            }
                        }
                        let pan_speed = f64::from(settings.pan_speed);
                        camera.pan(pan_x * pan_speed, pan_y * pan_speed, dt);

                        // Test runs follow a fixed zoom sweep, with the commander selected
                        // so that screenshots show the build menu.
                        let mut progress = None;
                        if let Some(test) = autotest.as_mut() {
                            if testing_scenario && test.started.is_none() {
                                if let Some(driver) = &session.driver {
                                    driver.set_paused(false);
                                }
                            }
                            let started = *test.started.get_or_insert(now);
                            let fraction = ((now - started).as_secs_f64() / test.duration.as_secs_f64()).min(1.0);
                            if test.look_at.is_none() && !entrance_camera {
                                camera.set_altitude(Autotest::altitude_at(fraction, camera.min_altitude(), camera.max_altitude()));
                            }
                            progress = Some(fraction);
                            if is_match && !autotest_selected {
                                if let Some(commander) = commander_of(&session.current, &map.blueprints) {
                                    selection.select(vec![commander]);
                                    autotest_selected = true;
                                }
                            }
                        }
                        // The match's opening, once there is a first snapshot to land the
                        // commanders of: it moves the camera, and lets the match begin when done.
                        if entrance_pending && !session.current.units.is_empty() {
                            entrance_pending = false;
                            let followed = if watching { None } else { commander_of(&session.current, &map.blueprints) };
                            let is_commander = |unit: &sim_engine::sim::world::UnitView| unit.blueprint != u16::MAX && map.blueprints.get(BlueprintId(unit.blueprint)).is_commander();
                            entrance = Planetfall::new(&session.current, is_commander, &map.heights, followed, [map.map_units / 2.0; 2]);
                            entrance_camera = entrance.is_some();
                        }
                        if let Some(opening) = entrance.as_mut() {
                            // Pictures of it are taken a fifteenth of a second apart, however slow the drawing.
                            opening.advance(if options.entrance_capture.is_some() { 1.0 / 15.0 } else { dt });
                            if session.online.is_some() {
                                opening.track(&session.current, &map.heights);
                            }
                            if let Some(shot) = opening.shot(&camera, opening_view).filter(|_| entrance_camera) {
                                camera.look_at(shot.focus[0], shot.focus[1], shot.altitude);
                                camera.set_view(shot.yaw, Some(shot.pitch));
                            }
                        }
                        // Handed back: the usual view where the match always started, and the clock running.
                        if entrance_camera && entrance.as_ref().is_none_or(Planetfall::camera_done) {
                            entrance_camera = false;
                            camera.end_orbit();
                            camera.look_at(opening_view[0], opening_view[1], opening_view[2]);
                        }
                        if entrance_held && !entrance_pending && !entrance_camera {
                            entrance_held = false;
                            if let Some(driver) = &session.driver {
                                driver.set_paused(false);
                            }
                        }
                        if entrance.as_ref().is_some_and(Planetfall::finished) {
                            entrance = None;
                        }
                        // The Heavy Artillery Installation shakes the view as it fires, zoomed in beside it.
                        if jolt_tick != Some(session.current.tick) {
                            jolt_tick = Some(session.current.tick);
                            let jolt = sim_engine::render::shake::artillery_jolt(&session.previous, &session.current, &map.blueprints, camera.focus(), camera.zoom_from_closest());
                            if jolt > 0.0 && settings.screen_shake {
                                camera.jolt(jolt);
                            }
                        }
                        camera.update(dt, &map.heights);
                        feedback.update(dt);

                        // Sound follows what is really happening in view.
                        let commander = commander_of(&session.current, &map.blueprints).and_then(|id| {
                            let index = session.current.units.binary_search_by_key(&id, |unit| unit.id).ok()?;
                            Some((id, session.current.units[index].health_permille))
                        });
                        let attacked = is_match && attack_alarm.update(commander, dt);
                        let cancelled = session.current.orders_cancelled;
                        if cancelled > cancelled_seen {
                            feedback.show_rejected(None, "Can't reach there: order cancelled");
                        }
                        // A new match starts counting again.
                        cancelled_seen = cancelled;
                        let picked = selection.take_picked();
                        if let Some(sound) = &sound {
                            if picked {
                                sound.play_select();
                            }
                            let viewport = camera.viewport();
                            movement.update(&session.current);
                            // Where a unit is across the screen, from -1 at the left to 1 at the right, if on it.
                            let across = |unit: &sim_engine::sim::world::UnitView| {
                                camera
                                    .world_to_screen([raw_to_world(unit.x), raw_to_world(unit.y), raw_to_world(unit.z)])
                                    .filter(|at| (0.0..=viewport[0]).contains(&at[0]) && (0.0..=viewport[1]).contains(&at[1]))
                                    .map(|at| (at[0] / viewport[0] * 2.0 - 1.0) as f32)
                            };
                            // The water in view, from a grid of points over the screen.
                            const WATER_GRID: usize = 7;
                            let mut points = Vec::with_capacity(WATER_GRID * WATER_GRID);
                            for column in 0..WATER_GRID {
                                for row in 0..WATER_GRID {
                                    let screen = [viewport[0] * (column as f64 + 0.5) / WATER_GRID as f64, viewport[1] * (row as f64 + 0.5) / WATER_GRID as f64];
                                    if let Some(ground) = camera.screen_to_ground(screen, &map.heights) {
                                        let wet = map.heights.height_at(ground[0], ground[1]) < f64::from(map.water_level);
                                        points.push(((screen[0] / viewport[0] * 2.0 - 1.0) as f32, wet));
                                    }
                                }
                            }
                            // Where a point is across the screen, held to the edges, and whether it is on it.
                            let point = |x: i32, y: i32, z: Option<i32>| {
                                let (world_x, world_y) = (raw_to_world(x), raw_to_world(y));
                                let height = z.map_or_else(|| map.heights.height_at(world_x, world_y), raw_to_world);
                                camera.world_to_screen([world_x, world_y, height]).map(|at| {
                                    let on_screen = (0.0..=viewport[0]).contains(&at[0]) && (0.0..=viewport[1]).contains(&at[1]);
                                    (((at[0] / viewport[0]) * 2.0 - 1.0).clamp(-1.0, 1.0) as f32, on_screen)
                                })
                            };
                            let listener = audio::Listener { zoom: camera.zoom_from_closest(), across: &across, water: audio::water_view(&points), point: &point, focus: camera.focus() };
                            let mut beds = audio::scene_levels(&session.current, &movement, &map.blueprints, &listener);
                            for bed in &mut beds {
                                bed.level *= settings.ambience_gain();
                            }
                            sound.set_beds(&beds);
                            if heard_tick != Some(session.current.tick) {
                                for mut event in audio::scene_events(&session.previous, &session.current, &map.blueprints, &listener) {
                                    event.gain *= settings.effects_gain();
                                    sound.play(event);
                                }
                                heard_tick = Some(session.current.tick);
                            }
                            sound.set_volume(settings.master_gain());
                            if attacked {
                                sound.play_alarm();
                            }
                        }
                        if selection.selected().is_empty() {
                            armed = None;
                            if !patrol_held {
                                patrol_points.clear();
                            }
                        }

                        // Screenshots show one of each marker and a queue of builds, since test runs have no clicks.
                        let mut demo_snapshot = None;
                        if let (Some(test), Some(fraction)) = (autotest.as_ref(), progress) {
                            if test.capture_dir.is_some() && test.look_at.is_none() && test.capture_points.first().is_some_and(|&point| fraction >= point) {
                                let mut snapshot = (*session.current).clone();
                                let own: Vec<SimId> = snapshot.units.iter().filter(|unit| unit.team == player_team()).map(|unit| unit.id).collect();
                                if let Some(commander) = commander_of(&snapshot, &map.blueprints) {
                                    let index = snapshot.units.binary_search_by_key(&commander, |unit| unit.id).expect("found in this list");
                                    let (x, y, z) = (snapshot.units[index].x, snapshot.units[index].y, snapshot.units[index].z);
                                    let reach = (camera.altitude() * 0.15 * 4096.0) as i32;
                                    let queued = |dx: i32, dy: i32, width: i32| PlanStep {
                                        kind: PlanStepKind::Build,
                                        x: x + dx * reach,
                                        y: y + dy * reach,
                                        z,
                                        pending_width: width << 12,
                                    };
                                    let steps = vec![queued(1, 1, 0), queued(3, 1, 60), queued(3, -1, 20), queued(1, -2, 20)];
                                    snapshot.plans.retain(|plan| plan.id != commander);
                                    let at = snapshot.plans.partition_point(|plan| plan.id < commander);
                                    snapshot.plans.insert(at, UnitPlanView { id: commander, steps });
                                    // And a shield dome over the commander, at two-thirds strength.
                                    let (radius, height) = map.blueprints.get(map.blueprints.id("shield_generator")).shield.map_or((0, 0), |shield| (shield.radius.to_bits(), shield.height.to_bits()));
                                    let ground = z - snapshot.units[index].radius;
                                    snapshot.shields.push(ShieldView { id: commander, team: player_team(), center: [x, y, ground], radius, height, health_permille: 660, up: true, recharging: 0 });
                                    // Two overlapping radars and a deep scan array, for the coverage outline far out, and
                                    // a few blips beyond them.
                                    let unit = |value: i32| value << 12;
                                    snapshot.sensor_ranges = vec![
                                        SensorRangeView { center: [x, y], radar: unit(1_600), deep_scan: unit(400) },
                                        SensorRangeView { center: [x + unit(1_800), y + unit(600)], radar: unit(1_600), deep_scan: 0 },
                                        SensorRangeView { center: [x + unit(900), y - unit(900)], radar: unit(2_400), deep_scan: unit(800) },
                                    ];
                                    snapshot.blips = (0..6).map(|index| [x + unit(2_600 + 120 * index), y + unit(300 * (index % 3)), ground]).collect();
                                }
                                // Early screenshots show true colors, and later ones the selection's trails.
                                if fraction >= 0.2 {
                                    selection.select(own);
                                } else {
                                    selection.clear();
                                }
                                demo_snapshot = Some(Arc::new(snapshot));
                                quick_select.expand("Land Factory");
                                // Place a generator at the middle of the screen, to show the preview and grid.
                                selection.move_cursor([camera.viewport()[0] * 0.55, camera.viewport()[1] * 0.3]);
                                if fraction >= 0.4 {
                                    // Zoomed out, show how extractors find deposits.
                                    placing = Some(map.blueprints.id("mass_extractor"));
                                    line_start = None;
                                } else {
                                    placing = Some(map.blueprints.id("power_generator"));
                                    let anchor = [camera.viewport()[0] * 0.3, camera.viewport()[1] * 0.3];
                                    line_start = camera.screen_to_ground(anchor, &map.heights).map(|ground| placement_cell(ground, 1));
                                }
                                let kinds = [
                                    MarkerKind::Move,
                                    MarkerKind::AttackMove,
                                    MarkerKind::Attack,
                                    MarkerKind::Support,
                                    MarkerKind::Rally,
                                    MarkerKind::Build,
                                    MarkerKind::Rejected,
                                ];
                                let focus = camera.focus();
                                for (index, kind) in kinds.into_iter().enumerate() {
                                    let x = focus[0] + (index as f64 - 3.0) * camera.altitude() * 0.12;
                                    feedback.add_marker(kind, [x, focus[1], map.heights.height_at(x, focus[1])], None);
                                }
                                feedback.set_label(MarkerKind::AttackMove, "Attack-move: 12 units".to_string());
                            }
                        }

                        // The match kept in the replay vault every so often, and once it ends.
                        report_vault(keep_in_vault(&mut session, VaultSave::WhenDue));
                        // The interface.
                        let mut actions = std::mem::take(&mut hotkey_actions);
                        let raw_input = egui_state.take_egui_input(&window);
                        camera.set_pixels_per_point(window.scale_factor());
                        // Points on the interface, which the interface size scales.
                        let pixels_per_point = window.scale_factor() as f32 * ui_scale;
                        let snapshot = demo_snapshot.unwrap_or_else(|| Arc::clone(&session.current));
                        let selected = selection.selected().to_vec();
                        if let Some(tutorial) = tutorial.as_mut() {
                            tutorial.update(&sim_engine::tutorial::Seen { snapshot: &snapshot, selected: &selected, db: &map.blueprints, focus: camera.focus(), altitude: camera.altitude() });
                        }
                        let mut tutorial_actions = Vec::new();
                        let mut campaign_actions = Vec::new();
                        let mut trails = if is_match { ui::build_trails(&session.previous, &snapshot, alpha, &selected) } else { Vec::new() };
                        ui::estimate_arrivals(&mut trails, &snapshot, &map.blueprints);
                        orders_view_strength = if shift_held {
                            1.0
                        } else {
                            (f64::from(orders_view_strength) - dt / ORDERS_FADE_SECONDS).max(0.0) as f32
                        };
                        if is_match && orders_view_strength > 0.0 {
                            trails.extend(ui::other_units_trails(&session.previous, &snapshot, alpha, &selected, orders_view_strength));
                        }
                        let beams = if is_match { links::work_beams(&session.previous, &snapshot, alpha) } else { Vec::new() };
                        let beam_time = clock.elapsed().as_secs_f64();
                        let pending = match &order_drag {
                            Some((handle, _)) => pending_without(pending_builds(&snapshot), handle),
                            None => pending_builds(&snapshot),
                        };
                        // Icons for moving orders, while Shift shows them.
                        let handles = if is_match && orders_view_strength > 0.0 { ui::order_handles(&snapshot) } else { Vec::new() };
                        let can_grab = shift_held && armed.is_none() && placing.is_none() && order_drag.is_none();
                        let hovered_handle = if can_grab { ui::handle_under_cursor(&handles, &camera, selection.cursor(), window.scale_factor()) } else { None };
                        let cursor_ground = camera.screen_to_ground(selection.cursor(), &map.heights);
                        let placement_spot = placing.and_then(|blueprint| {
                            placement_target(&map.placement_map(), blueprint, selection.cursor(), cursor_ground, &camera, &map.heights, &snapshot.units, &pending, window.scale_factor())
                        });
                        let grid_lines = placement_spot
                            .map(|cell| {
                                let height = deposit_position(cell, &map.heights)[2];
                                ui::placement_grid_lines(cell, f64::from(TERRAIN_CELL_UNITS), height, map.cells_per_side)
                            })
                            .unwrap_or_default();
                        // While placing an extractor, mark the deposits it can go on.
                        // A geothermal plant marks the free vents the same way.
                        let extractor = placing.filter(|blueprint| {
                            let unit = map.blueprints.get(*blueprint);
                            unit.requires_deposit || unit.requires_vent
                        });
                        let site_footprint = extractor.map_or(1, |blueprint| map.blueprints.get(blueprint).footprint);
                        let open_sites: Vec<(u32, u32)> =
                            extractor.map_or_else(Vec::new, |blueprint| free_deposits(&map.placement_map(), blueprint, &snapshot.units, &pending));
                        let open_deposits: Vec<[f64; 3]> = open_sites.iter().map(|&cell| site_position(cell, site_footprint, &map.heights)).collect();
                        let snapped_deposit = placement_spot.filter(|cell| open_sites.contains(cell)).map(|cell| site_position(cell, site_footprint, &map.heights));
                        let group_rows = control_groups.in_use(&snapshot.units);
                        let game_paused = session.driver.as_ref().is_some_and(SimDriver::is_paused);
                        if selection.selected() != last_selected.as_slice() {
                            ui::reset_build_tiers(&egui_context);
                            last_selected = selection.selected().to_vec();
                        }
                        let nuclear_missiles = ui::nuclear_missiles(&session.previous.projectiles, &snapshot.projectiles, alpha);
                        let player_palette = session.colors.shown(ally_colors);
                        let opening_time = entrance.as_ref().filter(|_| entrance_camera).map(Planetfall::time);
                        let menu_options = MenuOptions {
                            can_save_replay: is_match && !watching,
                            can_restart: is_match && !watching && tutorial.is_none() && campaign.is_none() && session.online.is_none(),
                            confirm_leave: is_match && !watching && snapshot.match_result.is_none(),
                            bloom_supported: renderer.bloom_supported(),
                            has_sound: sound.is_some(),
                            in_browser: cfg!(target_arch = "wasm32"),
                            has_vault: cfg!(not(target_arch = "wasm32")),
                        };
                        let mut menu_actions = Vec::new();
                        let output = egui_context.run(raw_input, |ctx| {
                            player_palette.clone().store(ctx);
                            ui::release_keyboard_focus(ctx);
                            // While the match opens, only its titles: the interface comes after.
                            if let Some(time) = opening_time {
                                ui::planetfall_overlay(ctx, time, planetfall::CAMERA_SECONDS, &map_name);
                                return;
                            }
                            ui::draw_map_frame(ctx, &camera, &map.heights, pixels_per_point);
                            ui::draw_deposit_markers(ctx, &camera, &map.heights, &map.deposits, &map.vents, pixels_per_point);
                            ui::placement_grid(ctx, &camera, &grid_lines, f64::from(TERRAIN_CELL_UNITS), pixels_per_point);
                            ui::deposit_highlights(ctx, &camera, &open_deposits, snapped_deposit, pixels_per_point);
                            ui::pending_build_outlines(ctx, &camera, &pending, pixels_per_point);
                            ui::distant_selection_markers(ctx, &camera, &snapshot, &selected, pixels_per_point);
                            ui::draw_interceptions(ctx, &camera, &snapshot.interceptions, pixels_per_point);
                            ui::draw_decoys(ctx, &camera, &snapshot.decoys, pixels_per_point);
                            ui::draw_teleports(ctx, &camera, &map.heights, &snapshot.teleports, pixels_per_point);
                            ui::draw_exotic(ctx, &camera, &map.heights, &snapshot, pixels_per_point);
                            // The kinds of range toggled on, for all the viewer's units.
                            let overlay_team = if watching { watch_view } else { viewer };
                            if overlay_cache.0 != (snapshot.tick, range_toggles, overlay_team) {
                                overlay_cache = ((snapshot.tick, range_toggles, overlay_team), ui::overlay_ranges(&snapshot, overlay_team, &range_toggles, &map.blueprints));
                            }
                            ui::draw_range_outlines(ctx, &camera, &map.heights, &overlay_cache.1, ui::RingStyle::Faint, pixels_per_point);
                            // What the structure being placed will reach, around where it would go.
                            if let (Some(blueprint), Some(cell)) = (placing, placement_spot) {
                                let unit = map.blueprints.get(blueprint);
                                let ranges = ui::placement_ranges(unit);
                                if !ranges.is_empty() {
                                    let center = site_position(cell, unit.footprint, &map.heights);
                                    ui::draw_placement_ranges(ctx, &camera, &map.heights, [center[0], center[1]], &ranges, pixels_per_point);
                                }
                            }
                            // What the selection reaches, while nothing is being placed.
                            if placing.is_none() {
                                let ranges = ui::selection_ranges(&snapshot, &selected, &map.blueprints);
                                ui::draw_range_outlines(ctx, &camera, &map.heights, &ranges, ui::RingStyle::Labelled, pixels_per_point);
                            }
                            ui::draw_blips(ctx, &camera, &snapshot.blips, pixels_per_point);
                            ui::draw_nuclear_missiles(ctx, &camera, &nuclear_missiles, pixels_per_point);
                            ui::order_trails(ctx, &camera, &trails, pixels_per_point);
                            match &order_drag {
                                Some((handle, _)) => {
                                    ui::draw_dragged_order(ctx, &camera, handle, selection.cursor(), pixels_per_point);
                                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                                }
                                None => ui::draw_order_handles(ctx, &camera, &handles, hovered_handle, orders_view_strength, pixels_per_point),
                            }
                            if hovered_handle.is_some() {
                                ctx.set_cursor_icon(egui::CursorIcon::Grab);
                            }
                            ui::order_feedback(ctx, &camera, &snapshot, &feedback, pixels_per_point);
                            if let Some(held) = held_move.as_ref().filter(|held| held.previewing(&camera, &map, selection.cursor(), clock.elapsed().as_secs_f64())) {
                                let facing = held.facing(&camera, &map, selection.cursor());
                                let spots = sim_engine::input::orders::move_preview(&held.orders, facing, &snapshot.units, &map.blueprints, map.has_water);
                                ui::draw_move_preview(ctx, &camera, &map.heights, held.ground, facing, &spots, pixels_per_point);
                            }
                            if let Some(order) = armed {
                                ui::armed_order_hint(ctx, order);
                            }
                            if (armed.is_some() || placing.is_some()) && order_drag.is_none() {
                                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                            }
                            if armed == Some(ArmedOrder::Repair) && order_drag.is_none() && !ctx.is_pointer_over_area() {
                                ui::draw_armed_pointer(ctx, ArmedOrder::Repair);
                            }
                            // A red target for the pointer, wherever a click fires: armed to launch or
                            // attack the ground, or a right-click that attacks or launches, below.
                            let mut target_pointer = matches!(armed, Some(ArmedOrder::Launch | ArmedOrder::AttackGround)) && order_drag.is_none() && !ctx.is_pointer_over_area();
                            // Over an enemy, in sight or on radar, the pointer says what a right-click
                            // does: an attack or a launch, if it gives one, or not allowed, if nothing
                            // selected can reach it or hit it.
                            if armed.is_none() && placing.is_none() && order_drag.is_none() && hovered_handle.is_none() && !selected.is_empty() && !watching && !ctx.is_pointer_over_area() {
                                let click = RightClick {
                                    selected: &selected,
                                    units: &snapshot.units,
                                    wrecks: &snapshot.wrecks,
                                    blueprints: &map.blueprints,
                                    team: player_team(),
                                    camera: &camera,
                                    cursor: selection.cursor(),
                                    ground: None,
                                    attack_move: false,
                                    contacts: &snapshot.contacts,
                                    surfaced: &snapshot.surfaced,
                                    water: map.water(),
                                    reach: Some(&map.reach),
                                };
                                match sim_engine::input::orders::right_click_target(&click) {
                                    Some(sim_engine::input::orders::PointerTarget::Attack | sim_engine::input::orders::PointerTarget::Launch) => target_pointer = true,
                                    Some(sim_engine::input::orders::PointerTarget::OutOfReach) => ctx.set_cursor_icon(egui::CursorIcon::NotAllowed),
                                    None => {}
                                }
                            }
                            if target_pointer {
                                ctx.set_cursor_icon(egui::CursorIcon::None);
                                ui::draw_target_pointer(ctx);
                            }
                            if watching {
                                ui::world_overlay(ctx, &camera, &snapshot, &selected, &map.blueprints, pixels_per_point);
                                let speed = session.driver.as_ref().map_or(1, SimDriver::speed);
                                let state = ui::WatchState { map: &map_name, seed, view: watch_view, speed, paused: game_paused, replay: replay.is_some(), focus: watch_focus.and_then(|index| Some((index, player_names.get(index)?.as_str()))) };
                                ui::watch_bar(ctx, &snapshot, &map.blueprints, &state, &mut range_toggles, &mut actions);
                                let observer_state = sim_engine::observer::ObserverState { names: &player_names, focus: watch_focus, measure: observer_measure };
                                sim_engine::observer::panel(ctx, &snapshot, &observer_history, &observer_state, &mut observer_measure, &mut actions);
                                if let Some(replay) = replay {
                                    let seeking = session.driver.as_ref().is_some_and(SimDriver::seeking);
                                    let timeline = ui::TimelineState { tick: snapshot.tick, end: replay.end.tick, seeking };
                                    ui::replay_timeline(ctx, &timeline, &mut scrub, &mut actions);
                                }
                                minimap.show(ctx, &camera, &map.heights, f64::from(map.water_level), &climate, &snapshot, map.fog_side, &mut actions);
                                let stopped = snapshot.tick >= replay.map_or_else(|| sim_engine::soak::match_tick_limit(map_source.per_team(), map_source.map_units()), |replay| replay.end.tick);
                                ui::watch_end_window(ctx, snapshot.match_result, stopped, snapshot.tick, seed, replay.is_some(), &mut actions);
                            } else if is_match {
                                ui::world_overlay(ctx, &camera, &snapshot, &selected, &map.blueprints, pixels_per_point);
                                let sound_label = sound.as_ref().map(|_| settings.sound_label());
                                ui::resource_bar(ctx, &snapshot, &map.blueprints, &map_name, sound_label.as_deref(), game_paused, player_team(), if session.online.is_some() { "opponent" } else { "AI" }, &mut range_toggles, &mut actions);
                                minimap.show(ctx, &camera, &map.heights, f64::from(map.water_level), &climate, &snapshot, map.fog_side, &mut actions);
                                ui::commander_alert(ctx, attack_alarm.alert_strength());
                                if let Some((blue, red, tier)) = scenario_start {
                                    ui::scenario_score(ctx, &snapshot, &map.blueprints, [blue, red], tier, fog);
                                }
                                if let Some(tutorial) = tutorial.as_mut() {
                                    tutorial.show(ctx, &camera, &map.heights, &map.blueprints, pixels_per_point, &mut tutorial_actions);
                                }
                                if let Some(campaign) = campaign.as_mut() {
                                    // Without the briefing, as when a test runs the level.
                                    // A test run from the start shows the briefing, for a picture of it.
                                    if autotest_seconds.is_some() && fast_forward > 0 && campaign.briefing() {
                                        campaign_actions.push(sim_engine::campaign_panel::CampaignAction::Begin);
                                        campaign.skip_briefing();
                                    }
                                    campaign.show(ctx, &camera, &map.heights, snapshot.campaign.as_deref(), snapshot.tick, pixels_per_point, cfg!(target_arch = "wasm32"), &mut campaign_actions);
                                }
                                ui::control_group_bar(ctx, &group_rows, &snapshot, player_team(), &map.blueprints, &selected, &mut actions);
                                ui::quick_select_bar(ctx, &snapshot, player_team(), &map.blueprints, &selected, camera.focus(), &mut quick_select, &mut actions);
                                ui::command_panel(ctx, &snapshot, &selected, &map.blueprints, armed, &mut actions);
                                if let Some(blueprint) = placing.filter(|_| order_drag.is_none()) {
                                    ui::placement_hint(ctx, &map.blueprints, blueprint);
                                }
                                // The tutorial's panel offers its own retry.
                                if let Some(result) = snapshot.match_result.filter(|_| tutorial.is_none() && campaign.is_none()) {
                                    let online_status = session.online.as_ref().and_then(|status| status.lock().ok().map(|status| status.clone()));
                                    match (online_status, &session.online_end) {
                                        (Some(status), Some(end)) => online_match_end_window(ctx, result, player_team(), &status, end, &mut actions),
                                        _ => {
                                            let summary = sim_engine::match_summary::Summary {
                                                result,
                                                player: player_team(),
                                                snapshot: &snapshot,
                                                history: &observer_history,
                                                names: &player_names,
                                                map: &map_name,
                                                can_restart: session.online.is_none(),
                                                world: session.tally.as_ref().filter(|_| settings.world_tally).and_then(|tally| tally.line.lock().ok().map(|line| line.clone())),
                                            };
                                            sim_engine::match_summary::window(ctx, &summary, &mut summary_state, &mut actions);
                                        }
                                    }
                                }
                                if let Some(status) = session.online.as_ref().and_then(|status| status.lock().ok().map(|status| status.clone())) {
                                    online_banner(ctx, &status);
                                }
                            }
                            menu_actions = game_menu.show(ctx, &mut settings, &menu_options);
                        });
                        egui_state.handle_platform_output(&window, output.platform_output);
                        for action in menu_actions {
                            match action {
                                MenuAction::Resume => close_menu(&mut game_menu, &session),
                                MenuAction::SaveReplay => actions.push(UiAction::SaveReplay),
                                MenuAction::Restart => {
                                    close_menu(&mut game_menu, &session);
                                    actions.push(UiAction::Restart);
                                }
                                MenuAction::Leave => {
                                    report_vault(keep_in_vault(&mut session, VaultSave::Now));
                                    leave_game(target);
                                }
                                MenuAction::OpenReplays => {
                                    #[cfg(not(target_arch = "wasm32"))]
                                    game_menu.set_vault(sim_engine::replay_vault::disk::open(&sim_engine::replay_vault::disk::folder()));
                                }
                                MenuAction::Vault(action) => vault_action(&mut session, &mut game_menu, action),
                            }
                        }
                        let ui_frame = UiFrame {
                            primitives: egui_context.tessellate(output.shapes, output.pixels_per_point),
                            textures: output.textures_delta,
                            screen: egui_wgpu::ScreenDescriptor {
                                size_in_pixels: [camera.viewport()[0] as u32, camera.viewport()[1] as u32],
                                pixels_per_point: output.pixels_per_point,
                            },
                        };
                        // A lesson to start: a match of its own, on the same ground as every lesson.
                        for sim_engine::tutorial::TutorialAction::Start(index) in tutorial_actions {
                            if let Some(tutorial) = tutorial.as_mut() {
                                tutorial.start(index);
                                map_source = MapSource::Lesson(tutorial.lesson());
                                actions.push(UiAction::Restart);
                                let lesson = tutorial.lesson();
                                let start = lesson.commander.or_else(|| lesson.blue.first().and_then(|group| group.at)).unwrap_or_default();
                                let [x, y, altitude] = lesson.camera.unwrap_or([start[0], start[1], STARTING_ALTITUDE as i32]);
                                camera.look_at(f64::from(x), f64::from(y), f64::from(altitude));
                            }
                        }
                        for action in campaign_actions {
                            match action {
                                // The level opens with planetfall, which starts the clock when done.
                                sim_engine::campaign_panel::CampaignAction::Begin if entrance_wanted => entrance_pending = true,
                                sim_engine::campaign_panel::CampaignAction::Begin => {
                                    if let Some(driver) = &session.driver {
                                        driver.set_paused(false);
                                    }
                                }
                                sim_engine::campaign_panel::CampaignAction::Restart => {
                                    if let Some(campaign) = campaign.as_mut() {
                                        campaign.reset();
                                        let [x, y, altitude] = campaign.level().camera;
                                        camera.look_at(f64::from(x), f64::from(y), f64::from(altitude));
                                    }
                                    actions.push(UiAction::Restart);
                                }
                                sim_engine::campaign_panel::CampaignAction::LookAt(at) => actions.push(UiAction::CenterCamera(at)),
                            }
                        }
                        for action in actions.into_iter().flat_map(UiAction::flatten) {
                            match action {
                                UiAction::BeginPlacement(blueprint) => {
                                    placing = Some(blueprint);
                                    // A row being dragged out was for the previous structure.
                                    line_start = None;
                                    armed = None;
                                    patrol_points.clear();
                                }
                                UiAction::Queue { factories, blueprint, selected_count, count } => {
                                    let unit = &map.blueprints.get(blueprint).name;
                                    let name = if count > 1 { format!("{unit} x{count}") } else { unit.clone() };
                                    feedback.set_label(MarkerKind::Build, ui::queue_label(&name, factories.len(), selected_count));
                                    for factory in factories {
                                        session.send(SimCommand::QueueUnit { factory, blueprint, count });
                                    }
                                }
                                UiAction::SetRepeat { factories, repeat } => {
                                    let state = if repeat { "on" } else { "off" };
                                    feedback.set_label(MarkerKind::Build, format!("Repeat {state}: {}", ui::factory_count(factories.len())));
                                    for factory in factories {
                                        session.send(SimCommand::SetRepeat { factory, repeat });
                                    }
                                }
                                UiAction::BuildMissiles { silos, count } => {
                                    let word = if count == 1 { "missile".to_string() } else { format!("{count} missiles") };
                                    feedback.set_label(MarkerKind::Build, format!("Build {word}: {}", ui::silo_count(silos.len())));
                                    session.send(SimCommand::BuildMissiles { silos, count });
                                }
                                UiAction::RemoveMissiles { silos, count } => {
                                    let word = if count == u32::MAX { "Missiles cancelled".to_string() } else { "One missile fewer".to_string() };
                                    feedback.set_label(MarkerKind::Build, format!("{word}: {}", ui::silo_count(silos.len())));
                                    session.send(SimCommand::RemoveMissiles { silos, count });
                                }
                                UiAction::SetMissileRepeat { silos, repeat } => {
                                    let state = if repeat { "on" } else { "off" };
                                    feedback.set_label(MarkerKind::Build, format!("Keep stocked {state}: {}", ui::silo_count(silos.len())));
                                    session.send(SimCommand::SetMissileRepeat { silos, repeat });
                                }
                                UiAction::ClearQueue { factories } => {
                                    feedback.set_label(MarkerKind::Build, format!("Queue cleared: {}", ui::factory_count(factories.len())));
                                    for factory in factories {
                                        session.send(SimCommand::ClearQueue { factory });
                                    }
                                }
                                UiAction::Arm(order) => {
                                    armed = Some(order);
                                    placing = None;
                                    line_start = None;
                                    patrol_points.clear();
                                }
                                UiAction::Stop => stop_selection(&session, &selection, &mut feedback),
                                UiAction::Refuel { units } => {
                                    if ui::has_airfield(&session.current, player_team(), &map.blueprints) {
                                        let order = SimCommand::Dock { units, staging: None, queued: shift_held };
                                        feedback.show_orders(std::slice::from_ref(&order), None, &map.blueprints, "");
                                        session.send(order);
                                    } else {
                                        feedback.show_rejected(None, "Build a finished airfield first: aircraft refuel and are repaired on its pads");
                                    }
                                }
                                UiAction::SetSurfaced { units, surfaced } => {
                                    let order = SimCommand::SetSurfaced { units, surfaced };
                                    feedback.show_orders(std::slice::from_ref(&order), None, &map.blueprints, "");
                                    session.send(order);
                                }
                                UiAction::SetCloak { units, on } => {
                                    let word = if on { "Cloaked" } else { "Uncloaked" };
                                    feedback.set_label(MarkerKind::Support, format!("{word}: {}", units.len()));
                                    session.send(SimCommand::SetCloak { units, on });
                                }
                                UiAction::Enhance { units, enhancement } => {
                                    let order = SimCommand::Enhance { units, enhancement };
                                    feedback.show_orders(std::slice::from_ref(&order), None, &map.blueprints, "");
                                    session.send(order);
                                }
                                UiAction::Upgrade { units } => {
                                    feedback.set_label(MarkerKind::Build, format!("Upgrading: {}", units.len()));
                                    session.send(SimCommand::Upgrade { units });
                                }
                                UiAction::CancelUpgrade { units } => {
                                    feedback.set_label(MarkerKind::Build, format!("Upgrade cancelled: {}", units.len()));
                                    session.send(SimCommand::CancelUpgrade { units });
                                }
                                UiAction::TogglePause => toggle_pause(&session),
                                UiAction::OpenMenu => {
                                    // Keys held when it opens would stay held: the menu takes the keys.
                                    held_keys = [false; 4];
                                    patrol_held = false;
                                    open_menu(&mut game_menu, &session);
                                }
                                UiAction::CenterCamera([x, y]) => camera.look_at(f64::from(x), f64::from(y), 0.0),
                                UiAction::MinimapOrder([x, y]) if is_match && !selection.selected().is_empty() => {
                                    issue_minimap_order(&session, &selection, &camera, &map, &mut feedback, [f64::from(x), f64::from(y)], alt_held, shift_held, command_held);
                                }
                                // With nothing selected, or only watching, a right-click on the
                                // minimap moves the view there, as a left-click does.
                                UiAction::MinimapOrder([x, y]) => camera.look_at(f64::from(x), f64::from(y), 0.0),
                                UiAction::SetPaused { units, paused } => {
                                    let word = if paused { "Paused" } else { "Resumed" };
                                    feedback.set_label(MarkerKind::Build, format!("{word}: {}", units.len()));
                                    session.send(SimCommand::SetPaused { units, paused });
                                }
                                UiAction::QuickSelect { units, add } => {
                                    if add {
                                        selection.add(&units);
                                    } else {
                                        selection.select(units);
                                    }
                                    armed = None;
                                    placing = None;
                                    line_start = None;
                                    patrol_points.clear();
                                }
                                UiAction::CancelTask { units, task } => {
                                    feedback.set_label(MarkerKind::Build, format!("{} removed", ui::task_name(&task, &map.blueprints)));
                                    session.send(SimCommand::CancelTask { units, task });
                                }
                                UiAction::RemoveQueued { factories, blueprint } => {
                                    feedback.set_label(MarkerKind::Build, format!("{} removed", map.blueprints.get(blueprint).name));
                                    for factory in factories {
                                        session.send(SimCommand::RemoveQueued { factory, blueprint });
                                    }
                                }
                                UiAction::Batch(_) => unreachable!("batches were flattened above"),
                                UiAction::WatchPlayer(player) => {
                                    watch_focus = player;
                                    let view = player.and_then(|player| players_of_match.get(player).copied());
                                    watch_view = view;
                                    driver_options.viewer = view;
                                    if let Some(driver) = &session.driver {
                                        driver.set_viewer(view);
                                    }
                                }
                                UiAction::SetView(view) => {
                                    watch_focus = None;
                                    watch_view = view;
                                    driver_options.viewer = view;
                                    if let Some(driver) = &session.driver {
                                        driver.set_viewer(view);
                                    }
                                }
                                UiAction::SaveReplay => match keep_in_vault(&mut session, VaultSave::Star) {
                                    Some(Ok(saved)) => {
                                        println!("replay saved: {saved}");
                                        let place = if cfg!(target_arch = "wasm32") { "on the front page".to_string() } else { saved };
                                        feedback.set_label(MarkerKind::Move, format!("Replay starred in your replays: {place}"));
                                    }
                                    Some(Err(why)) => feedback.set_label(MarkerKind::Move, format!("No replay saved: {why}")),
                                    None => feedback.set_label(MarkerKind::Move, "No replay saved: this match is not being recorded".to_string()),
                                },
                                UiAction::Seek(tick) => {
                                    if let Some(driver) = &session.driver {
                                        driver.seek(tick);
                                    }
                                }
                                UiAction::ToggleAllyColors => {
                                    ally_colors = ally_colors.toggled();
                                    feedback.set_label(MarkerKind::Move, ally_colors.name().to_string());
                                }
                                UiAction::SetSpeed(speed) => {
                                    if let Some(driver) = &session.driver {
                                        driver.set_speed(speed);
                                    }
                                }
                                UiAction::WatchSeed(next) => {
                                    report_vault(keep_in_vault(&mut session, VaultSave::Now));
                                    seed = next;
                                    observer_history.clear();
                                    let speed = session.driver.as_ref().map_or(1, SimDriver::speed);
                                    let record = record.clone().map(|record| RecordAs { seed, ..record });
                                    session = Session::start(map_source.scenario(seed).with_fog_of_war(fog), watch_source(seed, map_source.per_team(), map_source.map_units()), driver_options, record, recipe_for(seed, false));
                                    (entrance, entrance_pending, entrance_held) = (None, entrance_wanted, entrance_holds);
                                    if let Some(driver) = &session.driver {
                                        driver.set_speed(speed);
                                    }
                                }
                                UiAction::Restart => {
                                    report_vault(keep_in_vault(&mut session, VaultSave::Now));
                                    // A replay's figures stay: it is the same match again.
                                    if replay.is_none() {
                                        observer_history.clear();
                                    }
                                    attack_alarm = AttackAlarm::default();
                                    summary_state.hidden = false;
                                    control_groups = ControlGroups::default();
                                    order_drag = None;
                                    let (scenario, source) = match replay {
                                        Some(replay) => (replay.scenario().expect("checked when opened"), CommandSource::Replay(replay)),
                                        None if watching => (map_source.scenario(seed).with_fog_of_war(fog), watch_source(seed, map_source.per_team(), map_source.map_units())),
                                        None if tutorial.is_some() => (map_source.scenario(seed).with_fog_of_war(fog), CommandSource::Player),
                                        None => match &map_source {
                                            MapSource::Campaign(level, _) => (map_source.scenario(seed).with_fog_of_war(fog), CommandSource::Campaign(*level)),
                                            _ => (map_source.scenario(seed).with_fog_of_war(fog), CommandSource::PlayerVsAi { seed, difficulty, strategy }),
                                        },
                                    };
                                    let record = record.clone().map(|record| RecordAs { seed, ..record });
                                    session = Session::start(scenario, source, driver_options, record, recipe_for(seed, false));
                                    session.tally = new_tally();
                                    // The match opens again, a campaign level's after its briefing.
                                    (entrance, entrance_pending, entrance_held) = (None, entrance_wanted && campaign.is_none(), entrance_holds);
                                    // A campaign level starts again behind its briefing.
                                    if let Some(campaign) = campaign.as_mut() {
                                        campaign.reset();
                                    }
                                    selection.clear();
                                    placing = None;
                                    line_start = None;
                                    armed = None;
                                    patrol_points.clear();
                                }
                            }
                        }

                        // The scene.
                        let eye = camera.eye();
                        // Commanders still up in their pods are not drawn.
                        let shown_previous = entrance.as_ref().and_then(|opening| opening.without_hidden(&session.previous));
                        let shown_current = entrance.as_ref().and_then(|opening| opening.without_hidden(&session.current));
                        let previous: &SimSnapshot = shown_previous.as_ref().unwrap_or(&session.previous);
                        let current: &SimSnapshot = shown_current.as_ref().unwrap_or(&session.current);
                        scene_instances.clear();
                        let frame = FrameInputs {
                            previous,
                            current,
                            alpha,
                            eye,
                            selected: selection.selected(),
                            palette: &player_palette,
                            shown: &snapshot,
                            // Builders' beams and adjacency wiring are in the world, and only up
                            // close: zoomed out to icons, they would be clutter.
                            beams: (camera.altitude() < ICON_ALTITUDE).then(|| beams.clone()),
                            beam_time,
                            wave_time: wave_clock.elapsed().as_secs_f64(),
                            ground_cover: renderer.quality() == sim_engine::render::pipeline::Quality::High,
                        };
                        let drawn_units_and_shells = world_scene.build(&frame, &map_features, &mut scene_instances).units_and_shells;
                        if let Some(opening) = entrance.as_mut() {
                            opening.build(eye, &player_palette, &mut scene_instances);
                            for cue in opening.take_cues() {
                                if let Some(sound) = &sound {
                                    sound.play(entrance_sound(cue));
                                }
                            }
                        }
                        if let Some(blueprint) = placing {
                            let cell = f64::from(TERRAIN_CELL_UNITS);
                            if let Some(spot) = placement_spot {
                                let unit = map.blueprints.get(blueprint);
                                // While Shift-dragging, preview the whole row. Extractors stay where they snapped.
                                let spots = match line_start {
                                    Some(start) if unit.requires_deposit || unit.requires_vent => vec![start],
                                    Some(start) => line_cells(start, spot, unit.footprint),
                                    None => vec![spot],
                                };
                                let queued = pending_builds(current);
                                let width = f64::from(unit.footprint) * cell;
                                for spot in spots {
                                    let valid = placement_is_valid(&map.placement_map(), blueprint, spot, &current.units, &queued);
                                    let (center_x, center_y) = (f64::from(spot.0) * cell + width * 0.5, f64::from(spot.1) * cell + width * 0.5);
                                    let ground = [center_x, center_y, map.heights.height_at(center_x, center_y)];
                                    let look = instances::unit_look(&unit.key);
                                    scene_instances.push(look.shape, instances::ghost_instance(ground, width, look.height_share, valid, eye));
                                }
                            }
                        }
                        let scene = FrameScene {
                            camera: &camera,
                            instances: &scene_instances,
                            selection_box: selection.drag_box(),
                            time: wave_clock.elapsed().as_secs_f32(),
                        };

                        renderer.begin_ui(&ui_frame);
                        // Every frame of the opening, for pictures of it, and then a second of the match.
                        #[cfg(not(target_arch = "wasm32"))]
                        if let Some(directory) = &options.entrance_capture {
                            let path = directory.join(format!("entrance_{entrance_frames:04}.bmp"));
                            if let Err(error) = capture(&mut renderer, &scene, Some(&ui_frame), &path, false) {
                                println!("capture failed: {error}");
                            }
                            entrance_frames += 1;
                            let last = if entrance_wanted { ((planetfall::CAMERA_SECONDS + 1.0) * 15.0) as u32 } else { 15 };
                            if entrance_frames >= last && !entrance_pending {
                                println!("captured {entrance_frames} frames of the opening in {}", directory.display());
                                target.exit();
                            }
                        }
                        if let (Some(test), Some(fraction)) = (autotest.as_mut(), progress) {
                            if test.capture_points.first().is_some_and(|&point| fraction >= point) {
                                let point = test.capture_points.remove(0);
                                if let Some(directory) = &test.capture_dir {
                                    let name = if test.look_at.is_some() { format!("tick_{:05}.bmp", session.current.tick) } else { format!("zoom_{:03}.bmp", (point * 100.0) as u32) };
                                    let path = directory.join(name);
                                    // A fixed view is of the world alone, without the interface.
                                    let ui = if test.look_at.is_some() && !options.capture_ui { None } else { Some(&ui_frame) };
                                    match capture(&mut renderer, &scene, ui, &path, options.bloom_both) {
                                        Ok(()) => println!(
                                            "captured {} at altitude {:.0}, {} units, {} projectiles",
                                            path.display(), camera.altitude(), session.current.units.len(), session.current.projectiles.len()
                                        ),
                                        Err(error) => println!("capture failed: {error}"),
                                    }
                                    // A capture is not part of the frame being measured.
                                    last_frame = Instant::now();
                                }
                            }
                        }
                        // Measured frame times span from the last frame's end to this one's,
                        // so they include the drawable wait from the frame before.
                        let previous_acquire = renderer.last_acquire();
                        renderer.render(&scene, Some(&ui_frame));
                        renderer.end_ui(&ui_frame);

                        frames_seen += 1;
                        if let Some(test) = autotest.as_mut() {
                            if frames_seen > WARMUP_FRAMES {
                                test.frame_times.push(frame_time);
                                test.work_times.push(frame_time.saturating_sub(previous_acquire));
                                test.frames_by_altitude.push((camera.altitude(), frame_time));
                            }
                            test.peak_projectiles = test.peak_projectiles.max(session.current.projectiles.len());
                            test.peak_instances = test.peak_instances.max(drawn_units_and_shells);
                            let scenario_test_done = testing_scenario && progress.is_some_and(|fraction| fraction >= 1.0);
                            if scenario_test_done || session.driver.as_ref().is_some_and(SimDriver::is_finished) {
                                let result = session.driver.take().expect("driver is present").finish();
                                test.report(result);
                                match renderer.gpu_timing() {
                                    Some(([terrain, units, water], frames)) => println!("autotest: gpu ms per frame over {frames} frames: terrain {terrain:.2}, units {units:.2}, water {water:.2}"),
                                    None => println!("autotest: gpu timing not available on this adapter"),
                                }
                                target.exit();
                            }
                        }

                        // The FPS counter.
                        title_frames += 1;
                        let elapsed = title_timer.elapsed();
                        if elapsed >= Duration::from_millis(500) {
                            let fps = f64::from(title_frames) / elapsed.as_secs_f64();
                            let tick_ms = session.driver.as_ref().map_or(0.0, |driver| f64::from(driver.last_tick_micros()) / 1000.0);
                            let blue = session.current.units.iter().filter(|unit| unit.team == Team::Blue).count();
                            let red = session.current.units.len() - blue;
                            window.set_title(&format!(
                                "{} | {fps:.0} FPS | tick {tick_ms:.1} ms | Blue {blue} vs Red {red} visible | {} shells | {} selected | {:?}",
                                sim_engine::site::site().name,
                                session.current.projectiles.len(),
                                selection.selected().len(),
                                renderer.backend(),
                            ));
                            #[cfg(target_arch = "wasm32")]
                            publish_frame_stats(fps, tick_ms, session.current.tick, renderer.backend());
                            title_timer = Instant::now();
                            title_frames = 0;
                        }
                        #[cfg(target_arch = "wasm32")]
                        window.request_redraw();
                    }
                    _ => {}
                }
            }
            _ => {}
    };
    #[cfg(not(target_arch = "wasm32"))]
    event_loop.run(handle_event).expect("event loop runs");
    // The browser's event loop runs on after this returns, driven by the page.
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn(handle_event);
    }
}

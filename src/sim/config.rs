//! World-scale constants (SPECIFICATION.md §1.4) and per-world settings.

/// Terrain and cost grid resolution. Maps must be a multiple of `SECTOR_UNITS`.
pub const TERRAIN_CELL_UNITS: i32 = 20;
/// Units wider than this path with a clearance round them (`flowfield::clearance_for_radius`),
/// on cost grids with every cell too near a wall for them closed. It is the battleship's and
/// battlecruiser's 46, the widest units before the experimentals, so every unit up to them paths
/// by its center alone as it always has (Large Footprints, GAME_SPECIFICATION.md).
pub const WIDE_UNIT_RADIUS: i32 = 46;
/// Flow field sector width in terrain cells.
pub const SECTOR_CELLS: usize = 64;
pub const SECTOR_UNITS: i32 = SECTOR_CELLS as i32 * TERRAIN_CELL_UNITS;
pub const MAX_MAP_UNITS: i32 = 81_920;

/// Spatial grid resolution. Tuned from the Phase 3 benchmark.
pub const SPATIAL_CELL_UNITS: i32 = 8;
/// Queries above this radius scan all entries instead of covering many rows.
pub const SPATIAL_SCAN_RADIUS_UNITS: i32 = 512;

/// About 9.8 m/s² expressed per tick², as raw `Fp` bits.
pub const GRAVITY_RAW: i32 = 401;

/// Constant work budget. Never derived from elapsed time.
pub const MAX_FIELD_BUILDS_PER_TICK: usize = 8;
pub const MAX_CACHED_FIELDS: usize = 4_096;
/// A moving goal re-routes at most this often, per group.
pub const REROUTE_INTERVAL_TICKS: u32 = 10;
/// Units without a target search when `(SimId + tick) % TARGET_SEARCH_INTERVAL == 0`.
pub const TARGET_SEARCH_INTERVAL: u32 = 5;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TerrainStyle {
    Flat,
    Hills,
    /// Hills with 180° rotational symmetry, so that opposing starts are equal.
    MirroredHills,
}

#[derive(Copy, Clone, Debug)]
pub struct SimConfig {
    /// Map width and height in units.
    pub map_units: i32,
    pub terrain: TerrainStyle,
    /// Whether projectiles can hit units on the firing team.
    pub friendly_fire: bool,
    /// Benchmark setting: keeps unit counts constant so the workload does not get easier.
    pub invulnerable_units: bool,
    /// Units only see and target what their team can see.
    pub fog_of_war: bool,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            map_units: MAX_MAP_UNITS,
            terrain: TerrainStyle::Hills,
            friendly_fire: false,
            invulnerable_units: false,
            fog_of_war: false,
        }
    }
}

/// Fog of war resolution.
pub const VISIBILITY_CELL_UNITS: i32 = 80;
/// One unit of build power reclaims this much mass, and this much energy, per second. Both go
/// at once, so a tree's energy comes in quickly.
pub const RECLAIM_MASS_PER_POWER: i64 = 2;
pub const RECLAIM_ENERGY_PER_POWER: i64 = 10;
/// What a tree holds, and its size, in units.
pub const TREE_MASS: i64 = 1;
pub const TREE_ENERGY: i64 = 20;
pub const TREE_RADIUS_UNITS: i32 = 4;
/// A rock holds this much mass for each unit of its radius.
pub const ROCK_MASS_PER_RADIUS: i64 = 5;
/// Wrecks keep this share of a unit's mass cost, in thousandths, before the share for its tech
/// level and for sinking (GAME_SPECIFICATION.md §6.1): the inspiration's Wreckage.MassMult. These
/// wreck rules are the design owner's, written down in `[constants.wreckage]` (2026-11-27).
pub const WRECK_MASS_PERMILLE: i64 = 900;
/// The further share of a wreck's mass by tech level, in thousandths: T1, T2, T3, and experimental.
/// A rule (2026-11-29, Pass 9): T1's 90%, less 10 points each tier up (`[constants.wreckage]`).
/// Commanders and field rigs keep T1's.
pub const WRECK_TECH_PERMILLE: [i64; 4] = [900, 800, 700, 600];
/// A wreck that sinks, from a unit that died over water, keeps this share again, in thousandths.
pub const WRECK_SUNK_PERMILLE: i64 = 600;
/// Debris falling through the air keeps this much of the way it was going each tick, in
/// sixteenths, and in the water this much: a downed interceptor comes down some 350 units ahead
/// of where it was hit, and a sinking ship drifts on three ticks' worth of its speed.
pub const WRECK_AIR_KEEP_SIXTEENTHS: i32 = 15;
pub const WRECK_WATER_KEEP_SIXTEENTHS: i32 = 12;
/// How fast debris sinks through the water, in raw `Fp` bits a tick (6 units a second), and how
/// much faster it goes each tick from still, so that a ship slips under in a few seconds and
/// comes to rest on a floor 50 units down some nine seconds after it was lost.
pub const WRECK_SINK_SPEED_RAW: i32 = 2_458;
pub const WRECK_SINK_PULL_RAW: i32 = 205;
/// Debris has this share of the destroyed unit's health, in thousandths (GAME_SPECIFICATION.md
/// §6.2): the inspiration's Wreckage.HealthMult.
pub const WRECK_HEALTH_PERMILLE: i64 = 900;
/// How often idle patrolling engineers look for work, in ticks.
pub const PATROL_SEARCH_INTERVAL: u32 = 10;
/// How far patrolling engineers look for work.
pub const PATROL_SEARCH_RADIUS_UNITS: i32 = 300;

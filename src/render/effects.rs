//! Explosions, missile trails, and ships' wakes: short-lived effects the renderer makes from the
//! snapshots alone. The simulation never sees them.
//!
//! Each is a puff that grows, changes color, and shrinks away over its life, drawn as an opaque
//! low-poly shape with the units. They follow the simulation's clock, so they stop while paused.

use std::collections::{BTreeMap, VecDeque};

use super::instances::{
    merge_by_id, painted, InstanceBatches, Launch, Moves, ShotLook, ShotStyle, UnitLook, RAW_TO_WORLD, STRUCTURE_SHARE,
};
use super::meshes::Shape;
use crate::sim::components::{SimId, WreckKind};
use crate::sim::world::{ProjectileKind, ProjectileView, SimSnapshot, UnitView, WreckMotion, WreckView};

/// The most puffs kept at once. The oldest go first, so that a huge battle cannot slow the frame.
const MAX_PUFFS: usize = 6_000;
/// How far apart a missile's trail puffs are, as a share of the puff's size.
const TRAIL_SPACING: f64 = 0.6;
/// How opaque smoke is when fresh. It thins away as it ages.
const SMOKE_OPACITY: f32 = 0.55;
/// How opaque dense smoke is, a nuclear cloud's: nearly solid, until near the end of its life.
const DENSE_SMOKE_OPACITY: f32 = 0.92;
/// How far apart a ship's wake puffs are, as a share of the ship's size.
const WAKE_SPACING: f64 = 0.35;
/// How far apart a ship's bow spray is thrown, as a share of its radius, and the bit that
/// keeps where the spray last went apart from where the wake did, which share the ship's id.
const BOW_SPRAY_SPACING: f64 = 0.5;
const BOW_SPRAY_ID: u32 = 1 << 31;
/// The bit that keeps a falling wreck's smoke apart from its fire, which share its id.
const WRECK_SMOKE_ID: u32 = 1 << 29;
/// How often debris sinking in the water sends up foam and smoke while it is still going under,
/// and bubbles once it is under, in seconds.
const GOING_UNDER_EVERY: f64 = 0.1;
const BUBBLES_EVERY: f64 = 0.16;

const FIRE_HOT: [f32; 3] = [1.0, 0.92, 0.55];
const FIRE_COOL: [f32; 3] = [0.85, 0.28, 0.05];
/// A fire that goes on burning, as on a falling wreck: redder than a blast's first flash.
const FIRE_BURNING: [f32; 3] = [1.0, 0.55, 0.16];
const SMOKE_DARK: [f32; 3] = [0.24, 0.23, 0.22];
const SMOKE_PALE: [f32; 3] = [0.45, 0.44, 0.42];
/// The thick black smoke of something burning.
const SMOKE_BLACK: [f32; 3] = [0.1, 0.095, 0.09];
/// Explosions (`Effects::fireball`): the flash of light as one goes off, as wide as this many
/// times its fireball and lasting this long; the glow about its fire, this many times as wide;
/// and the embers it throws, how many for each unit of its size and at most, how fast, how fast
/// they fall, and the most kept at once.
const BLAST_FLASH: f32 = 1.6;
const BLAST_FLASH_LIFE: f64 = 0.14;
const FIRE_GLOW: f32 = 1.5;
const EMBERS_PER_SIZE: f32 = 0.9;
const EMBERS_MOST: u64 = 28;
const EMBER_SPEED: f64 = 3.2;
const EMBER_FALL: f64 = 30.0;
const MAX_EMBERS: usize = 1_500;
/// A blast's light on the ground under it: as wide as this many times the blast, for this long.
const GROUND_FLASH: f32 = 2.0;
const GROUND_FLASH_LIFE: f64 = 0.35;
/// How bright, as light added over the scene, a blast's flash, the glow about its fire, and
/// its light on the ground are: not so bright that they wash out the fire itself.
const FLASH_LIGHT: [f32; 3] = [0.75, 0.68, 0.5];
const FIRE_LIGHT: [f32; 3] = [0.6, 0.38, 0.12];
const FIRE_LIGHT_COOL: [f32; 3] = [0.3, 0.08, 0.01];
const GROUND_LIGHT: [f32; 3] = [0.5, 0.32, 0.12];
/// Ember colors, white-hot as thrown and dull red as they die.
const EMBER_HOT: [f32; 3] = [1.0, 0.85, 0.5];
const EMBER_COOL: [f32; 3] = [0.9, 0.25, 0.05];
/// Sparks off armor where a gun's shell strikes a unit (`Effects::sparks`): how many, their
/// color, and how near a unit's middle, as a share of its radius, a shell must strike.
const SPARKS: u64 = 6;
const SPARK: [f32; 3] = [1.0, 0.9, 0.6];
const SPARK_REACH: f64 = 1.4;
/// Steam from cooling towers: white as it leaves, greying as it thins.
const STEAM: [f32; 3] = [0.92, 0.93, 0.95];
const STEAM_OLD: [f32; 3] = [0.7, 0.72, 0.75];
/// How often, in seconds, a cooling tower sends up a puff of steam, and a factory's stack
/// one of smoke while it builds (`Effects::vent_smoke`).
const STEAM_EVERY: f64 = 0.6;
const STACK_SMOKE_EVERY: f64 = 0.45;
/// Units smoke below this share of their health and burn below this one.
const SMOKES_BELOW: f64 = 0.6;
const BURNS_BELOW: f64 = 0.3;
/// How often a damaged unit sends up a puff, in seconds: just hurt, and near death.
const DAMAGE_SMOKE_EVERY: [f64; 2] = [0.9, 0.16];
const TRAIL_FRESH: [f32; 3] = [0.92, 0.90, 0.86];
const TRAIL_OLD: [f32; 3] = [0.62, 0.62, 0.60];
/// Wingtip vapour and contrails: condensed water, whiter than smoke.
const VAPOUR: [f32; 3] = [0.97, 0.98, 1.0];
const FOAM: [f32; 3] = [0.92, 0.96, 1.0];
const FOAM_OLD: [f32; 3] = [0.55, 0.68, 0.78];
/// The white of a blast's first instant, before it cools to fire.
const FLASH_WHITE: [f32; 3] = [1.0, 0.98, 0.9];
/// A blast's lobes of fire: orange, cooling to a dull red.
const LOBE_HOT: [f32; 3] = [1.0, 0.66, 0.22];
const LOBE_COOL: [f32; 3] = [0.62, 0.14, 0.04];
/// How wide a torpedo's column of water is thrown, in units.
const TORPEDO_SPOUT: f32 = 16.0;
/// Fireballs this wide or wider billow in lobes about a white-hot core; smaller ones are one ball.
const LOBED_FIREBALL: f32 = 4.0;
/// Earth thrown up by a shell, and the dust it settles into.
const DIRT: [f32; 3] = [0.36, 0.28, 0.19];
const DUST: [f32; 3] = [0.58, 0.50, 0.38];
/// A flak burst's smoke.
const FLAK_BLACK: [f32; 3] = [0.10, 0.10, 0.11];
/// A nuclear blast's stem, dust carried up from the ground.
const STEM: [f32; 3] = [0.55, 0.46, 0.38];
/// Bits that keep a missile's exhaust, and a shell's smoke, apart from other trails by id.
const EXHAUST_ID: u32 = 1 << 30;
/// Kept apart from a unit's own trail by id: each wingtip's vapour, and each engine's contrail.
const WINGTIP_IDS: [u32; 2] = [1 << 28, 1 << 27];
const CONTRAIL_IDS: [u32; 2] = [1 << 26, 1 << 25];
const HOVER_IDS: [u32; 2] = [1 << 24, 1 << 23];
/// How hard an aircraft must turn to draw vapour off its wingtips: its speed times its turning,
/// in world units a second per second.
const VAPOUR_PULL: f64 = 220.0;
/// How fast a heavy bomber must fly, in world units a second, to leave contrails: cruising, not
/// taking off or landing.
const CONTRAIL_SPEED: f64 = 60.0;
/// The most craters and scorch marks kept at once, the oldest going first.
const MAX_SCARS: usize = 1_200;
/// How many of the newest scars a new one is checked against, to fold it into one it lands on.
const SCAR_NEIGHBOURS: usize = 200;
/// How long a scar lasts, in seconds, the last part of it fading away.
const SCAR_LIFE: f64 = 240.0;
const SCAR_FADE: f64 = 90.0;
/// How quickly a scar appears, under the fireball that makes it.
const SCAR_APPEAR: f64 = 0.3;
/// How high over the ground a blast can be and still mark it.
const SCAR_REACH: f64 = 4.0;
/// How far above the ground or water a missile must end, in world units, to burst in the air:
/// one shot down, or an interceptor meeting its missile.
const AIRBURST_HEIGHT: f64 = 40.0;
/// How wide a nuclear missile shot down bursts: its fuel and casing, not its warhead.
const NUCLEAR_AIRBURST_SIZE: f32 = 70.0;
/// The most track marks kept at once, apart from the scars, so that driving never wipes out
/// the marks of a battle.
const MAX_TRACKS: usize = 2_000;
/// How long track marks last, in seconds, the last part of it fading away.
const TRACK_LIFE: f64 = 8.0;
const TRACK_FADE: f64 = 5.0;
/// How far apart a vehicle's track marks are laid, as a share of its width.
const TRACK_SPACING: f64 = 0.8;
/// The side of the squares of ground in which only one fresh track mark is laid at a time, in
/// world units: a column of vehicles driving one way churns it no darker than one does, until
/// the first marks begin to fade.
const TRACK_CELL: f64 = 10.0;

#[derive(Copy, Clone, Debug, PartialEq)]
struct Puff {
    shape: Shape,
    at: [f64; 3],
    /// How fast it rises, in units a second.
    rise: f64,
    born: f64,
    life: f64,
    size: f32,
    /// How much bigger it grows over its life, as a share of its size.
    growth: f32,
    /// How flat it is, as a share of its size, for foam on the water.
    height_share: f32,
    color: [f32; 3],
    fade_to: [f32; 3],
    /// Smoke that stays thick most of its life and thins only at the end, as a nuclear cloud
    /// does, rather than thinning all the way, as a shell's smoke does.
    dense: bool,
}

impl Puff {
    /// Where it is, how big, and what color, at `time`, or `None` once it has gone.
    fn at_time(&self, time: f64) -> Option<([f64; 3], f32, [f32; 3])> {
        let age = time - self.born;
        if !(0.0..self.life).contains(&age) {
            return None;
        }
        let t = (age / self.life) as f32;
        let size = self.size * (1.0 + self.growth * t) * (1.0 - t * t * t);
        let color = std::array::from_fn(|channel| self.color[channel] + (self.fade_to[channel] - self.color[channel]) * t);
        Some(([self.at[0], self.at[1], self.at[2] + self.rise * age], size, color))
    }
}

/// How fast a fireball swells, and how wide it then gets at its widest, as a share of its size
/// at the start: (1 + 0.8 t)(1 - t³) is largest, 1.237, at t = 0.428.
const FIREBALL_GROWTH: f32 = 0.8;
const FIREBALL_PEAK: f32 = 1.237;

/// A number from 0 to 1 that depends only on `seed`, so that effects vary without randomness.
fn noise(seed: u64) -> f64 {
    let mut value = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    (value >> 11) as f64 / (1u64 << 53) as f64
}

/// How long after the tick it struck in a shell's burst is drawn, in seconds: a share of one
/// tick, from its id. The simulation only says a shell struck at some moment since the tick
/// before, and every shell that struck in the same tick would otherwise burst at the same
/// instant, so that several guns firing together at one target went off as one stacked
/// explosion. Each is drawn at its own moment within the tick instead. Drawing only: the
/// damage, and so the balance, is the simulation's, as it was.
fn strike_offset(id: SimId) -> f64 {
    noise(u64::from(id.0) ^ 0x5717_ce0f) / crate::sim::blueprints::TICKS_PER_SECOND as f64
}

fn raw_point(x: i32, y: i32, z: i32) -> [f64; 3] {
    [f64::from(x) * RAW_TO_WORLD, f64::from(y) * RAW_TO_WORLD, f64::from(z) * RAW_TO_WORLD]
}

/// A mark a battle leaves on the ground: a crater where something landed, or a scorch mark
/// where a unit died. Drawn only: the ground itself never changes.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Scar {
    at: [f64; 3],
    radius: f32,
    crater: bool,
    born: f64,
    /// From 0 to 1, varying its shape and which way it lies.
    seed: f32,
}

impl Scar {
    /// How strongly it shows at `time`, from 0 to 1.
    fn strength(&self, time: f64) -> f32 {
        let age = time - self.born;
        let appear = (age / SCAR_APPEAR).clamp(0.0, 1.0);
        let fade = ((SCAR_LIFE - age) / SCAR_FADE).clamp(0.0, 1.0);
        (appear * fade) as f32
    }
}

/// The most stretches of wake kept at once, how long each lasts, in seconds, the last part
/// fading, and how far apart they are laid, as a share of the ship's width.
const MAX_WAKES: usize = 1_500;
const WAKE_LIFE: f64 = 10.0;
const WAKE_FADE: f64 = 7.0;
const WAKE_STRETCH_SPACING: f64 = 0.45;
/// How fast a wake widens, for each unit a second the ship makes, which is also how much wider it
/// is for each unit behind the ship; the shaders' `WAKE_SPREAD` is the same: a ship's wake opens out at
/// about 14 degrees either side of its course, whatever its speed (2 tan 14°).
const WAKE_SPREAD: f64 = 0.5;

/// A stretch of the foam a ship leaves behind it on the water, flat on the surface, spreading
/// as it ages so that together they open out into a V.
#[derive(Copy, Clone, Debug, PartialEq)]
struct WakeStretch {
    at: [f64; 3],
    width: f32,
    length: f32,
    heading: [f32; 2],
    born: f64,
    /// How fast the ship was going, in units a second, which sets how fast it widens.
    speed: f32,
}

impl WakeStretch {
    /// How strongly it shows at `time`, from 0 to 1.
    fn strength(&self, time: f64) -> f32 {
        (((WAKE_LIFE - (time - self.born)) / WAKE_FADE).clamp(0.0, 1.0)) as f32
    }
}

/// A stretch of the marks a tracked vehicle leaves behind it on the ground.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Track {
    at: [f64; 3],
    width: f32,
    length: f32,
    /// Which way the vehicle was heading, as a unit vector.
    heading: [f32; 2],
    born: f64,
}

impl Track {
    /// How strongly it shows at `time`, from 0 to 1.
    fn strength(&self, time: f64) -> f32 {
        (((TRACK_LIFE - (time - self.born)) / TRACK_FADE).clamp(0.0, 1.0)) as f32
    }
}

/// What is going on, kept between frames.
#[derive(Default)]
pub struct Effects {
    // Queues, so that dropping the oldest when full costs nothing however many there are.
    puffs: VecDeque<Puff>,
    scars: VecDeque<Scar>,
    tracks: VecDeque<Track>,
    wake_stretches: VecDeque<WakeStretch>,
    /// Where each ship last left a stretch of wake, and when it was last seen.
    wake_ends: Vec<(SimId, [f64; 3], f64, [f64; 2])>,
    /// Which unit each wreck seen made was, and which way it faced, by wreck, sorted by wreck:
    /// wrecks are drawn as the burnt-out shell of what they were.
    wreck_origins: Vec<(SimId, u16, [f32; 2])>,
    /// Where each tracked vehicle last left a mark.
    track_ends: Vec<(SimId, [f64; 3])>,
    /// When a track mark was last laid in each square of ground (`TRACK_CELL`).
    track_cells: BTreeMap<(i64, i64), f64>,
    /// Whether each submarine was under the water at the last frame, for spray as it breaks
    /// the surface or dives.
    submerged: BTreeMap<SimId, bool>,
    /// The latest snapshot already looked at for explosions, by its tick.
    seen_tick: Option<u32>,
    /// Where each missile and ship last left a puff.
    trail_ends: Vec<(SimId, [f64; 3])>,
    /// Laser beams lately fired, each from its muzzle to where it struck.
    beams: VecDeque<LaserBeam>,
    /// What each shell in flight, or just landed, looks like, by projectile, sorted: worked out
    /// once, when it is first seen, from the weapon that fired it (`ShotStyle::resolve`).
    shots: Vec<(SimId, ShotStyle)>,
    /// When each wreck sinking in the water last sent up foam, smoke, or bubbles, by wreck.
    sinking_puffs: Vec<(SimId, f64)>,
    /// When each badly damaged unit last sent up smoke, or flames, by unit.
    damage_puffs: Vec<(SimId, f64)>,
    /// Muzzle flashes, each for a moment as a gun fires.
    flashes: VecDeque<Flash>,
    /// Gunsmoke, and the smoke a missile throws out as it leaves its launcher, blown out the way
    /// the shot went and slowing as it spreads.
    drifts: VecDeque<Drift>,
    /// Pieces thrown out of units as they blow up, tumbling, bouncing and coming to rest.
    debris: VecDeque<Debris>,
    /// When stacks and cooling towers last sent up smoke or steam (`vent_smoke`).
    vents_at: Option<f64>,
    /// Glowing bits of burning stuff thrown out of explosions, arcing down as they cool.
    embers: VecDeque<Ember>,
}

/// A glowing bit thrown out of an explosion: flung from `at` at `velocity`, falling, and
/// cooling from white-hot to dull red over its life, drawn as a streak along its flight.
#[derive(Clone, Copy, Debug)]
struct Ember {
    at: [f64; 3],
    velocity: [f64; 3],
    born: f64,
    life: f64,
    size: f32,
}

impl Ember {
    /// Where it is and which way it is flying, at `age` seconds.
    fn at_age(&self, age: f64) -> ([f64; 3], [f64; 3]) {
        let at = [self.at[0] + self.velocity[0] * age, self.at[1] + self.velocity[1] * age, self.at[2] + self.velocity[2] * age - 0.5 * EMBER_FALL * age * age];
        (at, [self.velocity[0], self.velocity[1], self.velocity[2] - EMBER_FALL * age])
    }
}

/// A piece thrown out of a unit as it blows up: flung from `at` at `velocity`, tumbling about
/// `axis`, bouncing on the ground at `floor` and then lying there until it fades.
#[derive(Clone, Copy, Debug)]
struct Debris {
    at: [f64; 3],
    velocity: [f64; 3],
    floor: f64,
    axis: [f32; 3],
    spin: f32,
    size: [f32; 3],
    color: [f32; 3],
    born: f64,
    life: f64,
}

/// How fast debris falls, in world units a second each second, how much of its speed it keeps
/// as it bounces, and how long before the end it shrinks away.
const DEBRIS_FALL: f64 = 14.0;
const DEBRIS_BOUNCE: f64 = 0.35;
const DEBRIS_FADE: f64 = 0.5;
const MAX_DEBRIS: usize = 800;
/// A burnt piece's color.
const CHARRED_PIECE: [f32; 3] = [0.09, 0.085, 0.08];

impl Debris {
    /// Where it is `age` seconds after it was thrown, and how far it has turned, in radians:
    /// in flight, then a bounce a third as high, then lying still.
    fn at_age(&self, age: f64) -> ([f64; 3], f32) {
        let mut at = self.at;
        let mut velocity = self.velocity;
        let mut left = age;
        let mut turned = 0.0;
        for bounce in 0..2 {
            // When it next comes down to the floor, from the quadratic of its height.
            let height = at[2] - self.floor;
            let landing = (velocity[2] + (velocity[2] * velocity[2] + 2.0 * DEBRIS_FALL * height.max(0.0)).sqrt()) / DEBRIS_FALL;
            let flight = left.min(landing);
            for axis in 0..2 {
                at[axis] += velocity[axis] * flight;
            }
            at[2] += velocity[2] * flight - 0.5 * DEBRIS_FALL * flight * flight;
            turned += f64::from(self.spin) * flight * if bounce == 0 { 1.0 } else { 0.5 };
            if left <= landing {
                return (at, turned as f32);
            }
            left -= landing;
            at[2] = self.floor;
            let impact = velocity[2] - DEBRIS_FALL * landing;
            velocity = [velocity[0] * 0.5, velocity[1] * 0.5, -impact * DEBRIS_BOUNCE];
        }
        at[2] = self.floor;
        (at, turned as f32)
    }
}

/// A gun's muzzle flash: a star of flame out from its muzzle the way the shot left.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Flash {
    at: [f64; 3],
    direction: [f32; 3],
    length: f32,
    width: f32,
    born: f64,
    life: f64,
    color: [f32; 3],
}

/// A puff of smoke blown out of a muzzle or a launcher at `velocity`, which slows as the puff
/// spreads and rises.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Drift {
    at: [f64; 3],
    velocity: [f64; 3],
    rise: f64,
    born: f64,
    life: f64,
    size: f32,
    growth: f32,
    color: [f32; 3],
    fade_to: [f32; 3],
    opacity: f32,
}

impl Drift {
    /// Where it is, how big, what color, and how opaque, at `time`, or `None` once it has gone
    /// or before it is due.
    fn at_time(&self, time: f64) -> Option<([f64; 3], f32, [f32; 3], f32)> {
        let age = time - self.born;
        if !(0.0..self.life).contains(&age) {
            return None;
        }
        let t = (age / self.life) as f32;
        let carried = DRIFT_SLOWING * (1.0 - (-age / DRIFT_SLOWING).exp());
        let at = [
            self.at[0] + self.velocity[0] * carried,
            self.at[1] + self.velocity[1] * carried,
            self.at[2] + self.velocity[2] * carried + self.rise * age,
        ];
        let size = self.size * (1.0 + self.growth * t);
        let color = std::array::from_fn(|channel| {
            self.color[channel] + (self.fade_to[channel] - self.color[channel]) * t
        });
        Some((at, size, color, self.opacity * (1.0 - t.powf(1.5))))
    }
}

/// How long smoke blown out of a muzzle takes to slow down, in seconds: it carries this long
/// times its first speed in all.
const DRIFT_SLOWING: f64 = 0.35;
/// The most muzzle flashes, and puffs of gunsmoke, kept at once, the oldest going first.
const MAX_FLASHES: usize = 1_000;
const MAX_DRIFTS: usize = 3_000;
/// A muzzle flash's colors: white-hot from a gun, orange from a launcher's rocket motor, and
/// blue-white from a discharge.
const MUZZLE_HOT: [f32; 3] = [1.0, 0.86, 0.52];
const ROCKET_FIRE: [f32; 3] = [1.0, 0.62, 0.22];
const DISCHARGE_FLASH: [f32; 3] = [0.7, 0.9, 1.0];
/// A Survey Directorate gun's flash: blue-white, a lance this many times as long as a
/// Garrison gun's flash is for its width, cooling to a cold blue; the thin haze it leaves; its
/// rounds' sparks; and the blue-white pop where its rounds strike, as wide as this share of
/// the blast.
const SURVEY_FLASH: [f32; 3] = [0.80, 0.92, 1.0];
const SURVEY_GLOW: [f32; 3] = [0.35, 0.60, 1.0];
const SURVEY_LANCE: f32 = 1.3;
const SURVEY_HAZE: [f32; 3] = [0.84, 0.88, 0.93];
const SURVEY_SPARK: [f32; 3] = [0.72, 0.88, 1.0];
const SURVEY_POP: f32 = 1.4;
/// Gunsmoke: pale grey from a gun, near white from a rocket, dark from flak.
const GUNSMOKE: [f32; 3] = [0.62, 0.61, 0.58];
const GUNSMOKE_OLD: [f32; 3] = [0.70, 0.70, 0.68];
const ROCKET_SMOKE: [f32; 3] = [0.88, 0.87, 0.84];
/// How wide a gun's bore is taken to be, in units, when its barrel is not drawn: out of sight,
/// or as far off as a dot.
const UNSEEN_BORE: f32 = 0.6;

/// A laser's beam, which the simulation fires and lands within one tick: drawn for a moment
/// after, thinning out, so that it is seen.
#[derive(Copy, Clone, Debug)]
struct LaserBeam {
    from: [f64; 3],
    to: [f64; 3],
    born: f64,
    color: [f32; 3],
}

/// How long a laser's beam shows, in seconds, how wide it starts, in units, and how far its
/// team's color is lifted towards white.
const LASER_LIFE: f64 = 0.28;
const LASER_WIDTH: f32 = 1.6;
const LASER_WHITEN: f32 = 0.55;
const MAX_BEAMS: usize = 512;

impl Effects {
    pub fn new() -> Self {
        Self::default()
    }

    fn add_flash(&mut self, flash: Flash) {
        if self.flashes.len() >= MAX_FLASHES {
            self.flashes.pop_front();
        }
        self.flashes.push_back(flash);
    }

    fn add_drift(&mut self, drift: Drift) {
        if self.drifts.len() >= MAX_DRIFTS {
            self.drifts.pop_front();
        }
        self.drifts.push_back(drift);
    }

    /// The flash and smoke of each shot leaving its gun, by what it is: a gun flashes at its
    /// muzzle and puffs smoke out after the shell, more the heavier the gun, a long gun's in a
    /// great blast; flak's smoke is dark; a missile leaves its launcher in a burst of rocket fire
    /// and a cloud of white smoke blown back out of the tube, a nuclear missile's in a great
    /// billow round its silo; a torpedo goes in with a ring of foam; a bomb falls quietly. Sized
    /// by the gun's bore as it is drawn (`Launch::bore`). Call after `note_events`, which works
    /// out what each new shell looks like.
    pub fn muzzle(&mut self, launches: &[Launch], time: f64, water: Option<f64>) {
        for launch in launches {
            let seed = u64::from(launch.projectile.id.0).wrapping_mul(0x2545_f491_4f6c_dd1d);
            let direction = launch.direction;
            let along = direction.map(f64::from);
            let at = launch.at;
            let bore = if launch.bore > 0.0 {
                launch.bore * 2.0
            } else {
                UNSEEN_BORE * 2.0
            };
            match launch.projectile.kind {
                ProjectileKind::Shell => {
                    let style = self.shot(&launch.projectile);
                    let (flash, smoke, puffs, life, dark, blast) = match style.look {
                        ShotLook::Bomb => continue,
                        ShotLook::Torpedo => {
                            // Under the water, a ring of foam where it goes in.
                            if let Some(water) = water.filter(|water| at[2] <= *water + 1.0) {
                                self.ring(
                                    [at[0], at[1], water],
                                    bore.max(2.0) * 3.0,
                                    1.2,
                                    true,
                                    time,
                                );
                            }
                            continue;
                        }
                        ShotLook::Tracer => (3.5, 1.4, 1, 0.5, false, false),
                        ShotLook::Cannon => (4.5, 2.0, 2, 1.1, false, false),
                        ShotLook::Flak => (4.5, 2.2, 2, 1.3, true, false),
                        ShotLook::Artillery | ShotLook::HeavyGun => (5.5, 2.8, 4, 2.4, false, true),
                    };
                    let flash_life = 0.05 + 0.02 * f64::from(flash);
                    // An artillery installation's long gun goes off far bigger than its bore.
                    let installation = launch.blast.map_or(0.0, |(strength, _)| strength);
                    let flash = flash * (1.0 + 0.35 * installation);
                    if style.survey {
                        // A Directorate gun fires clean: a long, thin lance of blue-white light,
                        // a bright point at the muzzle, and only a breath of haze after.
                        self.add_flash(Flash { at, direction, length: bore * flash * SURVEY_LANCE, width: bore * flash * 0.3, born: time, life: flash_life * 0.8, color: SURVEY_FLASH });
                        self.add(Puff { shape: Shape::Flare, at, rise: 0.0, born: time, life: flash_life * 1.5, size: bore * flash * 0.7, growth: 0.6, height_share: 1.0, color: SURVEY_FLASH, fade_to: SURVEY_GLOW, dense: false });
                        if let Some((strength, foot)) = launch.blast {
                            self.muzzle_blast(at, along, bore, strength * 0.6, foot, time, seed);
                        }
                        self.add_drift(Drift { at, velocity: along.map(|axis| axis * f64::from(bore) * 4.0), rise: f64::from(bore) * 0.8, born: time, life: life * 0.6, size: bore * smoke * 0.7, growth: 1.8, color: SURVEY_HAZE, fade_to: SURVEY_HAZE, opacity: 0.2 });
                        continue;
                    }
                    self.add_flash(Flash {
                        at,
                        direction,
                        length: bore * flash,
                        width: bore * flash * 0.55,
                        born: time,
                        life: flash_life,
                        color: MUZZLE_HOT,
                    });
                    if blast {
                        // A long gun's blast: a ball of fire at the muzzle, and smoke blown far out.
                        let ball = [
                            at[0] + along[0] * f64::from(bore) * 1.5,
                            at[1] + along[1] * f64::from(bore) * 1.5,
                            at[2] + along[2] * f64::from(bore) * 1.5,
                        ];
                        self.add(Puff {
                            shape: Shape::Fireball,
                            at: ball,
                            rise: 0.0,
                            born: time,
                            life: 0.18,
                            size: bore * 2.2,
                            growth: 0.6,
                            height_share: 1.0,
                            color: FLASH_WHITE,
                            fade_to: FIRE_HOT,
                            dense: false,
                        });
                    }
                    if let Some((strength, foot)) = launch.blast {
                        self.muzzle_blast(at, along, bore, strength, foot, time, seed);
                    }
                    let (color, fade_to) = if dark {
                        (FLAK_BLACK.map(|channel| channel * 2.5), SMOKE_DARK)
                    } else {
                        (GUNSMOKE, GUNSMOKE_OLD)
                    };
                    for index in 0..puffs {
                        let vary = |salt: u64| noise(seed ^ (index * 31 + salt)) - 0.5;
                        // Out after the shell, and a little to either side, the first fastest.
                        let speed =
                            f64::from(bore) * (7.0 - 1.2 * index as f64) * (1.0 + vary(1) * 0.4);
                        let side = [vary(2) * 0.6, vary(3) * 0.6, vary(4) * 0.3];
                        let velocity =
                            std::array::from_fn(|axis| (along[axis] + side[axis]) * speed);
                        self.add_drift(Drift {
                            at,
                            velocity,
                            rise: f64::from(bore) * 0.6,
                            born: time,
                            life: life * (0.8 + 0.4 * (vary(5) + 0.5)),
                            size: bore * smoke * (0.8 + 0.4 * (vary(6) + 0.5)) as f32,
                            growth: 1.6,
                            color,
                            fade_to,
                            opacity: 0.45,
                        });
                    }
                }
                ProjectileKind::Discharge => {
                    self.add_flash(Flash {
                        at,
                        direction,
                        length: bore * 5.0,
                        width: bore * 3.5,
                        born: time,
                        life: 0.1,
                        color: DISCHARGE_FLASH,
                    });
                }
                ProjectileKind::TacticalMissile | ProjectileKind::Interceptor => {
                    let bore = bore.max(1.5);
                    self.add_flash(Flash {
                        at,
                        direction,
                        length: bore * 3.5,
                        width: bore * 2.0,
                        born: time,
                        life: 0.15,
                        color: ROCKET_FIRE,
                    });
                    // Smoke blown back out of the tube, and round its mouth.
                    for index in 0..5 {
                        let vary = |salt: u64| noise(seed ^ (index * 37 + salt)) - 0.5;
                        let back = if index == 0 { 0.0 } else { -2.5 };
                        let velocity = [
                            (along[0] * back + vary(1) * 2.5) * f64::from(bore),
                            (along[1] * back + vary(2) * 2.5) * f64::from(bore),
                            (along[2] * back + vary(3)) * f64::from(bore),
                        ];
                        self.add_drift(Drift {
                            at,
                            velocity,
                            rise: f64::from(bore) * 0.8,
                            born: time + 0.02 * index as f64,
                            life: 1.6 + 0.6 * (vary(4) + 0.5),
                            size: bore * 2.4,
                            growth: 1.8,
                            color: ROCKET_SMOKE,
                            fade_to: GUNSMOKE_OLD,
                            opacity: 0.5,
                        });
                    }
                }
                ProjectileKind::StrategicMissile => {
                    // A great billow round the silo, rolling out over the ground.
                    let size = 14.0_f32;
                    self.add(Puff {
                        shape: Shape::Fireball,
                        at,
                        rise: 0.0,
                        born: time,
                        life: 0.6,
                        size: size * 0.8,
                        growth: 0.5,
                        height_share: 1.0,
                        color: FLASH_WHITE,
                        fade_to: FIRE_HOT,
                        dense: false,
                    });
                    for index in 0..10 {
                        let vary = |salt: u64| noise(seed ^ (index * 41 + salt));
                        let angle = (index as f64 + vary(1) * 0.7) / 10.0 * std::f64::consts::TAU;
                        let speed = f64::from(size) * (2.0 + 1.5 * vary(2));
                        self.add_drift(Drift {
                            at,
                            velocity: [
                                angle.cos() * speed,
                                angle.sin() * speed,
                                f64::from(size) * 0.3,
                            ],
                            rise: f64::from(size) * 0.15,
                            born: time + 0.05 * vary(3),
                            life: 4.0 + 2.0 * vary(4),
                            size: size * (0.8 + 0.5 * vary(5) as f32),
                            growth: 1.5,
                            color: ROCKET_SMOKE,
                            fade_to: GUNSMOKE_OLD,
                            opacity: 0.6,
                        });
                    }
                }
                ProjectileKind::Beam => {}
            }
        }
    }

    pub fn len(&self) -> usize {
        self.puffs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.puffs.is_empty()
    }

    /// Leaves a mark on the ground at `at`. One that lands mostly on a recent mark of the same
    /// kind, at least as big, only freshens it: where shells keep landing, the ground is already
    /// scarred, and stacking marks there only costs drawing time.
    pub(super) fn scar(&mut self, at: [f64; 3], radius: f32, crater: bool, time: f64, seed: u64) {
        let covered = self.scars.iter_mut().rev().take(SCAR_NEIGHBOURS).find(|scar| {
            scar.crater == crater && scar.radius >= radius * 0.8 && (scar.at[0] - at[0]).hypot(scar.at[1] - at[1]) < f64::from(scar.radius) * 0.6
        });
        if let Some(scar) = covered {
            scar.born = scar.born.max(time - SCAR_APPEAR);
            return;
        }
        if self.scars.len() >= MAX_SCARS {
            self.scars.pop_front();
        }
        self.scars.push_back(Scar { at, radius, crater, born: time, seed: noise(seed ^ 0x5ca7) as f32 });
    }

    /// A puff of `shape` (smoke, fire, a glow or a flat ring): for effects made outside the
    /// snapshots, such as a commander's landing (`render::planetfall`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn cloud(&mut self, shape: Shape, at: [f64; 3], rise: f64, born: f64, life: f64, size: f32, growth: f32, height_share: f32, color: [f32; 3], fade_to: [f32; 3]) {
        self.add(Puff { shape, at, rise, born, life, size, growth, height_share, color, fade_to, dense: false });
    }

    fn add(&mut self, puff: Puff) {
        if self.puffs.len() >= MAX_PUFFS {
            self.puffs.pop_front();
        }
        self.puffs.push_back(puff);
    }

    /// A blast of `size` across at `at`: a fireball that swells to that width, and smoke that
    /// rises and drifts off.
    fn explode(&mut self, at: [f64; 3], size: f32, time: f64, seed: u64) {
        let life = self.fireball(at, size, time, seed);
        self.smoke(at, size, life, if size < 4.0 { 1 } else { 3 }, time, seed);
    }

    /// Fire that swells to `size` across, and how long it burns. A big blast billows: a white-hot
    /// core, soon gone, and four lobes of orange fire about it, rising a little as they cool,
    /// which together reach as wide as the blast; it was once one pale ball, which from above
    /// was a flat yellow disc. A small one is a single ball.
    pub(super) fn fireball(&mut self, at: [f64; 3], size: f32, time: f64, seed: u64) -> f64 {
        let life = 0.25 + f64::from(size).sqrt() * 0.08;
        // A flash of light as it goes off, wider than the fire and gone in a moment, a glow
        // about the fire while it burns, and burning bits thrown out, arcing down as they cool.
        self.add(Puff { shape: Shape::Flare, at, rise: 0.0, born: time, life: BLAST_FLASH_LIFE, size: size * BLAST_FLASH, growth: 0.3, height_share: 1.0, color: FLASH_LIGHT, fade_to: FIRE_LIGHT, dense: false });
        self.add(Puff { shape: Shape::Flare, at, rise: f64::from(size) * 0.1, born: time, life: life * 1.3, size: size * FIRE_GLOW, growth: 0.25, height_share: 0.9, color: FIRE_LIGHT, fade_to: FIRE_LIGHT_COOL, dense: false });
        self.throw_embers(at, size, time, seed);
        if size < LOBED_FIREBALL {
            self.add(Puff { shape: Shape::Fireball, at, rise: 0.0, born: time, life, size: size / FIREBALL_PEAK, growth: FIREBALL_GROWTH, height_share: 1.0, color: FIRE_HOT, fade_to: FIRE_COOL, dense: false });
            return life;
        }
        self.add(Puff { shape: Shape::Fireball, at, rise: 0.0, born: time, life: life * 0.6, size: size * 0.5 / FIREBALL_PEAK, growth: FIREBALL_GROWTH, height_share: 1.0, color: FLASH_WHITE, fade_to: FIRE_HOT, dense: false });
        for index in 0..4 {
            let angle = (index as f64 + noise(seed ^ (index * 17 + 1)) * 0.6) / 4.0 * std::f64::consts::TAU;
            let reach = f64::from(size) * 0.22 * (0.7 + 0.6 * noise(seed ^ (index * 17 + 2)));
            let spot = [at[0] + angle.cos() * reach, at[1] + angle.sin() * reach, at[2] + f64::from(size) * 0.08 * noise(seed ^ (index * 17 + 3))];
            let lobe_life = life * (0.8 + 0.4 * noise(seed ^ (index * 17 + 4)));
            self.add(Puff {
                shape: Shape::Fireball,
                at: spot,
                rise: f64::from(size) * 0.15,
                born: time + 0.03 * index as f64,
                life: lobe_life,
                size: size * 0.55 / FIREBALL_PEAK,
                growth: FIREBALL_GROWTH,
                height_share: 1.0,
                color: LOBE_HOT,
                fade_to: LOBE_COOL,
                dense: false,
            });
        }
        life
    }

    /// Burning bits flung out of an explosion `size` across, more and faster the bigger it is.
    pub(super) fn throw_embers(&mut self, at: [f64; 3], size: f32, time: f64, seed: u64) {
        if size < 2.0 {
            return;
        }
        let count = ((size * EMBERS_PER_SIZE) as u64).clamp(3, EMBERS_MOST);
        let speed = EMBER_SPEED * f64::from(size).sqrt() * 4.0;
        for index in 0..count {
            let seed = seed ^ (index + 1).wrapping_mul(0x2f6b_1d35);
            let around = noise(seed ^ 0x61) * std::f64::consts::TAU;
            let up = 0.25 + 0.75 * noise(seed ^ 0x62);
            let fast = speed * (0.5 + 0.7 * noise(seed ^ 0x63));
            let level = (1.0 - up * up).sqrt();
            if self.embers.len() >= MAX_EMBERS {
                self.embers.pop_front();
            }
            self.embers.push_back(Ember {
                at,
                velocity: [around.cos() * level * fast, around.sin() * level * fast, up * fast],
                born: time,
                life: 0.45 + 0.6 * noise(seed ^ 0x64),
                size: (0.5 + 0.06 * size).min(2.2) * (0.7 + 0.6 * noise(seed ^ 0x65) as f32),
            });
        }
    }

    /// The light of a blast `size` across falling on the ground at `spot`, gone in a moment.
    pub(super) fn ground_flash(&mut self, spot: [f64; 3], size: f32, time: f64) {
        self.add(Puff { shape: Shape::Flare, at: [spot[0], spot[1], spot[2] + 0.4], rise: 0.0, born: time, life: GROUND_FLASH_LIFE, size: size * GROUND_FLASH, growth: 0.4, height_share: 0.04, color: GROUND_LIGHT, fade_to: FIRE_LIGHT_COOL, dense: false });
    }

    /// A column thrown up where a shell lands: earth on the ground, spray on the water.
    pub(super) fn fountain(&mut self, at: [f64; 3], size: f32, columns: u64, on_water: bool, time: f64, seed: u64) {
        let (color, fade_to) = if on_water { (FOAM, FOAM_OLD) } else { (DIRT, DUST) };
        for index in 0..columns {
            let angle = noise(seed ^ (index * 11 + 5)) * std::f64::consts::TAU;
            let reach = f64::from(size) * 0.2 * noise(seed ^ (index * 11 + 6));
            let spot = [at[0] + angle.cos() * reach, at[1] + angle.sin() * reach, at[2]];
            let rise = f64::from(size) * (1.4 + 0.6 * noise(seed ^ (index * 11 + 7)));
            let life = 0.7 + 0.4 * noise(seed ^ (index * 11 + 8));
            self.add(Puff { shape: Shape::Smoke, at: spot, rise, born: time, life, size: size * 0.32, growth: 0.5, height_share: 1.6, color, fade_to, dense: false });
        }
    }

    /// A puff of dust, or of spray on the water, kicked up where a small round lands.
    pub(super) fn kick_up(&mut self, at: [f64; 3], size: f32, on_water: bool, time: f64) {
        let (color, fade_to) = if on_water { (FOAM, FOAM_OLD) } else { (DUST, SMOKE_PALE) };
        self.add(Puff { shape: Shape::Smoke, at, rise: f64::from(size) * 0.8, born: time, life: 0.6, size: size * 0.6, growth: 0.8, height_share: 1.0, color, fade_to, dense: false });
    }

    /// An artillery installation's muzzle blast, `strength` from 0 to 1 (the T3's): a ball of
    /// fire out past the muzzle, a bank of smoke rolling out after the shell and hanging there,
    /// and dust blown off the ground under the muzzle by the shock. A dozen or so particles a shot, and the gun
    /// fires every several seconds, so it costs next to nothing.
    #[allow(clippy::too_many_arguments)]
    fn muzzle_blast(&mut self, at: [f64; 3], along: [f64; 3], bore: f32, strength: f32, foot: [f64; 3], time: f64, seed: u64) {
        let bore = f64::from(bore);
        let out = |reach: f64| std::array::from_fn::<f64, 3, _>(|axis| at[axis] + along[axis] * bore * reach);
        self.add(Puff {
            shape: Shape::Fireball,
            at: out(1.6),
            rise: 0.0,
            born: time,
            life: 0.16 + 0.08 * f64::from(strength),
            size: (bore * (1.2 + 1.3 * f64::from(strength))) as f32,
            growth: 0.9,
            height_share: 0.8,
            color: FLASH_WHITE,
            fade_to: FIRE_HOT,
            dense: false,
        });
        // The bank of smoke: puffs strung out along the shell's way, slow, broad and long-lived.
        let puffs = 3 + (4.0 * strength).round() as u64;
        for index in 0..puffs {
            let vary = |salt: u64| noise(seed ^ (index * 53 + salt + 7)) - 0.5;
            let speed = bore * (1.5 + 0.9 * index as f64) * (1.0 + vary(1) * 0.5);
            let velocity = std::array::from_fn(|axis| (along[axis] + [vary(2), vary(3), vary(4) * 0.4][axis] * 0.9) * speed);
            self.add_drift(Drift {
                at: out(0.5 + 0.6 * index as f64),
                velocity,
                rise: bore * 0.5,
                born: time + 0.03 * index as f64,
                life: (2.5 + 2.5 * f64::from(strength)) * (0.8 + 0.4 * (vary(5) + 0.5)),
                size: (bore * (1.3 + 0.9 * f64::from(strength)) * (0.8 + 0.4 * (vary(6) + 0.5))) as f32,
                growth: 2.2,
                color: GUNSMOKE,
                fade_to: GUNSMOKE_OLD,
                opacity: 0.5,
            });
        }
        // The ground round the gun scoured by the blast: dust blown off it under the muzzle, out
        // the way it fired.
        let ground_under = [at[0], at[1], foot[2]];
        let flat = {
            let length = along[0].hypot(along[1]).max(1e-6);
            [along[0] / length, along[1] / length]
        };
        for index in 0..(2 + (3.0 * strength).round() as u64) {
            let vary = |salt: u64| noise(seed ^ (index * 71 + salt + 13)) - 0.5;
            let sideways = vary(1) * 1.6;
            let speed = bore * 4.0 * (1.0 + vary(2) * 0.6);
            self.add_drift(Drift {
                at: ground_under,
                velocity: [(flat[0] - flat[1] * sideways) * speed, (flat[1] + flat[0] * sideways) * speed, bore * 0.6],
                rise: bore * 0.4,
                born: time,
                life: 1.4 + 1.0 * f64::from(strength),
                size: (bore * (0.9 + 0.8 * f64::from(strength))) as f32,
                growth: 2.0,
                color: DUST,
                fade_to: DUST,
                opacity: 0.45,
            });
        }
    }

    /// A ring of dust, or of foam, running out over the ground from a big blast.
    pub(super) fn ring(&mut self, at: [f64; 3], size: f32, life: f64, on_water: bool, time: f64) {
        let (color, fade_to) = if on_water { (FOAM, FOAM_OLD) } else { (DUST, DUST) };
        self.add(Puff { shape: Shape::Wake, at: [at[0], at[1], at[2] + 0.3], rise: 0.0, born: time, life, size: size * 0.6, growth: 1.8, height_share: 0.05, color, fade_to, dense: false });
    }

    /// Where a shell lands, by what fired it: `size` across, as wide as its blast. A round with
    /// no blast is a spark and a puff of dust; artillery and bombs throw up earth, or spray, the
    /// heaviest with a ring of dust; a battleship's round is an artillery round with less of a
    /// bang; flak bursts into black smoke; a torpedo throws up a column of water.
    fn burst(&mut self, at: [f64; 3], style: ShotStyle, size: f32, on_water: bool, time: f64, seed: u64) {
        // A Directorate round goes off in a blue-white pop of light first, wider than its fire,
        // and one with no blast is that pop alone, with no fire.
        if style.survey && style.look != ShotLook::Torpedo {
            self.add(Puff { shape: Shape::Flare, at, rise: 0.0, born: time, life: BLAST_FLASH_LIFE * 1.6, size: size * BLAST_FLASH * SURVEY_POP, growth: 0.5, height_share: 1.0, color: SURVEY_FLASH, fade_to: SURVEY_GLOW, dense: false });
            if style.look == ShotLook::Tracer {
                self.add(Puff { shape: Shape::Fireball, at, rise: 0.0, born: time, life: 0.18, size: size / FIREBALL_PEAK * 0.8, growth: FIREBALL_GROWTH, height_share: 1.0, color: SURVEY_FLASH, fade_to: SURVEY_GLOW, dense: false });
                self.kick_up(at, size, on_water, time);
                return;
            }
        }
        match style.look {
            ShotLook::Tracer => {
                self.fireball(at, size, time, seed);
                self.kick_up(at, size, on_water, time);
            }
            ShotLook::Cannon => {
                let life = self.fireball(at, size, time, seed);
                self.smoke(at, size, life, 1, time, seed);
                self.kick_up(at, size * 0.8, on_water, time);
            }
            ShotLook::Artillery | ShotLook::Bomb => {
                let life = self.fireball(at, size, time, seed);
                self.smoke(at, size, life, 2, time, seed);
                let heavy = style.look == ShotLook::Bomb || style.scale >= 1.3;
                self.fountain(at, size, if heavy { 4 } else { 3 }, on_water, time, seed);
                if heavy {
                    self.ring(at, size, 0.8, on_water, time);
                }
            }
            ShotLook::HeavyGun => {
                let life = self.fireball(at, size, time, seed);
                self.smoke(at, size, life, 1, time, seed);
                if on_water {
                    self.fountain(at, size, 2, true, time, seed);
                }
            }
            // A small flash, and black smoke as wide as the blast.
            ShotLook::Flak => {
                self.add(Puff { shape: Shape::Fireball, at, rise: 0.0, born: time, life: 0.15, size: size * 0.3, growth: 0.4, height_share: 1.0, color: FIRE_HOT, fade_to: FIRE_COOL, dense: false });
                for index in 0..3 {
                    let angle = noise(seed ^ (index * 13 + 1)) * std::f64::consts::TAU;
                    let reach = f64::from(size) * 0.25 * noise(seed ^ (index * 13 + 2));
                    let spot = [at[0] + angle.cos() * reach, at[1] + angle.sin() * reach, at[2] + reach * 0.3];
                    let life = 1.4 + 0.4 * noise(seed ^ (index * 13 + 3));
                    self.add(Puff { shape: Shape::Smoke, at: spot, rise: 0.6, born: time, life, size: size * 0.45, growth: 0.8, height_share: 1.0, color: FLAK_BLACK, fade_to: SMOKE_DARK, dense: false });
                }
            }
            // A column of water as tall as a ship, whatever the torpedo's blast.
            ShotLook::Torpedo => {
                let size = size.max(TORPEDO_SPOUT);
                self.fireball(at, size * 0.4, time, seed);
                self.fountain(at, size, 3, on_water, time, seed);
                if on_water {
                    self.add(Puff { shape: Shape::Smoke, at, rise: f64::from(size) * 1.5, born: time, life: 1.3, size: size * 0.5, growth: 0.6, height_share: 3.0, color: FOAM, fade_to: FOAM_OLD, dense: false });
                }
                self.ring(at, size, 1.2, on_water, time);
            }
        }
    }

    /// Sparks off armor where a shell traveling along `travel` struck at `at`: a few short,
    /// bright streaks thrown back and out from the hit, gone in a moment, bigger for a bigger gun.
    pub(super) fn sparks(&mut self, at: [f64; 3], travel: glam::Vec3, scale: f32, survey: bool, time: f64, seed: u64) {
        let back = -travel;
        let side = back.any_orthonormal_vector();
        let up = back.cross(side);
        for index in 0..SPARKS {
            let seed = seed ^ (index + 1).wrapping_mul(0x51_7cc1);
            let around = (noise(seed ^ 0x1) * std::f64::consts::TAU) as f32;
            let spread = 0.4 + 0.9 * noise(seed ^ 0x2) as f32;
            let direction = (back + (side * around.cos() + up * around.sin()) * spread + glam::Vec3::Z * 0.3).normalize_or_zero();
            self.add_flash(Flash {
                at,
                direction: direction.to_array(),
                length: (3.5 + 4.5 * noise(seed ^ 0x3) as f32) * scale.max(0.6),
                width: 0.8 * scale.max(0.6),
                born: time,
                life: 0.15 + 0.15 * noise(seed ^ 0x4),
                color: if survey { SURVEY_SPARK } else { SPARK },
            });
        }
    }

    /// A tactical missile's blast: its fireball and smoke, and a ring of dust or foam.
    fn missile_burst(&mut self, at: [f64; 3], size: f32, on_water: bool, time: f64, seed: u64) {
        let life = self.fireball(at, size, time, seed);
        self.smoke(at, size, life, 3, time, seed);
        self.ring(at, size, 0.9, on_water, time);
    }

    /// A nuclear blast, `size` across: a white flash and fire as wide as the blast, a shock ring
    /// running out over the ground, a skirt of dust, and a mushroom cloud: a column of dust rising
    /// from the ground into a broad cap that billows out as it climbs, lit orange from below at
    /// first and greying over some ten seconds. Its smoke is dense, thinning only at the end.
    fn mushroom(&mut self, at: [f64; 3], size: f32, time: f64, seed: u64) {
        let across = f64::from(size);
        let dense = |shape, at, rise, born, life, size, growth, height_share, color, fade_to| Puff { shape, at, rise, born, life, size, growth, height_share, color, fade_to, dense: true };
        self.fireball(at, size, time, seed);
        self.add(Puff { shape: Shape::Fireball, at, rise: 0.0, born: time, life: 0.4, size: size * 0.6, growth: 0.5, height_share: 1.0, color: FLASH_WHITE, fade_to: FIRE_HOT, dense: false });
        self.add(Puff { shape: Shape::Wake, at: [at[0], at[1], at[2] + 0.5], rise: 0.0, born: time, life: 2.0, size: size * 0.5, growth: 3.0, height_share: 0.02, color: [0.85, 0.82, 0.75], fade_to: DUST, dense: false });
        // The skirt: dust rolling out low round the foot of the column.
        for index in 0..6 {
            let angle = (f64::from(index) + 0.5) / 6.0 * std::f64::consts::TAU;
            let spot = [at[0] + angle.cos() * across * 0.22, at[1] + angle.sin() * across * 0.22, at[2] + across * 0.04];
            self.add(dense(Shape::Smoke, spot, across * 0.01, time + 0.4, 8.0, size * 0.24, 0.6, 0.45, DUST, SMOKE_PALE));
        }
        // The column, from the ground to the cap, each puff a little after the one below it.
        let cap = at[2] + across * 0.75;
        for index in 0..8 {
            let height = across * (0.05 + 0.09 * f64::from(index));
            self.add(dense(Shape::Smoke, [at[0], at[1], at[2] + height], across * 0.03, time + 0.2 + 0.12 * f64::from(index), 12.0, size * 0.21, 0.4, 1.3, STEM, SMOKE_PALE));
        }
        // The fireball climbing ahead of the column into the cap.
        self.add(Puff { shape: Shape::Fireball, at: [at[0], at[1], at[2] + across * 0.15], rise: across * 0.18, born: time + 0.2, life: 3.5, size: size * 0.28, growth: 0.5, height_share: 1.0, color: FIRE_HOT, fade_to: FIRE_COOL, dense: false });
        // The cap: a ring of cloud rolling outward round its rim, and a dome over it.
        for index in 0..10 {
            let angle = f64::from(index) / 10.0 * std::f64::consts::TAU;
            let spot = [at[0] + angle.cos() * across * 0.22, at[1] + angle.sin() * across * 0.22, cap];
            self.add(dense(Shape::Smoke, spot, across * 0.04, time + 0.7, 12.0, size * 0.28, 0.8, 0.6, FIRE_COOL, SMOKE_PALE));
        }
        for index in 0..4 {
            let angle = (f64::from(index) + 0.5) / 4.0 * std::f64::consts::TAU;
            let spot = [at[0] + angle.cos() * across * 0.1, at[1] + angle.sin() * across * 0.1, cap + across * 0.08];
            self.add(dense(Shape::Smoke, spot, across * 0.04, time + 0.8, 12.5, size * 0.3, 0.7, 0.7, FIRE_COOL, SMOKE_PALE));
        }
    }

    /// Smoke after a fireball that burns for `life`: `clouds` of it, rising and drifting off.
    pub(super) fn smoke(&mut self, at: [f64; 3], size: f32, life: f64, clouds: u64, time: f64, seed: u64) {
        // A big blast sends up more of it, and the first of it black, out of the heart of the fire.
        let clouds = if size >= 6.0 { clouds + 1 } else { clouds };
        for index in 0..clouds {
            let (color, fade_to) = if index == 0 && size >= 6.0 { (SMOKE_BLACK, SMOKE_DARK) } else { (SMOKE_DARK, SMOKE_PALE) };
            let angle = noise(seed ^ (index * 7 + 1)) * std::f64::consts::TAU;
            let reach = f64::from(size) * 0.35 * noise(seed ^ (index * 7 + 2));
            let spot = [at[0] + angle.cos() * reach, at[1] + angle.sin() * reach, at[2] + f64::from(size) * 0.2];
            let puff_life = life * 3.0 + noise(seed ^ (index * 7 + 3)) * life;
            self.add(Puff {
                shape: Shape::Smoke,
                at: spot,
                rise: f64::from(size) * 0.6,
                born: time + life * 0.3,
                life: puff_life,
                size: size * 0.7,
                growth: 1.2,
                height_share: 1.0,
                color,
                fade_to,
                dense: false,
            });
        }
    }

    /// What a shell looks like: as worked out when it was first seen, or, for one not yet seen
    /// (`note_events` comes first each frame), a guess from its blast.
    pub fn shot(&self, projectile: &ProjectileView) -> ShotStyle {
        self.shots.binary_search_by_key(&projectile.id, |shot| shot.0).map_or_else(|_| ShotStyle::guess(projectile, false), |index| self.shots[index].1)
    }

    /// Works out what each shell new in `current` looks like, from the weapons of the unit that
    /// fired it, if it is in sight.
    fn note_shots(&mut self, current: &SimSnapshot, water: Option<f64>, looks: &[UnitLook]) {
        let mut fresh: Vec<(SimId, ShotStyle)> = Vec::new();
        for projectile in current.projectiles.iter().chain(&current.landed) {
            if projectile.kind != ProjectileKind::Shell || self.shots.binary_search_by_key(&projectile.id, |shot| shot.0).is_ok() || fresh.iter().any(|shot| shot.0 == projectile.id) {
                continue;
            }
            let unit = current.units.binary_search_by_key(&projectile.source, |unit| unit.id).ok().map(|index| &current.units[index]);
            let shooter = unit.and_then(|unit| looks.get(usize::from(unit.blueprint)));
            let under_water = water.is_some_and(|water| f64::from(projectile.z) * RAW_TO_WORLD < water);
            let style = ShotStyle::resolve(projectile, shooter, under_water);
            fresh.push((projectile.id, unit.map_or(style, |unit| style.of_faction(unit.faction))));
        }
        if !fresh.is_empty() {
            self.shots.extend(fresh);
            self.shots.sort_unstable_by_key(|shot| shot.0);
        }
    }

    /// Which unit a wreck was, as a raw blueprint id, and which way it faced, if its making was
    /// seen: wrecks already there, or made out of sight, are not known.
    pub fn wreck_origin(&self, wreck: SimId) -> Option<(u16, [f32; 2])> {
        let index = self.wreck_origins.binary_search_by_key(&wreck, |origin| origin.0).ok()?;
        let (_, blueprint, facing) = self.wreck_origins[index];
        Some((blueprint, facing))
    }

    /// Starts what the latest snapshot shows has happened since the one before: shells and
    /// missiles that have hit, and units that have died. Call every frame; each snapshot is
    /// looked at once. `ground` gives the ground's height at a point, so that what lands on it
    /// leaves a mark, and `water` the water's height, under which nothing is marked. `looks`
    /// says where each unit's laser turrets are drawn, for drawing a beam from the right one.
    pub fn note_events(&mut self, previous: &SimSnapshot, current: &SimSnapshot, time: f64, ground: &dyn Fn(f64, f64) -> f64, water: Option<f64>, looks: &[UnitLook]) {
        // The ground under a point, if a blast there would mark it.
        let marks = |at: [f64; 3], reach: f64| {
            let height = ground(at[0], at[1]);
            (at[2] - height <= reach && water.is_none_or(|water| height >= water)).then_some([at[0], at[1], height])
        };
        if self.seen_tick == Some(current.tick) {
            return;
        }
        self.seen_tick = Some(current.tick);
        self.note_shots(current, water, looks);
        // A shell gone from the latest snapshot has hit, or run out: where the simulation says it
        // struck, if the snapshot says, or else where it last was. It is drawn flying on to that
        // point (build_projectile_instances), so it bursts as the snapshot after it would be due.
        let arrival = (f64::from(current.tick) / crate::sim::blueprints::TICKS_PER_SECOND as f64).max(time);
        for hit in &current.shield_impacts {
            let at = raw_point(hit.point[0], hit.point[1], hit.point[2]);
            let radial = glam::Vec3::from(std::array::from_fn(|axis| {
                ((f64::from(hit.point[axis]) - f64::from(hit.center[axis])) * RAW_TO_WORLD) as f32
            }));
            let direction = radial.try_normalize().unwrap_or(glam::Vec3::Z).to_array();
            let color = match hit.dome_team {
                crate::sim::components::Team::Blue => [0.76, 0.90, 1.0],
                crate::sim::components::Team::Red => [1.0, 0.80, 0.80],
            };
            let splash = (f64::from(hit.splash) * RAW_TO_WORLD) as f32;
            self.add_flash(Flash {
                at,
                direction,
                length: 7.0 + (0.12 * splash).min(8.0),
                width: 18.0 + (0.55 * splash).min(24.0),
                born: arrival + strike_offset(hit.projectile),
                life: 0.30,
                color,
            });
        }
        merge_by_id(&current.projectiles, &previous.projectiles, |projectile| projectile.id, |still_there, last_seen| {
            // The surface flare replaces the shell's ordinary explosion and ground scar.
            if still_there.is_some() || current.shield_impacts.binary_search_by_key(&last_seen.id, |hit| hit.projectile).is_ok() {
                return;
            }
            let struck = current.landed.binary_search_by_key(&last_seen.id, |landed| landed.id).ok().map(|index| &current.landed[index]);
            let (projectile, time) = match struck {
                Some(struck) => (struck, arrival),
                None => (last_seen, time),
            };
            let time = time + strike_offset(projectile.id);
            let least: f32 = match projectile.kind {
                ProjectileKind::Shell | ProjectileKind::Beam => 2.5,
                ProjectileKind::Discharge => 8.0,
                ProjectileKind::TacticalMissile => 14.0,
                ProjectileKind::Interceptor => 30.0,
                ProjectileKind::StrategicMissile => 220.0,
            };
            // The fireball is as wide as the blast that does the damage, so that a bomb or a
            // heavy shell shows how far it reaches.
            let blast = (f64::from(projectile.splash) * RAW_TO_WORLD * 2.0) as f32;
            let size = least.max(blast);
            let at = raw_point(projectile.x, projectile.y, projectile.z);
            let seed = u64::from(projectile.id.0);
            // On the water, or just over it, a shell throws up spray rather than earth.
            let on_water = water.is_some_and(|water| ground(at[0], at[1]) < water && at[2] <= water + SCAR_REACH);
            let style = self.shot(projectile);
            // A missile that ends high in the air was shot down, or is an interceptor that met its
            // missile: it bursts there, with no mushroom cloud, ring of dust, or mark below.
            let missile = matches!(projectile.kind, ProjectileKind::TacticalMissile | ProjectileKind::StrategicMissile | ProjectileKind::Interceptor);
            if missile && at[2] - ground(at[0], at[1]).max(water.unwrap_or(f64::MIN)) > AIRBURST_HEIGHT {
                let across = if projectile.kind == ProjectileKind::StrategicMissile { NUCLEAR_AIRBURST_SIZE } else { least.max(blast) };
                let life = self.fireball(at, across, time, seed);
                self.smoke(at, across, life, 3, time, seed);
                return;
            }
            // A gun's shell that strikes a unit's armor throws sparks back the way it came.
            let direct = matches!(style.look, ShotLook::Tracer | ShotLook::Cannon | ShotLook::HeavyGun);
            if projectile.kind == ProjectileKind::Shell && direct && !on_water && struck.is_some() {
                let struck_unit = current.units.iter().any(|unit| {
                    let reach = f64::from(unit.radius) * RAW_TO_WORLD * SPARK_REACH;
                    let center = raw_point(unit.x, unit.y, unit.z);
                    unit.team != projectile.team && (0..3).map(|axis| (center[axis] - at[axis]).powi(2)).sum::<f64>() < reach * reach
                });
                if struck_unit {
                    let before = raw_point(last_seen.x, last_seen.y, last_seen.z);
                    let travel = glam::Vec3::from(std::array::from_fn(|axis| (at[axis] - before[axis]) as f32)).try_normalize().unwrap_or(glam::Vec3::NEG_Z);
                    self.sparks(at, travel, style.scale, style.survey, time, seed);
                }
            }
            match projectile.kind {
                ProjectileKind::Shell => self.burst(at, style, size, on_water, time, seed),
                ProjectileKind::TacticalMissile | ProjectileKind::Interceptor => self.missile_burst(at, size, on_water, time, seed),
                ProjectileKind::StrategicMissile => self.mushroom(at, size, time, seed),
                ProjectileKind::Discharge | ProjectileKind::Beam => self.explode(at, size, time, seed),
            }
            // Shells that land leave a crater, and a strategic missile scorches a wide circle. Flak
            // bursts in the air, and a torpedo in the water.
            let marking = projectile.kind != ProjectileKind::Shell || !matches!(style.look, ShotLook::Flak | ShotLook::Torpedo);
            if let Some(spot) = marks(at, SCAR_REACH).filter(|_| projectile.kind != ProjectileKind::Shell || style.look != ShotLook::Torpedo) {
                self.ground_flash(spot, size, time);
            }
            if let Some(spot) = marks(at, SCAR_REACH).filter(|_| marking) {
                let strategic = projectile.kind == ProjectileKind::StrategicMissile;
                let radius = if strategic { size * 0.6 } else { (least * 1.4).max(blast * 0.55) };
                self.scar(spot, radius, !strategic, time, seed);
            }
        });
        // A shell's look is kept while it flies, and for the frames that draw it on to where it
        // struck.
        let known = |projectiles: &[ProjectileView], id: SimId| projectiles.binary_search_by_key(&id, |projectile| projectile.id).is_ok();
        self.shots.retain(|shot| known(&current.projectiles, shot.0) || known(&current.landed, shot.0));
        // A laser's beam is fired and lands within a tick, so it is never seen in flight: it is
        // drawn from its muzzle to where it struck, with a flash there.
        for struck in current.landed.iter().filter(|struck| struck.kind == ProjectileKind::Beam) {
            let Some(from) = struck.from else { continue };
            let to = raw_point(struck.x, struck.y, struck.z);
            let team = match struck.team {
                crate::sim::components::Team::Blue => super::instances::BLUE,
                crate::sim::components::Team::Red => super::instances::RED,
            };
            if self.beams.len() >= MAX_BEAMS {
                self.beams.pop_front();
            }
            // From the lens of the turret that fired it, if its unit is in sight.
            let from = raw_point(from[0], from[1], from[2]);
            let shooter = current.units.binary_search_by_key(&struck.source, |unit| unit.id).ok().map(|index| &current.units[index]);
            let from = shooter.and_then(|unit| looks.get(usize::from(unit.blueprint)).map(|look| super::instances::laser_muzzle(look, unit, from, to))).unwrap_or(from);
            // Beams fired in the same tick flash one after another within it, as shells burst.
            let born = arrival + strike_offset(struck.id);
            self.beams.push_back(LaserBeam { from, to, born, color: team.map(|channel| channel + (1.0 - channel) * LASER_WHITEN) });
            self.explode(to, 3.0, born, u64::from(struck.id.0));
        }
        // A unit that dies leaves a wreck where it stood. One that only goes out of sight does not,
        // nor a remembered structure found gone: it died out of sight, long since.
        let mut gone: Vec<UnitView> = Vec::new();
        merge_by_id(&current.units, &previous.units, |unit| unit.id, |still_there, unit| {
            if still_there.is_none() && !unit.remembered {
                gone.push(*unit);
            }
        });
        // Wrecks that are gone, reclaimed or burnt away, are forgotten.
        self.wreck_origins.retain(|(wreck, _, _)| current.wrecks.binary_search_by_key(wreck, |seen| seen.id).is_ok());
        // Units that blow up as they are destroyed, as wide as the damage they do.
        for (index, blast) in current.blasts.iter().enumerate() {
            let (x, y) = (f64::from(blast.x) * RAW_TO_WORLD, f64::from(blast.y) * RAW_TO_WORLD);
            let height = ground(x, y);
            let at = [x, y, water.map_or(height, |water| height.max(water))];
            let size = (f64::from(blast.radius) * RAW_TO_WORLD * 2.0) as f32;
            let seed = (u64::from(current.tick) << 20) ^ index as u64 ^ 0x5eed;
            self.explode(at, size, time, seed);
            if let Some(spot) = marks(at, SCAR_REACH) {
                self.ground_flash(spot, size, time);
                self.scar(spot, size * 0.55, false, time, seed);
            }
        }
        self.note_wrecks_coming_down(previous, current, time, ground, water);
        if gone.is_empty() {
            return;
        }
        let mut blasts = Vec::new();
        merge_by_id(&previous.wrecks, &current.wrecks, |wreck| wreck.id, |before, wreck| {
            if before.is_some() || wreck.kind != WreckKind::Debris {
                return;
            }
            let near = |unit: &&UnitView| {
                let (dx, dy) = (f64::from(unit.x - wreck.x), f64::from(unit.y - wreck.y));
                dx.hypot(dy) <= f64::from(unit.radius + wreck.radius) * 1.5
            };
            if let Some(unit) = gone.iter().find(near) {
                blasts.push(*unit);
                let facing = [unit.facing[0] as f32, unit.facing[1] as f32];
                let length = facing[0].hypot(facing[1]);
                let facing = if length > 0.0 { [facing[0] / length, facing[1] / length] } else { [0.0, 1.0] };
                if let Err(at) = self.wreck_origins.binary_search_by_key(&wreck.id, |origin| origin.0) {
                    self.wreck_origins.insert(at, (wreck.id, unit.blueprint, facing));
                }
            }
        });
        for unit in blasts {
            let radius = f64::from(unit.radius) * RAW_TO_WORLD;
            let size = (radius * 2.6) as f32;
            let at = raw_point(unit.x, unit.y, unit.z);
            self.explode(at, size, time, u64::from(unit.id.0) << 1);
            let floor = ground(at[0], at[1]).max(water.unwrap_or(f64::MIN));
            self.scatter_debris(&unit, at, radius, floor, time);
            // Units that die on the ground light it up and scorch it.
            if let Some(spot) = marks(at, radius * 2.0 + SCAR_REACH) {
                self.ground_flash(spot, size, time);
                self.scar(spot, (radius * 1.6) as f32, false, time, u64::from(unit.id.0) << 1);
            }
        }
    }

    /// Debris that has come down since the last snapshot (`render::wrecks`): a downed aircraft
    /// that has struck the ground bursts into flame, throws up earth, and scorches it; one that
    /// has struck the water throws up spray and a ring of foam. A ship that has just begun to
    /// sink churns up a ring of foam round it.
    fn note_wrecks_coming_down(&mut self, previous: &SimSnapshot, current: &SimSnapshot, time: f64, ground: &dyn Fn(f64, f64) -> f64, water: Option<f64>) {
        let mut landed: Vec<(WreckView, bool)> = Vec::new();
        merge_by_id(&previous.wrecks, &current.wrecks, |wreck| wreck.id, |before, wreck| {
            let fell = before.is_some_and(|before| before.motion == WreckMotion::Falling) && wreck.motion != WreckMotion::Falling;
            if fell {
                landed.push((*wreck, true));
            } else if before.is_none() && wreck.motion == WreckMotion::Sinking {
                landed.push((*wreck, false));
            }
        });
        for (wreck, fell) in landed {
            let radius = f64::from(wreck.radius) * RAW_TO_WORLD;
            let at = raw_point(wreck.x, wreck.y, wreck.z);
            let size = (radius * 2.6) as f32;
            let seed = (u64::from(wreck.id.0) << 2) | 1;
            match (wreck.motion, water) {
                (WreckMotion::Sinking, Some(water)) => {
                    let surface = [at[0], at[1], water];
                    // Only one going in at the surface: one that has come into sight deep down
                    // is nothing new.
                    if at[2] - radius > water + 1.0 || at[2] + radius < water {
                        continue;
                    }
                    if fell {
                        self.fountain(surface, size * 1.3, 5, true, time, seed);
                        self.add(Puff { shape: Shape::Smoke, at: surface, rise: f64::from(size) * 1.4, born: time, life: 1.1, size: size * 0.45, growth: 0.6, height_share: 2.5, color: FOAM, fade_to: FOAM_OLD, dense: false });
                    }
                    self.ring(surface, size * 1.2, if fell { 1.2 } else { 1.8 }, true, time);
                }
                _ if fell => {
                    let spot = [at[0], at[1], ground(at[0], at[1])];
                    self.explode(spot, size, time, seed);
                    self.fountain(spot, size, 3, false, time, seed);
                    self.scar(spot, (radius * 1.8) as f32, false, time, seed);
                }
                _ => {}
            }
        }
    }

    /// Fire and black smoke trailed by a downed aircraft as it falls, and what a wreck sinking in
    /// the water sends up: foam churned round it and smoke from what still burns, while it goes
    /// under, then bubbles breaking on the surface over it, until it lies on the floor.
    fn wreck_trails(&mut self, previous: &SimSnapshot, current: &SimSnapshot, alpha: f64, water: Option<f64>, time: f64) {
        let mut clocks = std::mem::take(&mut self.sinking_puffs);
        let mut next_clocks = Vec::with_capacity(clocks.len());
        clocks.sort_unstable_by_key(|clock| clock.0);
        merge_by_id(&previous.wrecks, &current.wrecks, |wreck| wreck.id, |before, wreck| {
            let (Some(water), WreckMotion::Sinking) = (water, wreck.motion) else { return };
            let now = [wreck.x, wreck.y, wreck.z];
            let then = before.map_or(now, |before| [before.x, before.y, before.z]);
            let at: [f64; 3] = std::array::from_fn(|axis| (f64::from(then[axis]) + (f64::from(now[axis]) - f64::from(then[axis])) * alpha) * RAW_TO_WORLD);
            let radius = f64::from(wreck.radius) * RAW_TO_WORLD;
            let going_under = at[2] + radius * 0.8 > water;
            let every = if going_under { GOING_UNDER_EVERY } else { BUBBLES_EVERY };
            let last = clocks.binary_search_by_key(&wreck.id, |clock| clock.0).ok().map(|index| clocks[index].1);
            // New, or out of sight for a while: start from now.
            let mut next = last.filter(|last| time - last < 2.0 && *last <= time).map_or(time, |last| last + every);
            let mut sent = last.unwrap_or(time);
            while next <= time {
                let seed = (u64::from(wreck.id.0) << 24) ^ (next / every) as u64;
                let angle = noise(seed ^ 0x21) * std::f64::consts::TAU;
                let reach = radius * (0.2 + 0.7 * noise(seed ^ 0x22));
                let spot = [at[0] + angle.cos() * reach, at[1] + angle.sin() * reach, water + 0.3];
                let size = (radius * (0.35 + 0.3 * noise(seed ^ 0x23))) as f32;
                if going_under {
                    self.add(Puff { shape: Shape::Wake, at: spot, rise: 0.0, born: next, life: 1.4, size, growth: 1.6, height_share: 0.12, color: FOAM, fade_to: FOAM_OLD, dense: false });
                    if at[2] + radius * 0.3 > water {
                        let top = [at[0], at[1], at[2] + radius * 0.6];
                        self.add(Puff { shape: Shape::Smoke, at: top, rise: 3.0, born: next, life: 2.2, size: size * 1.4, growth: 1.4, height_share: 1.0, color: SMOKE_DARK, fade_to: SMOKE_PALE, dense: false });
                    }
                } else {
                    self.add(Puff { shape: Shape::Wake, at: spot, rise: 0.0, born: next, life: 0.8, size: size * 0.45, growth: 0.9, height_share: 0.3, color: FOAM, fade_to: FOAM_OLD, dense: false });
                }
                sent = next;
                next += every;
            }
            next_clocks.push((wreck.id, sent));
        });
        self.sinking_puffs = next_clocks;
    }

    /// Pieces of a unit `radius` across that has blown up at `at`: a few for a small one, more
    /// for a large, most burnt black, some bare hull and a few still in its team's color, flung up and out.
    fn scatter_debris(&mut self, unit: &UnitView, at: [f64; 3], radius: f64, floor: f64, time: f64) {
        let pieces = (radius * 1.2).clamp(4.0, 12.0) as u64;
        let team = match unit.team {
            crate::sim::components::Team::Blue => super::instances::BLUE,
            crate::sim::components::Team::Red => super::instances::RED,
        };
        for index in 0..pieces {
            let seed = (u64::from(unit.id.0) << 16) ^ (index * 31 + 7);
            let angle = noise(seed ^ 0x41) * std::f64::consts::TAU;
            let out = radius * (1.2 + 2.2 * noise(seed ^ 0x42));
            let up = radius * (1.5 + 2.5 * noise(seed ^ 0x43)) + 4.0;
            let side = (radius * (0.14 + 0.18 * noise(seed ^ 0x44))) as f32;
            let tumble = [noise(seed ^ 0x45) as f32 - 0.5, noise(seed ^ 0x46) as f32 - 0.5, 0.3];
            let length = tumble.iter().map(|value| value * value).sum::<f32>().sqrt();
            let color = match index % 4 {
                0 => team.map(|channel| channel * 0.7),
                1 => super::instances::FACTION_HULL.map(|channel| channel * 0.55),
                _ => CHARRED_PIECE,
            };
            if self.debris.len() >= MAX_DEBRIS {
                self.debris.pop_front();
            }
            self.debris.push_back(Debris {
                at: [at[0], at[1], at[2].max(floor) + radius * 0.3],
                velocity: [angle.cos() * out, angle.sin() * out, up],
                floor,
                axis: tumble.map(|value| value / length),
                spin: (6.0 + 8.0 * noise(seed ^ 0x47)) as f32,
                size: [side, side * 0.8, side * 0.45],
                color,
                born: time,
                life: 2.5 + 1.5 * noise(seed ^ 0x48),
            });
        }
    }

    /// Smoke from units that have lost more than `SMOKES_BELOW` of their health, more and darker
    /// the worse they are hurt, and flames licking up from those below `BURNS_BELOW`, so that
    /// a battle shows who is losing it. Each unit sends up a puff now and then rather than every
    /// frame, so that a field of wrecks-to-be stays within the puffs' budget. Not from what is
    /// remembered out of sight, nor from a structure still going up.
    fn damage_smoke(&mut self, previous: &SimSnapshot, current: &SimSnapshot, alpha: f64, time: f64) {
        let mut clocks = std::mem::take(&mut self.damage_puffs);
        let mut next_clocks = Vec::with_capacity(clocks.len());
        clocks.sort_unstable_by_key(|clock| clock.0);
        merge_by_id(&previous.units, &current.units, |unit| unit.id, |before, unit| {
            let health = f64::from(unit.health_permille) / 1000.0;
            if health >= SMOKES_BELOW || unit.remembered || unit.built_permille < 1000 {
                return;
            }
            let now = [unit.x, unit.y, unit.z];
            let then = before.map_or(now, |before| [before.x, before.y, before.z]);
            let at: [f64; 3] = std::array::from_fn(|axis| (f64::from(then[axis]) + (f64::from(now[axis]) - f64::from(then[axis])) * alpha) * RAW_TO_WORLD);
            let radius = f64::from(unit.radius) * RAW_TO_WORLD;
            // From a wisp now and then just hurt to a steady plume near death.
            let hurt = 1.0 - health / SMOKES_BELOW;
            let every = DAMAGE_SMOKE_EVERY[0] + (DAMAGE_SMOKE_EVERY[1] - DAMAGE_SMOKE_EVERY[0]) * hurt;
            let last = clocks.binary_search_by_key(&unit.id, |clock| clock.0).ok().map(|index| clocks[index].1);
            // New, or out of sight for a while: start from a scattered moment, so that units hurt
            // together do not all puff at once.
            let mut next = last.filter(|last| time - last < 2.0 && *last <= time).map_or(time + every * noise(u64::from(unit.id.0) ^ 0x5d), |last| last + every);
            let mut sent = last.unwrap_or(time);
            while next <= time {
                let seed = (u64::from(unit.id.0) << 24) ^ (next / every) as u64;
                let angle = noise(seed ^ 0x31) * std::f64::consts::TAU;
                let reach = radius * 0.4 * noise(seed ^ 0x32);
                let spot = [at[0] + angle.cos() * reach, at[1] + angle.sin() * reach, at[2] + radius * 0.45];
                let size = (radius * (0.35 + 0.35 * hurt) * (0.8 + 0.4 * noise(seed ^ 0x33))) as f32;
                let (color, fade_to) = if health < BURNS_BELOW { (SMOKE_BLACK, SMOKE_DARK) } else { (SMOKE_DARK, SMOKE_PALE) };
                self.add(Puff { shape: Shape::Smoke, at: spot, rise: radius * 0.9 + 2.0, born: next, life: 1.6 + 1.4 * hurt, size, growth: 1.6, height_share: 1.0, color, fade_to, dense: false });
                if health < BURNS_BELOW {
                    let flame = [spot[0], spot[1], spot[2] - radius * 0.15];
                    self.add(Puff { shape: Shape::Fireball, at: flame, rise: radius * 0.6, born: next, life: 0.35, size: size * 0.55, growth: 0.4, height_share: 1.3, color: FIRE_HOT, fade_to: FIRE_COOL, dense: false });
                }
                sent = next;
                next += every;
            }
            next_clocks.push((unit.id, sent));
        });
        self.damage_puffs = next_clocks;
    }

    /// Smoke from a factory's stacks while it builds, and steam from power plants' cooling
    /// towers all the time (`Shape::vents`), so that a base looks at work. Each vent puffs on
    /// its own beat, from a moment scattered by the structure and the vent, so that needs no
    /// memory of each, and none from what is remembered out of sight or still going up.
    fn vent_smoke(&mut self, current: &SimSnapshot, looks: &[UnitLook], time: f64) {
        // Picked up afresh after a pause, or the first time, rather than making up for it.
        let since = self.vents_at.filter(|last| *last <= time && time - last < 0.5).unwrap_or(time);
        self.vents_at = Some(time);
        if since >= time {
            return;
        }
        for unit in &current.units {
            if !unit.is_structure || unit.remembered || unit.built_permille < 1000 {
                continue;
            }
            let Some(look) = looks.get(usize::from(unit.blueprint)) else { continue };
            // The Directorate's own models are sealed: its generators let off no steam.
            let shape = if unit.faction == super::instances::DIRECTORATE { look.shape.survey_shape() } else { look.shape };
            let vents = shape.vents();
            if vents.is_empty() {
                continue;
            }
            // Where `instances` draws the structure: a share of its footprint wide, standing on
            // the ground under its middle, and facing north.
            let footprint = f64::from(unit.radius) * RAW_TO_WORLD * 2.0;
            let width = footprint * f64::from(STRUCTURE_SHARE);
            let height = width * f64::from(look.height_share);
            let center = [f64::from(unit.x) * RAW_TO_WORLD, f64::from(unit.y) * RAW_TO_WORLD, f64::from(unit.z) * RAW_TO_WORLD + (height - footprint) * 0.5];
            for (index, vent) in vents.iter().enumerate() {
                if !vent.steam && !unit.working {
                    continue;
                }
                let every = if vent.steam { STEAM_EVERY } else { STACK_SMOKE_EVERY };
                let seed = (u64::from(unit.id.0) << 8) ^ index as u64;
                let offset = every * noise(seed ^ 0x7e);
                let first = ((since + offset) / every).floor() as i64 + 1;
                let last = ((time + offset) / every).floor() as i64;
                let mouth = (f64::from(vent.radius) * width).max(0.6);
                let top = [center[0] + f64::from(vent.at[0]) * width, center[1] + f64::from(vent.at[1]) * width, center[2] + f64::from(vent.at[2]) * height];
                for beat in first..=last {
                    let born = beat as f64 * every - offset;
                    let wobble = noise(seed ^ (beat as u64).wrapping_mul(0x9e37));
                    let size = (mouth * (1.6 + 0.5 * wobble)) as f32;
                    let puff = if vent.steam {
                        Puff { shape: Shape::Smoke, at: top, rise: mouth * 1.4 + 3.0, born, life: 2.2, size, growth: 1.8, height_share: 1.0, color: STEAM, fade_to: STEAM_OLD, dense: false }
                    } else {
                        Puff { shape: Shape::Smoke, at: top, rise: mouth * 2.0 + 4.0, born, life: 2.2, size: size * 1.3, growth: 2.2, height_share: 1.0, color: SMOKE_DARK, fade_to: SMOKE_PALE, dense: false }
                    };
                    self.add(puff);
                }
            }
        }
    }

    /// Lays smoke behind missiles and foam behind ships, as far as each has moved since the last
    /// frame. `water` is the height of the water, if the map has any.
    pub fn trail(&mut self, previous: &SimSnapshot, current: &SimSnapshot, alpha: f64, looks: &[UnitLook], water: Option<f64>, time: f64) {
        let mut ends = std::mem::take(&mut self.trail_ends);
        let mut next_ends = Vec::with_capacity(ends.len());
        ends.sort_unstable_by_key(|end| end.0);
        let mut lay = |effects: &mut Self, id: SimId, at: [f64; 3], spacing: f64, mut puff: Puff| {
            let last = ends.binary_search_by_key(&id, |end| end.0).ok().map_or(at, |index| ends[index].1);
            let distance = (at[0] - last[0]).hypot(at[1] - last[1]).hypot(at[2] - last[2]);
            let mut end = last;
            // Too far means it was out of view, or new: start afresh.
            if distance > spacing * 40.0 {
                end = at;
            } else {
                let steps = (distance / spacing) as usize;
                for step in 1..=steps {
                    let share = step as f64 * spacing / distance;
                    puff.at = std::array::from_fn(|axis| last[axis] + (at[axis] - last[axis]) * share);
                    effects.add(puff);
                    end = puff.at;
                }
            }
            next_ends.push((id, end));
        };
        let interpolate = |from: [i32; 3], to: [i32; 3]| -> [f64; 3] {
            std::array::from_fn(|axis| (f64::from(from[axis]) + (f64::from(to[axis]) - f64::from(from[axis])) * alpha) * RAW_TO_WORLD)
        };
        merge_by_id(&previous.projectiles, &current.projectiles, |projectile| projectile.id, |before, projectile| {
            let now = [projectile.x, projectile.y, projectile.z];
            let then = before.map_or(now, |before| [before.x, before.y, before.z]);
            let at = interpolate(then, now);
            // Its other trail, an exhaust or a shell's smoke, is kept apart from the first by id.
            let second = SimId(projectile.id.0 ^ EXHAUST_ID);
            match projectile.kind {
                ProjectileKind::TacticalMissile | ProjectileKind::StrategicMissile | ProjectileKind::Interceptor => {
                    // A strategic missile's flame is larger, so that it glows (2026-11-25), and an
                    // interceptor's trail is thick, so that it can be followed up to its missile.
                    let (size, length, flame) = match projectile.kind {
                        ProjectileKind::StrategicMissile => (7.0, 20.0, 7.0),
                        ProjectileKind::Interceptor => (6.0, 14.0, 4.0),
                        _ => (3.0, 9.0, 1.6),
                    };
                    let puff = Puff { shape: Shape::Smoke, at, rise: 1.5, born: time, life: 1.6, size, growth: 1.4, height_share: 1.0, color: TRAIL_FRESH, fade_to: TRAIL_OLD, dense: false };
                    lay(self, projectile.id, at, f64::from(size) * TRAIL_SPACING, puff);
                    // A flame at its tail, brief, the way it has come.
                    let way: [f64; 3] = std::array::from_fn(|axis| f64::from(now[axis] - then[axis]));
                    let distance = way[0].hypot(way[1]).hypot(way[2]);
                    if distance > 0.0 {
                        let tail: [f64; 3] = std::array::from_fn(|axis| at[axis] - way[axis] / distance * length * 0.5);
                        let fire = Puff { shape: Shape::Fireball, at: tail, rise: 0.0, born: time, life: 0.06, size: flame, growth: 0.0, height_share: 1.0, color: FIRE_HOT, fade_to: FIRE_COOL, dense: false };
                        lay(self, second, tail, f64::from(flame) * 0.8, fire);
                    }
                }
                ProjectileKind::Shell => match self.shot(projectile) {
                    // Artillery rounds and bombs leave a thin wisp of smoke, so that they can be followed.
                    style @ ShotStyle { look: ShotLook::Artillery | ShotLook::HeavyGun | ShotLook::Bomb, .. } => {
                        let size = 1.6 * style.scale;
                        let wisp = Puff { shape: Shape::Smoke, at, rise: 0.5, born: time, life: 0.45, size, growth: 1.0, height_share: 1.0, color: TRAIL_FRESH, fade_to: TRAIL_OLD, dense: false };
                        lay(self, second, at, f64::from(size) * 5.0, wisp);
                    }
                    // A torpedo under the water shows by bubbles on the surface over it.
                    ShotStyle { look: ShotLook::Torpedo, .. } => {
                        if let Some(water) = water.filter(|water| at[2] < *water) {
                            let surface = [at[0], at[1], water + 0.2];
                            let bubbles = Puff { shape: Shape::Wake, at: surface, rise: 0.0, born: time, life: 1.4, size: 1.4, growth: 1.2, height_share: 0.2, color: FOAM, fade_to: FOAM_OLD, dense: false };
                            lay(self, second, surface, 4.0, bubbles);
                        }
                    }
                    _ => {}
                },
                ProjectileKind::Discharge | ProjectileKind::Beam => {}
            }
        });
        // A downed aircraft trails fire, and black smoke behind it, as it falls.
        merge_by_id(&previous.wrecks, &current.wrecks, |wreck| wreck.id, |before, wreck| {
            if wreck.motion != WreckMotion::Falling {
                return;
            }
            let now = [wreck.x, wreck.y, wreck.z];
            let at = interpolate(before.map_or(now, |before| [before.x, before.y, before.z]), now);
            let size = (f64::from(wreck.radius) * RAW_TO_WORLD * 0.9) as f32;
            let smoke = Puff { shape: Shape::Smoke, at, rise: 2.0, born: time, life: 2.6, size, growth: 1.6, height_share: 1.0, color: SMOKE_DARK, fade_to: SMOKE_PALE, dense: false };
            lay(self, SimId(wreck.id.0 ^ WRECK_SMOKE_ID), at, f64::from(size) * 0.7, smoke);
            // Flames at the wreck itself, short-lived, so that what is burning still shows.
            let fire = Puff { shape: Shape::Fireball, at, rise: 0.0, born: time, life: 0.15, size: size * 0.5, growth: 0.3, height_share: 1.0, color: FIRE_BURNING, fade_to: FIRE_COOL, dense: false };
            lay(self, wreck.id, at, f64::from(size) * 0.35, fire);
        });
        // Aircraft turning hard draw vapour off their wingtips, and heavy bombers leave contrails.
        merge_by_id(&previous.units, &current.units, |unit| unit.id, |before, unit| {
            let Some(before) = before else { return };
            let Some(look) = looks.get(usize::from(unit.blueprint)).filter(|look| look.moves == Moves::Flies) else { return };
            let (dx, dy) = (f64::from(unit.x - before.x) * RAW_TO_WORLD, f64::from(unit.y - before.y) * RAW_TO_WORLD);
            let length = dx.hypot(dy);
            if length <= 0.0 {
                return;
            }
            let speed = length * crate::sim::blueprints::TICKS_PER_SECOND as f64;
            let center = interpolate([before.x, before.y, before.z], [unit.x, unit.y, unit.z]);
            let radius = f64::from(unit.radius) * RAW_TO_WORLD;
            let (forward, right) = ([dx / length, dy / length], [dy / length, -dx / length]);
            let turned = {
                let (a, b) = (before.facing.map(f64::from), unit.facing.map(f64::from));
                (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1])
            };
            if (speed * turned * crate::sim::blueprints::TICKS_PER_SECOND as f64).abs() > VAPOUR_PULL {
                for (side, id) in [-1.0, 1.0].into_iter().zip(WINGTIP_IDS) {
                    let tip = [center[0] + right[0] * radius * 0.9 * side, center[1] + right[1] * radius * 0.9 * side, center[2]];
                    let vapour = Puff { shape: Shape::Smoke, at: tip, rise: 0.0, born: time, life: 0.4, size: (radius * 0.08) as f32, growth: 1.5, height_share: 1.0, color: VAPOUR, fade_to: VAPOUR, dense: false };
                    lay(self, SimId(unit.id.0 ^ id), tip, radius * 0.05, vapour);
                }
            }
            if look.shape == Shape::StrategicBomber && speed > CONTRAIL_SPEED {
                for (side, id) in [-1.0, 1.0].into_iter().zip(CONTRAIL_IDS) {
                    let engine = [center[0] - forward[0] * radius * 0.6 + right[0] * radius * 0.35 * side, center[1] - forward[1] * radius * 0.6 + right[1] * radius * 0.35 * side, center[2]];
                    let contrail = Puff { shape: Shape::Smoke, at: engine, rise: 0.0, born: time, life: 4.0, size: (radius * 0.14) as f32, growth: 2.5, height_share: 1.0, color: VAPOUR, fade_to: TRAIL_OLD, dense: false };
                    lay(self, SimId(unit.id.0 ^ id), engine, radius * 0.2, contrail);
                }
            }
        });
        // A hovercraft blows dust off the ground behind its skirt, or spray off the water.
        merge_by_id(&previous.units, &current.units, |unit| unit.id, |before, unit| {
            let Some(before) = before else { return };
            if before.x == unit.x && before.y == unit.y || !looks.get(usize::from(unit.blueprint)).is_some_and(|look| look.moves == Moves::Hovers) {
                return;
            }
            let center = interpolate([before.x, before.y, before.z], [unit.x, unit.y, unit.z]);
            let radius = f64::from(unit.radius) * RAW_TO_WORLD;
            let (dx, dy) = (f64::from(unit.x - before.x), f64::from(unit.y - before.y));
            let length = dx.hypot(dy);
            let on_water = water.filter(|&water| center[2] - radius <= water + 2.0);
            let (shape, color, fade_to, height) = match on_water {
                Some(water) => (Shape::Wake, FOAM, FOAM_OLD, water + 0.4),
                None => (Shape::Smoke, DUST, DUST, center[2] - radius * 0.8),
            };
            for (side, id) in [-1.0, 1.0].into_iter().zip(HOVER_IDS) {
                let at = [center[0] - dx / length * radius * 0.8 + dy / length * radius * 0.6 * side, center[1] - dy / length * radius * 0.8 - dx / length * radius * 0.6 * side, height];
                let puff = Puff { shape, at, rise: 1.0, born: time, life: 0.9, size: (radius * 0.35) as f32, growth: 1.6, height_share: if on_water.is_some() { 0.2 } else { 0.7 }, color, fade_to, dense: false };
                lay(self, SimId(unit.id.0 ^ id), at, radius * 0.5, puff);
            }
        });
        // A submarine breaks the surface, or dives, in a burst of spray.
        if let Some(water) = water {
            let mut submerged = BTreeMap::new();
            merge_by_id(&previous.units, &current.units, |unit| unit.id, |before, unit| {
                if !looks.get(usize::from(unit.blueprint)).is_some_and(|look| look.moves == Moves::Dives) {
                    return;
                }
                let center = interpolate(before.map_or([unit.x, unit.y, unit.z], |before| [before.x, before.y, before.z]), [unit.x, unit.y, unit.z]);
                let radius = f64::from(unit.radius) * RAW_TO_WORLD;
                let under = center[2] + radius * 0.3 < water;
                if self.submerged.get(&unit.id).is_some_and(|&was| was != under) {
                    for index in 0..8 {
                        let angle = f64::from(index) * std::f64::consts::TAU / 8.0;
                        let at = [center[0] + angle.cos() * radius * 0.6, center[1] + angle.sin() * radius * 0.6, water + 0.5];
                        self.add(Puff { shape: Shape::Wake, at, rise: 4.0, born: time, life: 1.2, size: (radius * 0.45) as f32, growth: 1.8, height_share: 0.5, color: FOAM, fade_to: FOAM_OLD, dense: false });
                    }
                }
                submerged.insert(unit.id, under);
            });
            self.submerged = submerged;
        }
        if let Some(water) = water {
            merge_by_id(&previous.units, &current.units, |unit| unit.id, |before, unit| {
                let Some(before) = before else { return };
                if before.x == unit.x && before.y == unit.y || !looks.get(usize::from(unit.blueprint)).is_some_and(|look| look.shape.leaves_wake()) {
                    return;
                }
                let radius = f64::from(unit.radius) * RAW_TO_WORLD;
                let center = interpolate([before.x, before.y, before.z], [unit.x, unit.y, unit.z]);
                // Only on the surface: a submarine below leaves none.
                if center[2] - radius > water + 1.0 || center[2] < water {
                    return;
                }
                let (dx, dy) = (f64::from(unit.x - before.x), f64::from(unit.y - before.y));
                let length = dx.hypot(dy);
                // Churned water at the stern, brief; the wake behind it is laid flat on the
                // water (`lay_wakes`).
                let stern = [center[0] - dx / length * radius * 0.9, center[1] - dy / length * radius * 0.9, water + 0.3];
                let size = (radius * 0.7) as f32;
                let puff = Puff { shape: Shape::Wake, at: stern, rise: 0.0, born: time, life: 0.9, size: size * 0.8, growth: 1.4, height_share: 0.08, color: FOAM, fade_to: FOAM_OLD, dense: false };
                lay(self, unit.id, stern, radius * 2.0 * WAKE_SPACING, puff);
                // And spray thrown up at the bow, brief and small, kept apart from the wake.
                let bow = [center[0] + dx / length * radius * 0.85, center[1] + dy / length * radius * 0.85, water + 0.6];
                let spray = Puff { shape: Shape::Wake, at: bow, rise: 1.5, born: time, life: 0.7, size: size * 0.45, growth: 1.6, height_share: 0.3, color: FOAM, fade_to: FOAM, dense: false };
                lay(self, SimId(unit.id.0 ^ BOW_SPRAY_ID), bow, radius * BOW_SPRAY_SPACING, spray);
            });
        }
        self.trail_ends = next_ends;
        self.wreck_trails(previous, current, alpha, water, time);
        self.damage_smoke(previous, current, alpha, time);
        self.vent_smoke(current, looks, time);
        self.lay_tracks(previous, current, alpha, looks, water, time);
        if let Some(water) = water {
            self.lay_wakes(previous, current, alpha, looks, water, time);
        }
    }

    /// Lays stretches of wake behind ships on the surface, as far as each has moved since the
    /// last frame.
    fn lay_wakes(&mut self, previous: &SimSnapshot, current: &SimSnapshot, alpha: f64, looks: &[UnitLook], water: f64, time: f64) {
        let mut ends = std::mem::take(&mut self.wake_ends);
        ends.sort_unstable_by_key(|end| end.0);
        let mut next_ends = Vec::with_capacity(ends.len());
        merge_by_id(&previous.units, &current.units, |unit| unit.id, |before, unit| {
            let Some(before) = before else { return };
            if !looks.get(usize::from(unit.blueprint)).is_some_and(|look| look.shape.leaves_wake()) {
                return;
            }
            let radius = f64::from(unit.radius) * RAW_TO_WORLD;
            let at: [f64; 3] = std::array::from_fn(|axis| {
                let (from, to) = ([before.x, before.y, before.z][axis], [unit.x, unit.y, unit.z][axis]);
                (f64::from(from) + (f64::from(to) - f64::from(from)) * alpha) * RAW_TO_WORLD
            });
            // Only on the surface: a submarine below leaves none.
            if at[2] - radius > water + 1.0 || at[2] < water {
                return;
            }
            let width = radius * 1.4;
            let spacing = width * WAKE_STRETCH_SPACING;
            let found = ends.binary_search_by_key(&unit.id, |end| end.0).ok().map(|index| ends[index]);
            let last = found.map_or(at, |end| end.1);
            // How fast it is going, from where it was when last seen.
            let speed = found.filter(|end| time > end.2).map_or(0.0, |end| (at[0] - end.3[0]).hypot(at[1] - end.3[1]) / (time - end.2));
            let (dx, dy) = (at[0] - last[0], at[1] - last[1]);
            let distance = dx.hypot(dy);
            let mut end = last;
            if distance > spacing * 40.0 {
                // Out of view, or new: start afresh.
                end = at;
            } else if distance >= spacing {
                let heading = [(dx / distance) as f32, (dy / distance) as f32];
                for step in 1..=(distance / spacing) as usize {
                    let share = step as f64 * spacing / distance;
                    let spot = [last[0] + dx * share, last[1] + dy * share, water];
                    if self.wake_stretches.len() >= MAX_WAKES {
                        self.wake_stretches.pop_front();
                    }
                    // Born when the ship passed that spot, so that each stretch has spread a
                    // little more than the one ahead of it, and their edges line up.
                    let born = if speed > 0.0 { time - (distance - step as f64 * spacing) / speed } else { time };
                    self.wake_stretches.push_back(WakeStretch { at: spot, width: width as f32, length: (spacing * 1.8) as f32, heading, born, speed: speed as f32 });
                    end = spot;
                }
            }
            next_ends.push((unit.id, end, time, [at[0], at[1]]));
        });
        self.wake_ends = next_ends;
    }

    /// Lays track marks behind tracked vehicles on the ground, as far as each has moved since
    /// the last frame.
    fn lay_tracks(&mut self, previous: &SimSnapshot, current: &SimSnapshot, alpha: f64, looks: &[UnitLook], water: Option<f64>, time: f64) {
        let mut ends = std::mem::take(&mut self.track_ends);
        ends.sort_unstable_by_key(|end| end.0);
        let mut next_ends = Vec::with_capacity(ends.len());
        merge_by_id(&previous.units, &current.units, |unit| unit.id, |before, unit| {
            let Some(before) = before else { return };
            let look = looks.get(usize::from(unit.blueprint));
            let tracked = look.is_some_and(|look| look.base.is_some_and(Shape::leaves_tracks) || look.shape.leaves_tracks());
            // Heavy walkers leave footprints instead, a pair a stride, and kick up dust.
            let stomps = look.and_then(|look| look.base).filter(|legs| matches!(legs, Shape::HeavyWalkerLegs | Shape::CommanderLegs));
            if !(tracked || stomps.is_some()) || unit.built_permille < 1000 {
                return;
            }
            let at: [f64; 3] = std::array::from_fn(|axis| {
                let (from, to) = ([before.x, before.y, before.z][axis], [unit.x, unit.y, unit.z][axis]);
                (f64::from(from) + (f64::from(to) - f64::from(from)) * alpha) * RAW_TO_WORLD
            });
            if water.is_some_and(|water| at[2] < water) {
                return;
            }
            let width = f64::from(unit.radius) * RAW_TO_WORLD * 1.6;
            let size = look.map_or(0.0, |look| f64::from(look.size));
            let (spacing, length) = match stomps {
                Some(legs) => (size * f64::from(legs.stride_share()), size * 0.16),
                None => (width * TRACK_SPACING, width * TRACK_SPACING * 1.7),
            };
            let last = ends.binary_search_by_key(&unit.id, |end| end.0).ok().map_or(at, |index| ends[index].1);
            let (dx, dy) = (at[0] - last[0], at[1] - last[1]);
            let distance = dx.hypot(dy);
            let mut end = last;
            if distance > spacing * 40.0 {
                // Out of view, or new: start afresh.
                end = at;
            } else if distance >= spacing {
                let heading = [(dx / distance) as f32, (dy / distance) as f32];
                let steps = (distance / spacing) as usize;
                for step in 1..=steps {
                    let share = step as f64 * spacing / distance;
                    let spot: [f64; 3] = std::array::from_fn(|axis| last[axis] + (at[axis] - last[axis]) * share);
                    end = spot;
                    if stomps.is_some() {
                        self.add(Puff { shape: Shape::Smoke, at: [spot[0], spot[1], spot[2] - size * 0.4], rise: 2.0, born: time, life: 1.2, size: (size * 0.12) as f32, growth: 1.8, height_share: 0.6, color: DUST, fade_to: DUST, dense: false });
                    } else {
                        // Ground still freshly marked is left as it is.
                        let cell = ((spot[0] / TRACK_CELL).floor() as i64, (spot[1] / TRACK_CELL).floor() as i64);
                        if self.track_cells.get(&cell).is_some_and(|&born| (0.0..TRACK_LIFE - TRACK_FADE).contains(&(time - born))) {
                            continue;
                        }
                        self.track_cells.insert(cell, time);
                    }
                    if self.tracks.len() >= MAX_TRACKS {
                        self.tracks.pop_front();
                    }
                    // Each stretch reaches back over the one before, so that they join.
                    self.tracks.push_back(Track { at: spot, width: width as f32, length: length as f32, heading, born: time });
                }
            }
            next_ends.push((unit.id, end));
        });
        self.track_ends = next_ends;
    }

    /// Forgets puffs and scars that have gone, and draws the rest.
    pub fn build(&mut self, time: f64, eye: [f64; 3], out: &mut InstanceBatches) {
        // A clock that went backwards is a new game: start clean.
        self.puffs
            .retain(|puff| time - puff.born < puff.life && puff.born - time < 10.0);
        self.scars
            .retain(|scar| time - scar.born < SCAR_LIFE && scar.born - time < 10.0);
        self.tracks
            .retain(|track| time - track.born < TRACK_LIFE && track.born - time < 10.0);
        self.track_cells.retain(|_, born| time - *born < TRACK_LIFE && *born - time < 10.0);
        self.wake_stretches
            .retain(|wake| time - wake.born < WAKE_LIFE && wake.born - time < 10.0);
        self.beams
            .retain(|beam| time - beam.born < LASER_LIFE && beam.born - time < 10.0);
        self.flashes
            .retain(|flash| time - flash.born < flash.life && flash.born - time < 10.0);
        self.drifts
            .retain(|drift| time - drift.born < drift.life && drift.born - time < 10.0);
        self.debris
            .retain(|piece| time - piece.born < piece.life && piece.born - time < 10.0);
        for piece in &self.debris {
            let age = time - piece.born;
            if age < 0.0 {
                continue;
            }
            let (at, turned) = piece.at_age(age);
            let shrink = (((piece.life - age) / DEBRIS_FADE).min(1.0)) as f32;
            let size = piece.size.map(|side| side * shrink);
            let center = [at[0], at[1], at[2] + f64::from(size[2]) * 0.5];
            let mut part = painted(center, size, [0.0, 1.0], piece.color, piece.color, piece.color, 0.0, eye);
            super::instances::Tilt::about(center, piece.axis, turned).apply(&mut part, eye);
            out.push(Shape::Cube, part);
        }
        self.embers.retain(|ember| time - ember.born < ember.life);
        for ember in &self.embers {
            let age = time - ember.born;
            if age < 0.0 {
                continue;
            }
            let (at, velocity) = ember.at_age(age);
            let speed = velocity.iter().map(|axis| axis * axis).sum::<f64>().sqrt();
            let direction = velocity.map(|axis| (axis / speed.max(1e-6)) as f32);
            let t = (age / ember.life) as f32;
            let color: [f32; 3] = std::array::from_fn(|channel| EMBER_HOT[channel] + (EMBER_COOL[channel] - EMBER_HOT[channel]) * t);
            let length = ember.size + (speed * 0.035) as f32;
            let mut flare = super::instances::streak_instance(at, direction, length, ember.size, color, eye);
            flare.hull[3] = ((1.0 - t * t) * 255.0).round() as u8;
            out.push(Shape::Flare, flare);
        }
        for flash in &self.flashes {
            let age = (time - flash.born) / flash.life;
            if !(0.0..1.0).contains(&age) {
                continue;
            }
            // It bursts out full at once, and dies down.
            let share = (1.0 - age * age) as f32;
            let (length, width) = (flash.length * (0.7 + 0.3 * share), flash.width * share);
            let center = std::array::from_fn(|axis| {
                flash.at[axis] + f64::from(flash.direction[axis] * length * 0.5)
            });
            out.push(
                Shape::MuzzleFlash,
                super::instances::flash_instance(
                    center,
                    flash.direction,
                    length,
                    width,
                    flash.color,
                    eye,
                ),
            );
        }
        for drift in &self.drifts {
            let Some((at, size, color, opacity)) = drift.at_time(time) else {
                continue;
            };
            let seed = drift.at[0].to_bits()
                ^ drift.at[1].to_bits().rotate_left(21)
                ^ drift.born.to_bits().rotate_left(42);
            let angle = noise(seed) as f32 * std::f32::consts::TAU;
            let mut instance = painted(
                at,
                [size, size, size * 0.9],
                [angle.cos(), angle.sin()],
                color,
                color,
                color,
                0.0,
                eye,
            );
            instance.hull[3] = (opacity * 255.0).round().clamp(0.0, 255.0) as u8;
            out.push(Shape::Smoke, instance);
        }
        for beam in &self.beams {
            let age = ((time - beam.born) / LASER_LIFE).clamp(0.0, 1.0) as f32;
            // Not yet due: its snapshot is still ahead of what is drawn.
            if time < beam.born {
                continue;
            }
            let width = LASER_WIDTH * (1.0 - age * age);
            if let Some(rod) = super::links::stretched(beam.from, beam.to, width, width, beam.color, beam.color, eye) {
                out.push(Shape::Beam, rod);
            }
        }
        for track in &self.tracks {
            // The shader reads a scar's look from its color: tracks are its third kind.
            let look = [2.0, track.strength(time), 0.0];
            out.push(Shape::Scar, painted(track.at, [track.width, track.length, 1.0], track.heading, look, look, look, 0.0, eye));
        }
        for wake in &self.wake_stretches {
            // Drawn after the water, by the shader's fourth kind of scar: how strongly it
            // shows, and how far it has spread, from 0 when new to 1 at the end of its life.
            let age = (time - wake.born).max(0.0);
            let look = [3.0, wake.strength(time), (age / WAKE_LIFE) as f32];
            // Drawn wider by how much the wake spreads along its length, which the shader takes
            // back off towards the ship.
            let width = wake.width + (age * WAKE_SPREAD) as f32 * wake.speed + WAKE_SPREAD as f32 * wake.length * 0.5;
            out.push(Shape::Scar, painted(wake.at, [width, wake.length, 1.0], wake.heading, look, look, look, 0.0, eye));
        }
        for scar in &self.scars {
            let strength = scar.strength(time);
            if strength <= 0.0 {
                continue;
            }
            // The shader reads a scar's look from its color: crater or not, strength, and seed.
            let look = [if scar.crater { 1.0 } else { 0.0 }, strength, scar.seed];
            let angle = scar.seed * std::f32::consts::TAU;
            let width = scar.radius * 2.0;
            out.push(Shape::Scar, painted(scar.at, [width, width, 1.0], [angle.cos(), angle.sin()], look, look, look, 0.0, eye));
        }
        for puff in &self.puffs {
            let Some((at, size, color)) = puff.at_time(time) else { continue };
            if size <= 0.0 {
                continue;
            }
            // Each puff lies its own way, stretched and shaded a little differently from the next,
            // from a number that depends only on where and when it began.
            let seed = puff.at[0].to_bits() ^ puff.at[1].to_bits().rotate_left(21) ^ puff.born.to_bits().rotate_left(42);
            let vary = |index: u64| noise(seed ^ index.wrapping_mul(0x9e37_79b9)) as f32;
            let angle = vary(1) * std::f32::consts::TAU;
            let stretch = [0.75 + 0.5 * vary(2), 0.75 + 0.5 * vary(3), 0.65 + 0.45 * vary(4)];
            let shade = 0.88 + 0.24 * vary(5);
            let color = color.map(|channel| (channel * shade).min(1.0));
            let mut instance = painted(at, [size * stretch[0], size * stretch[1], size * puff.height_share * stretch[2]], [angle.cos(), angle.sin()], color, color, color, 0.0, eye);
            // Smoke is see-through, and thins as it ages. The shader reads how opaque it is from
            // the hull color's last byte.
            // Light is brightest as it starts, and dies away.
            if puff.shape == Shape::Flare {
                let age = ((time - puff.born) / puff.life) as f32;
                instance.hull[3] = ((1.0 - age * age) * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            if puff.shape == Shape::Smoke {
                let age = ((time - puff.born) / puff.life) as f32;
                let opacity = if puff.dense { DENSE_SMOKE_OPACITY * (1.0 - age.powi(4)) } else { SMOKE_OPACITY * (1.0 - age.powf(1.5)) };
                instance.hull[3] = (opacity * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            out.push(puff.shape, instance);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::components::Team;
    use crate::render::instances::UnitInstanceRaw;
    use crate::sim::world::{ProjectileView, WreckMotion, WreckView};

    fn snapshot(tick: u32) -> SimSnapshot {
        SimSnapshot { tick, ..SimSnapshot::default() }
    }

    fn shell(id: u32, kind: ProjectileKind) -> ProjectileView {
        ProjectileView { id: SimId(id), team: Team::Blue, x: 4096 * 100, y: 0, z: 4096 * 5, kind, source: SimId(1), from: None, splash: 0 }
    }

    fn unit(id: u32) -> UnitView {
        UnitView {
            id: SimId(id),
            team: Team::Red,
            x: 4096 * 50,
            y: 4096 * 50,
            z: 4096 * 3,
            radius: 4096 * 3,
            blueprint: u16::MAX, faction: Default::default(),
            health_permille: 100,
            built_permille: 1000,
            is_structure: false,
            facing: [0, 0],
            aim: [0, 0], extra_aims: [[0; 2]; 3], pitches: [0; 4],
            working: false,
            assembling: None,
            upgrade: None,
            remembered: false,
            ally: false,
            owner: None,
        }
    }

    fn count(effects: &mut Effects, time: f64, shape: Shape) -> usize {
        let mut out = InstanceBatches::default();
        effects.build(time, [0.0; 3], &mut out);
        out.shape(shape).len()
    }

    /// Puffs a unit at `health_permille` sends up over a few seconds, as smoke and as flame.
    fn damage_puffs(health_permille: u16) -> (usize, usize) {
        let mut effects = Effects::new();
        let mut state = snapshot(1);
        state.units.push(UnitView { health_permille, ..unit(9) });
        let (mut smoke, mut fire) = (0, 0);
        for step in 0..40 {
            let time = f64::from(step) * 0.1;
            effects.damage_smoke(&state, &state, 1.0, time);
            smoke = smoke.max(count(&mut effects, time, Shape::Smoke));
            fire = fire.max(count(&mut effects, time, Shape::Fireball));
        }
        (smoke, fire)
    }

    #[test]
    fn debris_flies_bounces_and_comes_to_rest_on_the_ground() {
        let piece = Debris { at: [0.0, 0.0, 12.0], velocity: [3.0, 0.0, 8.0], floor: 10.0, axis: [0.0, 0.0, 1.0], spin: 6.0, size: [1.0; 3], color: [0.0; 3], born: 0.0, life: 3.0 };
        let mut highest = 0.0_f64;
        for step in 0..300 {
            let (at, _) = piece.at_age(f64::from(step) * 0.01);
            assert!(at[2] >= piece.floor - 1e-9, "never under the ground: {at:?}");
            highest = highest.max(at[2]);
        }
        assert!(highest > 13.0, "it was flung up first: {highest}");
        let (rest, _) = piece.at_age(2.9);
        let (later, _) = piece.at_age(3.0);
        assert!((rest[2] - piece.floor).abs() < 1e-9 && rest == later, "and lies still at the end");
    }

    /// A power plant's cooling tower steams all the time; a factory's stacks smoke only while it
    /// builds; nothing comes from one still going up, nor from the Directorate's sealed models.
    #[test]
    fn cooling_towers_steam_and_factory_stacks_smoke_while_building() {
        use crate::sim::blueprints::BlueprintDb;
        let db = BlueprintDb::standard();
        let looks = crate::render::instances::unit_looks(&db);
        let puffs_of = |key: &str, working: bool, built_permille: u16, faction: crate::sim::blueprints::FactionId| {
            let mut effects = Effects::new();
            let mut state = snapshot(1);
            state.units.push(UnitView { blueprint: db.id(key).0, is_structure: true, working, built_permille, faction, ..unit(4) });
            for step in 0..30 {
                effects.vent_smoke(&state, &looks, f64::from(step) * 0.1);
            }
            count(&mut effects, 2.9, Shape::Smoke)
        };
        let puffs = |key: &str, working: bool, built_permille: u16| puffs_of(key, working, built_permille, Default::default());
        assert!(puffs("power_generator", false, 1000) > 0, "a generator steams");
        assert_eq!(puffs_of("power_generator", false, 1000, crate::render::instances::DIRECTORATE), 0, "a Directorate generator is sealed");
        assert_eq!(puffs("power_generator", false, 500), 0, "but not while it is built");
        assert_eq!(puffs("land_factory_t1", false, 1000), 0, "an idle factory sends up nothing");
        assert!(puffs("land_factory_t1", true, 1000) > 0, "a busy one smokes");
        assert_eq!(puffs("air_factory", true, 1000), 0, "and a structure with no stacks never does");
    }

    #[test]
    fn hurt_units_smoke_and_the_worst_hurt_burn() {
        assert_eq!(damage_puffs(1000), (0, 0), "a sound unit sends up nothing");
        assert_eq!(damage_puffs(700), (0, 0), "nor one only scratched");
        let (wisps, flames) = damage_puffs(500);
        assert!(wisps > 0 && flames == 0, "hurt: smoke but no fire ({wisps}, {flames})");
        let (plume, burning) = damage_puffs(100);
        assert!(plume > wisps && burning > 0, "near death: more smoke, and flames ({plume}, {burning})");
    }

    #[test]
    fn a_shield_contact_flashes_once_at_the_surface() {
        let mut before = snapshot(1);
        let shell = shell(5, ProjectileKind::Shell);
        before.projectiles.push(shell);
        let mut after = snapshot(2);
        let point = [shell.x + 55 * 4096, shell.y, shell.z];
        after.shield_impacts.push(crate::sim::world::ShieldImpactView {
            projectile: shell.id,
            team: Team::Blue,
            dome_team: Team::Red,
            point,
            center: [0; 3],
            splash: 0,
        });

        let mut effects = Effects::new();
        for _ in 0..2 {
            effects.note_events(&before, &after, 0.1, &|_, _| 5.0, None, &[]);
        }
        assert_eq!(effects.flashes.len(), 1);
        assert_eq!(effects.flashes[0].at, [155.0, 0.0, 5.0]);
        let flash = 0.2 + strike_offset(shell.id);
        assert_eq!(count(&mut effects, 0.15, Shape::MuzzleFlash), 0);
        assert_eq!(count(&mut effects, flash + 0.01, Shape::MuzzleFlash), 1);
        assert_eq!(count(&mut effects, flash + 0.01, Shape::Fireball), 0);
        assert!(effects.scars.is_empty());
        assert_eq!(count(&mut effects, flash + 0.31, Shape::MuzzleFlash), 0);
    }

    /// A shell's last position is a tick's flight short of what it hits: its burst used to be
    /// drawn there, so that every shell looked to land short. It bursts where the simulation says
    /// it struck, as the shell, drawn flying on, gets there.
    #[test]
    fn a_shell_bursts_where_it_struck_when_it_gets_there() {
        let mut before = snapshot(1);
        before.projectiles = vec![shell(5, ProjectileKind::Shell)];
        let mut after = snapshot(2);
        let mut struck = shell(5, ProjectileKind::Shell);
        struck.x += 4096 * 55;
        after.landed = vec![struck];
        let mut effects = Effects::new();
        // At tick 1's time, the shell is still on its way to tick 2.
        effects.note_events(&before, &after, 0.1, &|_, _| 0.0, None, &[]);
        assert_eq!(count(&mut effects, 0.15, Shape::Fireball), 0, "not before it gets there");
        let mut out = InstanceBatches::default();
        effects.build(0.21 + strike_offset(struck.id), [0.0; 3], &mut out);
        let fireballs = out.shape(Shape::Fireball);
        assert_eq!(fireballs.len(), 1);
        assert_eq!(fireballs[0].model_matrix[3][0], 155.0, "where it struck, not 55 short");
        let mut drawn = InstanceBatches::default();
        crate::render::instances::build_projectile_instances(
            &before.projectiles,
            &after.projectiles,
            &after.landed,
            0.5,
            [0.0; 3],
            &|projectile| effects.shot(projectile),
            &|_| None,
            None,
            &mut drawn,
        );
        let shells = drawn.shape(Shape::Shell);
        assert_eq!(shells.len(), 1, "drawn on its way to where it struck");
        assert!((shells[0].model_matrix[3][0] - 127.5).abs() < 0.01, "halfway there");
    }

    /// Shells from several guns that strike in the same tick burst one after another within
    /// that tick, not all at once in one stacked explosion: each at its own moment, from its id,
    /// none later than the next tick.
    #[test]
    fn shells_striking_in_the_same_tick_burst_at_their_own_moments_within_it() {
        let ids = 10..30;
        let mut before = snapshot(1);
        before.projectiles = ids.clone().map(|id| shell(id, ProjectileKind::Shell)).collect();
        let mut after = snapshot(2);
        after.landed = ids.clone().map(|id| ProjectileView { x: 4096 * 102, ..shell(id, ProjectileKind::Shell) }).collect();
        let mut effects = Effects::new();
        effects.note_events(&before, &after, 0.1, &|_, _| 0.0, None, &[]);
        let tick = 1.0 / crate::sim::blueprints::TICKS_PER_SECOND as f64;
        let mut moments: Vec<f64> = effects.puffs.iter().filter(|puff| puff.shape == Shape::Fireball).map(|puff| puff.born).collect();
        moments.sort_by(f64::total_cmp);
        moments.dedup();
        assert_eq!(moments.len(), ids.len(), "every shell at its own moment: {moments:?}");
        assert!(moments.iter().all(|&moment| (0.2..0.2 + tick).contains(&moment)), "all within the tick: {moments:?}");
        assert!(moments[moments.len() - 1] - moments[0] > tick * 0.5, "spread over it: {moments:?}");
        // Seen frame by frame, no more than a few go off together.
        let most = (0..20).map(|frame| 0.2 + tick * f64::from(frame) / 20.0).map(|time| moments.iter().filter(|&&moment| (time..time + tick / 20.0).contains(&moment)).count()).max();
        assert!(most.unwrap() <= 4, "{moments:?}");
    }

    #[test]
    fn a_shell_that_hits_bursts_into_fire_once() {
        let mut before = snapshot(1);
        before.projectiles = vec![shell(5, ProjectileKind::Shell)];
        let after = snapshot(2);
        let mut effects = Effects::new();
        effects.note_events(&before, &after, 0.0, &|_, _| 0.0, None, &[]);
        effects.note_events(&before, &after, 0.01, &|_, _| 0.0, None, &[]);
        assert_eq!(count(&mut effects, 0.11, Shape::Fireball), 1, "one hit, however many frames show it");
        assert_eq!(count(&mut effects, 5.0, Shape::Fireball), 0, "and it burns out");
        assert!(effects.is_empty());
    }

    /// A gun's shell that strikes an enemy unit throws sparks off it; one that lands clear of
    /// any unit, or by a friendly one, throws none.
    #[test]
    fn a_shell_striking_armor_throws_sparks() {
        let sparks = |team: Option<Team>| {
            let mut before = snapshot(1);
            before.projectiles = vec![shell(5, ProjectileKind::Shell)];
            let mut after = snapshot(2);
            after.landed = vec![ProjectileView { x: 4096 * 102, ..shell(5, ProjectileKind::Shell) }];
            if let Some(team) = team {
                after.units = vec![UnitView { team, x: 4096 * 103, y: 0, z: 4096 * 4, ..unit(9) }];
            }
            let mut effects = Effects::new();
            effects.note_events(&before, &after, 0.0, &|_, _| 0.0, None, &[]);
            // It bursts when the snapshot it landed in is due.
            let due = 2.0 / crate::sim::blueprints::TICKS_PER_SECOND as f64;
            count(&mut effects, due + strike_offset(SimId(5)) + 0.05, Shape::MuzzleFlash)
        };
        assert!(sparks(Some(Team::Red)) > 0, "sparks off an enemy's armor");
        assert_eq!(sparks(None), 0, "none off bare ground");
        assert_eq!(sparks(Some(Team::Blue)), 0, "nor by a friendly unit");
    }

    /// An explosion flashes, glows while its fire burns, and throws embers that arc up and fall
    /// as they cool, all gone soon after.
    #[test]
    fn an_explosion_flashes_glows_and_throws_embers() {
        let mut effects = Effects::new();
        effects.explode([0.0, 0.0, 10.0], 12.0, 0.0, 7);
        assert!(count(&mut effects, 0.05, Shape::Flare) > 2, "a flash, a glow and embers");
        let ember = *effects.embers.front().expect("embers thrown");
        let (up, _) = ember.at_age(0.05);
        let (_, falling) = ember.at_age(5.0);
        assert!(up[2] > 10.0 && falling[2] < 0.0, "flung up, then falling");
        assert_eq!(count(&mut effects, 6.0, Shape::Flare), 0, "and all gone");
        assert!(effects.embers.is_empty());
    }

    #[test]
    fn a_blast_is_as_wide_as_the_damage_it_does() {
        let mut before = snapshot(1);
        let mut bomb = shell(5, ProjectileKind::Shell);
        bomb.splash = 4096 * 12;
        bomb.z = 4096;
        before.projectiles = vec![bomb];
        let mut effects = Effects::new();
        effects.note_events(&before, &snapshot(2), 0.0, &|_, _| 0.0, None, &[]);
        let width = widest_fireball(&mut effects);
        assert!(width >= 20.0, "a blast reaching 12 is about 24 across, not {width}");
        let crater = scars(&mut effects, 1.0)[0];
        assert!(crater.model_matrix[0][0].hypot(crater.model_matrix[0][1]) >= 24.0, "and leaves a crater as wide");
    }

    /// How wide a blast's fire gets at its widest, across the ground, all its lobes together,
    /// with `effects` holding one blast.
    fn widest_fireball(effects: &mut Effects) -> f32 {
        (0..400)
            .map(|step| {
                let mut out = InstanceBatches::default();
                effects.build(f64::from(step) * 0.005, [0.0; 3], &mut out);
                let mut low = [f32::MAX; 2];
                let mut high = [f32::MIN; 2];
                for fireball in out.shape(Shape::Fireball) {
                    let across = |row: usize| fireball.model_matrix[row][0].hypot(fireball.model_matrix[row][1]);
                    let half = (across(0) + across(1)) / 4.0;
                    for axis in 0..2 {
                        low[axis] = low[axis].min(fireball.model_matrix[3][axis] - half);
                        high[axis] = high[axis].max(fireball.model_matrix[3][axis] + half);
                    }
                }
                (0..2).map(|axis| high[axis] - low[axis]).fold(0.0, f32::max)
            })
            .fold(0.0, f32::max)
    }

    /// Every blast, of every weapon of every unit and of every unit that blows up as it is
    /// destroyed, swells to about as wide as the damage it does, and no wider.
    #[test]
    fn every_explosion_is_as_wide_as_its_blast() {
        let db = crate::sim::blueprints::BlueprintDb::standard();
        let mut checked = 0;
        for def in db.iter() {
            let splashes = def.weapon.iter().chain(&def.extra_weapons).map(|weapon| (weapon.splash_radius, false));
            let discharge = def.discharge.iter().map(|discharge| (discharge.splash_radius, false));
            let death = def.death_explosion.iter().map(|blast| (blast.radius, true));
            for (radius, dies) in splashes.chain(discharge).chain(death).filter(|(radius, _)| *radius > crate::math::fp::Fp::ZERO) {
                let mut effects = Effects::new();
                let before = snapshot(1);
                let mut after = snapshot(2);
                if dies {
                    after.blasts = vec![crate::sim::world::BlastView { team: Team::Red, x: 0, y: 0, radius: radius.to_bits() }];
                    effects.note_events(&before, &after, 0.0, &|_, _| 0.0, None, &[]);
                } else {
                    let mut before = before;
                    let mut bomb = shell(5, ProjectileKind::Shell);
                    bomb.splash = radius.to_bits();
                    before.projectiles = vec![bomb];
                    effects.note_events(&before, &after, 0.0, &|_, _| 0.0, None, &[]);
                }
                let across = radius.to_num::<f32>() * 2.0;
                let width = widest_fireball(&mut effects);
                assert!(width >= across * 0.7 && width <= across.max(2.5) * 1.3, "{}: a blast reaching {} swells to {width} across, not about {across}", def.key, radius.to_num::<f32>());
                checked += 1;
            }
        }
        assert!(checked > 20, "only {checked} blasts");
    }

    #[test]
    fn a_unit_that_dies_explodes_but_one_out_of_sight_does_not() {
        let mut before = snapshot(1);
        before.units = vec![unit(1), unit(2)];
        let mut after = snapshot(2);
        // Unit 1 left a wreck where it stood. Unit 2 only went out of sight.
        after.wrecks = vec![WreckView { id: SimId(9), x: 4096 * 50, y: 4096 * 50, z: 0, radius: 4096 * 3, mass: 1, energy: 0, kind: WreckKind::Debris, motion: WreckMotion::Still }];
        before.units[1].x = 4096 * 900;
        let mut effects = Effects::new();
        effects.note_events(&before, &after, 0.0, &|_, _| 0.0, None, &[]);
        let mut out = InstanceBatches::default();
        effects.build(0.1, [0.0; 3], &mut out);
        let fire = out.shape(Shape::Fireball);
        assert!(!fire.is_empty(), "the unit that died blows up");
        assert!(fire.iter().all(|fireball| (fireball.model_matrix[3][0] - 50.0).abs() < 20.0), "where it died, and nowhere near the other");
    }

    /// A wreck seen being made remembers the unit it was and which way it faced, until the
    /// wreck is gone; one that only appears is not known.
    #[test]
    fn a_wreck_remembers_what_it_was_until_it_is_gone() {
        let mut before = snapshot(1);
        before.units = vec![unit(1)];
        before.units[0].blueprint = 7;
        before.units[0].facing = [4096, 0];
        let wreck = WreckView { id: SimId(9), x: 4096 * 50, y: 4096 * 50, z: 0, radius: 4096 * 3, mass: 1, energy: 0, kind: WreckKind::Debris, motion: WreckMotion::Still };
        let stranger = WreckView { id: SimId(10), x: 4096 * 900, ..wreck };
        let mut after = snapshot(2);
        after.wrecks = vec![wreck, stranger];
        let mut effects = Effects::new();
        effects.note_events(&before, &after, 0.0, &|_, _| 0.0, None, &[]);
        assert_eq!(effects.wreck_origin(SimId(9)), Some((7, [1.0, 0.0])));
        assert_eq!(effects.wreck_origin(SimId(10)), None, "no unit died there");
        let mut later = snapshot(3);
        later.wrecks = vec![stranger];
        effects.note_events(&after, &later, 1.0, &|_, _| 0.0, None, &[]);
        assert_eq!(effects.wreck_origin(SimId(9)), None, "reclaimed");
    }

    fn scars(effects: &mut Effects, time: f64) -> Vec<UnitInstanceRaw> {
        let mut out = InstanceBatches::default();
        effects.build(time, [0.0; 3], &mut out);
        out.shape(Shape::Scar).to_vec()
    }

    #[test]
    fn shells_that_land_leave_craters_that_fade_but_bursts_overhead_do_not() {
        let mut before = snapshot(1);
        let mut high = shell(6, ProjectileKind::Shell);
        high.z = 4096 * 40;
        before.projectiles = vec![shell(5, ProjectileKind::Shell), high];
        let after = snapshot(2);
        let mut effects = Effects::new();
        effects.note_events(&before, &after, 0.0, &|_, _| 3.0, None, &[]);
        let marks = scars(&mut effects, 1.0);
        assert_eq!(marks.len(), 1, "only the shell near the ground marks it");
        assert_eq!(marks[0].color[0], 1.0, "a crater");
        assert_eq!(marks[0].model_matrix[3][2], 3.0, "lying on the ground");
        assert!(scars(&mut effects, SCAR_LIFE - SCAR_FADE * 0.5)[0].color[1] < 0.6, "fading");
        assert!(scars(&mut effects, SCAR_LIFE + 1.0).is_empty(), "gone");
    }

    #[test]
    fn shells_landing_on_a_crater_freshen_it_instead_of_stacking() {
        let mut before = snapshot(1);
        let mut beside = shell(6, ProjectileKind::Shell);
        beside.x += 4096;
        before.projectiles = vec![shell(5, ProjectileKind::Shell), beside];
        let mut effects = Effects::new();
        effects.note_events(&before, &snapshot(2), 0.0, &|_, _| 3.0, None, &[]);
        assert_eq!(scars(&mut effects, 1.0).len(), 1);
    }

    #[test]
    fn nothing_is_marked_under_water() {
        let mut before = snapshot(1);
        before.projectiles = vec![shell(5, ProjectileKind::Shell)];
        let mut effects = Effects::new();
        effects.note_events(&before, &snapshot(2), 0.0, &|_, _| -10.0, Some(0.0), &[]);
        assert!(scars(&mut effects, 1.0).is_empty());
    }

    #[test]
    fn missiles_leave_smoke_behind_them() {
        let mut before = snapshot(1);
        before.projectiles = vec![shell(5, ProjectileKind::TacticalMissile)];
        let mut after = snapshot(2);
        let mut moved = shell(5, ProjectileKind::TacticalMissile);
        moved.x += 4096 * 30;
        after.projectiles = vec![moved];
        let mut effects = Effects::new();
        effects.trail(&before, &after, 0.0, &[], None, 0.0);
        effects.trail(&before, &after, 1.0, &[], None, 0.1);
        // 30 units at a puff every 1.8.
        assert_eq!(count(&mut effects, 0.1, Shape::Smoke), 16);
    }

    /// A tracked vehicle on the move leaves marks behind it that fade; one standing still, or
    /// a walker, leaves none.
    #[test]
    fn tracked_vehicles_leave_marks_that_fade() {
        use crate::sim::blueprints::BlueprintDb;
        let db = BlueprintDb::standard();
        let looks = crate::render::instances::unit_looks(&db);
        let marks = |key: &str, moves: i32| {
            let mut effects = Effects::new();
            let mut start = unit(1);
            start.blueprint = db.id(key).0;
            let mut before = snapshot(1);
            before.units = vec![start];
            let mut after = snapshot(2);
            let mut moved = start;
            moved.x += 4096 * moves;
            after.units = vec![moved];
            effects.trail(&before, &before, 0.0, &looks, None, 0.0);
            effects.trail(&before, &after, 1.0, &looks, None, 0.1);
            let scars = |effects: &mut Effects, time: f64| {
                let mut out = InstanceBatches::default();
                effects.build(time, [0.0; 3], &mut out);
                out.shape(Shape::Scar).iter().filter(|instance| instance.color[0] > 1.5).map(|instance| instance.color[1]).collect::<Vec<f32>>()
            };
            (scars(&mut effects, 0.2), scars(&mut effects, TRACK_LIFE - TRACK_FADE * 0.5), scars(&mut effects, TRACK_LIFE + 1.0))
        };
        let (fresh, fading, gone) = marks("t2_heavy_tank", 30);
        assert!(fresh.len() >= 2 && fresh.iter().all(|strength| *strength > 0.99), "fresh marks behind a tank: {fresh:?}");
        assert!(fading.iter().all(|strength| *strength < 0.6), "fading: {fading:?}");
        assert!(gone.is_empty(), "gone");
        assert!(marks("t2_heavy_tank", 0).0.is_empty(), "a tank standing still leaves none");
        assert!(marks("t1_light_walker", 30).0.is_empty(), "a walker leaves none");
    }

    /// A ship under way on the surface leaves a wake behind it on the water that spreads and
    /// fades; a ship on land (no water) or a submarine below leaves none.
    #[test]
    fn ships_on_the_surface_leave_a_spreading_wake_that_fades() {
        use crate::sim::blueprints::BlueprintDb;
        let db = BlueprintDb::standard();
        let looks = crate::render::instances::unit_looks(&db);
        let wakes = |water: Option<f64>, depth: i32| {
            let mut effects = Effects::new();
            let mut start = unit(1);
            start.blueprint = db.id("t1_frigate").0;
            start.z = 4096 * depth;
            let mut before = snapshot(1);
            before.units = vec![start];
            let mut after = snapshot(2);
            let mut moved = start;
            moved.x += 4096 * 30;
            after.units = vec![moved];
            effects.trail(&before, &before, 0.0, &looks, water, 0.0);
            effects.trail(&before, &after, 1.0, &looks, water, 0.1);
            let stretches = |effects: &mut Effects, time: f64| {
                let mut out = InstanceBatches::default();
                effects.build(time, [0.0; 3], &mut out);
                out.shape(Shape::Scar).iter().filter(|instance| instance.color[0] > 2.5).map(|instance| (instance.color[1], instance.model_matrix[0][0].hypot(instance.model_matrix[0][1]))).collect::<Vec<(f32, f32)>>()
            };
            (stretches(&mut effects, 0.2), stretches(&mut effects, WAKE_LIFE - WAKE_FADE * 0.5), stretches(&mut effects, WAKE_LIFE + 1.0))
        };
        let (fresh, fading, gone) = wakes(Some(3.0), 3);
        assert!(fresh.len() >= 2 && fresh.iter().all(|(strength, _)| *strength > 0.99), "a fresh wake behind a frigate: {fresh:?}");
        assert!(fading.iter().all(|(strength, _)| *strength < 0.6), "fading: {fading:?}");
        assert!(fading[0].1 > fresh[0].1 * 2.0, "it spreads: {} then {}", fresh[0].1, fading[0].1);
        assert!(gone.is_empty(), "gone");
        assert!(wakes(None, 3).0.is_empty(), "no water, no wake");
        assert!(wakes(Some(3.0), -20).0.is_empty(), "deep under the water, no wake");
    }

    #[test]
    fn the_shaders_spread_wakes_as_the_effects_do() {
        assert!(include_str!("shaders.wgsl").contains(&format!("const WAKE_SPREAD: f32 = {WAKE_SPREAD:?};")));
    }

    /// Lands a shell fired by a unit of `key`, as the weapon fires it, onto ground at height 0 or,
    /// with `water`, into the water at that height over a sea floor under it.
    fn land(key: &str, water: Option<f64>) -> Effects {
        let db = crate::sim::blueprints::BlueprintDb::standard();
        let looks = crate::render::instances::unit_looks(&db);
        let mut gun = unit(1);
        gun.blueprint = db.id(key).0;
        let weapon = db.get(db.id(key)).weapon.expect("it has a weapon");
        let mut round = shell(5, ProjectileKind::Shell);
        round.splash = weapon.splash_radius.to_bits();
        round.z = 4096;
        let mut before = snapshot(1);
        before.units = vec![gun];
        before.projectiles = vec![round];
        let mut after = snapshot(2);
        after.units = vec![gun];
        let floor = if water.is_some() { -20.0 } else { 0.0 };
        let mut effects = Effects::new();
        // The shell is first seen, then lands.
        effects.note_events(&snapshot(0), &before, 0.0, &|_, _| floor, water, &looks);
        effects.note_events(&before, &after, 0.1, &|_, _| floor, water, &looks);
        effects
    }

    /// A battleship's round is an artillery round with less of a bang: as wide as its own, smaller
    /// blast, with fewer puffs than a T2 artillery shell's and no earth thrown up. T3 artillery
    /// throws up more than T2 does, with a ring of dust.
    #[test]
    fn a_battleships_round_lands_with_less_of_a_bang_than_artillery() {
        let (mut battleship, mut artillery, siege) = (land("t3_battleship", None), land("t2_artillery", None), land("t3_artillery", None));
        assert!(battleship.len() < artillery.len(), "{} puffs from a battleship, {} from T2 artillery", battleship.len(), artillery.len());
        assert!(siege.len() > artillery.len(), "{} puffs from T3 artillery, {} from T2", siege.len(), artillery.len());
        let (battleship_width, artillery_width) = (widest_fireball(&mut battleship), widest_fireball(&mut artillery));
        assert!((battleship_width - 30.0).abs() < 30.0 * 0.3, "a battleship's blast reaches 15: {battleship_width} across");
        assert!(artillery_width > battleship_width, "T2 artillery's blast reaches 30: {artillery_width} across");
        assert_eq!(count(&mut battleship, 0.15, Shape::Wake), 0, "no ring");
        assert_eq!(count(&mut land("t3_artillery", None), 0.15, Shape::Wake), 1, "T3 artillery's ring of dust");
    }

    /// Flak bursts in the air into black smoke, and leaves no crater; a torpedo throws up a column
    /// of water and leaves none either; a shell on the water throws up spray, not earth.
    #[test]
    fn flak_bursts_black_torpedoes_and_shells_on_the_water_throw_up_spray() {
        let mut flak = land("t2_flak", None);
        assert!(scars(&mut flak, 1.0).is_empty(), "no crater from flak");
        let mut out = InstanceBatches::default();
        flak.build(0.3, [0.0; 3], &mut out);
        assert!(out.shape(Shape::Smoke).iter().any(|puff| puff.color[0] < 0.2), "black smoke");
        let mut torpedo = land("t1_torpedo_launcher", Some(5.0));
        assert!(scars(&mut torpedo, 1.0).is_empty(), "no crater from a torpedo");
        let spray = |effects: &mut Effects| {
            let mut out = InstanceBatches::default();
            effects.build(0.3, [0.0; 3], &mut out);
            out.shape(Shape::Smoke).iter().map(|puff| puff.color[2]).collect::<Vec<f32>>()
        };
        assert!(spray(&mut torpedo).iter().any(|blue| *blue > 0.8), "a white column of water");
        let wet = spray(&mut land("t2_artillery", Some(5.0)));
        assert!(wet.iter().any(|blue| *blue > 0.8) && wet.iter().all(|blue| *blue > 0.3), "spray, not earth: {wet:?}");
        let dry = spray(&mut land("t2_artillery", None));
        assert!(dry.iter().any(|blue| *blue < 0.3), "earth on the ground: {dry:?}");
    }

    /// A nuclear blast is a mushroom cloud: far more puffs than a tactical missile's, a stem and
    /// cap still standing after eight seconds, long after the missile's smoke is gone.
    #[test]
    fn a_nuke_lands_as_a_mushroom_cloud() {
        let blast = |kind: ProjectileKind| {
            let mut before = snapshot(1);
            before.projectiles = vec![shell(5, kind)];
            let mut effects = Effects::new();
            effects.note_events(&before, &snapshot(2), 0.0, &|_, _| 0.0, None, &[]);
            effects
        };
        let (mut nuke, mut tactical) = (blast(ProjectileKind::StrategicMissile), blast(ProjectileKind::TacticalMissile));
        assert!(nuke.len() >= tactical.len() * 2, "{} puffs from a nuke, {} from a tactical missile", nuke.len(), tactical.len());
        assert!(count(&mut nuke, 8.0, Shape::Smoke) >= 8, "the cloud still stands");
        assert_eq!(count(&mut tactical, 8.0, Shape::Smoke), 0, "the missile's smoke is long gone");
    }

    /// A missile's tail burns as it flies, and an artillery round leaves a wisp of smoke.
    #[test]
    fn missiles_burn_at_the_tail_and_artillery_rounds_leave_a_wisp() {
        let mut before = snapshot(1);
        before.projectiles = vec![shell(5, ProjectileKind::TacticalMissile)];
        let mut after = snapshot(2);
        let mut moved = shell(5, ProjectileKind::TacticalMissile);
        moved.x += 4096 * 30;
        after.projectiles = vec![moved];
        let mut effects = Effects::new();
        effects.trail(&before, &after, 0.0, &[], None, 0.0);
        effects.trail(&before, &after, 1.0, &[], None, 0.05);
        assert!(count(&mut effects, 0.05, Shape::Fireball) > 0, "a flame at its tail");
        let mut effects = land("t2_artillery", None);
        effects.shots = vec![(SimId(7), ShotStyle { look: ShotLook::Artillery, scale: 1.0, survey: false })];
        let (mut before, mut after) = (snapshot(1), snapshot(2));
        before.projectiles = vec![shell(7, ProjectileKind::Shell)];
        let mut moved = shell(7, ProjectileKind::Shell);
        moved.x += 4096 * 60;
        after.projectiles = vec![moved];
        let smoke = count(&mut effects, 0.2, Shape::Smoke);
        effects.trail(&before, &after, 0.0, &[], None, 0.2);
        effects.trail(&before, &after, 1.0, &[], None, 0.25);
        assert!(count(&mut effects, 0.25, Shape::Smoke) > smoke, "a wisp behind the round");
    }

    #[test]
    fn puffs_grow_then_shrink_away() {
        let puff = Puff { shape: Shape::Smoke, at: [0.0; 3], rise: 1.0, born: 0.0, life: 1.0, size: 2.0, growth: 1.0, height_share: 1.0, color: SMOKE_DARK, fade_to: SMOKE_PALE, dense: false };
        let size = |time: f64| puff.at_time(time).map(|(_, size, _)| size);
        assert!(size(0.5).expect("alive") > size(0.0).expect("alive"));
        assert!(size(0.99).expect("alive") < size(0.5).expect("alive"));
        assert_eq!(size(1.0), None);
        assert_eq!(puff.at_time(0.5).expect("alive").0[2], 0.5, "it rises");
    }

    /// A Directorate gun fires clean: a blue-white flash rather than a white-hot one, and less
    /// smoke than a Garrison gun's; and its round strikes in a blue-white pop of light.
    #[test]
    fn a_directorate_gun_flashes_blue_white_and_its_rounds_pop() {
        let fire = |survey: bool| {
            let mut effects = Effects::new();
            let shot = launch(ProjectileKind::Shell, 4096 * 3);
            effects.shots.push((shot.projectile.id, ShotStyle { look: ShotLook::Cannon, scale: 1.0, survey }));
            effects.muzzle(&[shot], 1.0, None);
            let mut out = InstanceBatches::default();
            effects.build(1.0, [0.0; 3], &mut out);
            let flash = out.shape(Shape::MuzzleFlash).first().copied().expect("a flash as it fires");
            let smoke: f32 = effects.drifts.iter().map(|drift| drift.opacity * drift.size).sum();
            (flash.hull, smoke)
        };
        let (garrison, garrison_smoke) = fire(false);
        let (survey, survey_smoke) = fire(true);
        assert!(survey[2] > survey[0] && garrison[0] > garrison[2], "blue-white against white-hot: {survey:?} {garrison:?}");
        assert!(survey_smoke < garrison_smoke * 0.5, "far less smoke: {survey_smoke} against {garrison_smoke}");
        let pops = |survey: bool| {
            let mut effects = Effects::new();
            effects.burst([0.0, 0.0, 5.0], ShotStyle { look: ShotLook::Tracer, scale: 1.0, survey }, 3.0, false, 1.0, 7);
            let mut out = InstanceBatches::default();
            effects.build(1.02, [0.0; 3], &mut out);
            out.shape(Shape::Fireball).iter().map(|puff| puff.hull).collect::<Vec<_>>()
        };
        assert!(pops(true).iter().all(|color| color[2] >= color[0]), "a Directorate round strikes blue-white");
        assert!(pops(false).iter().any(|color| color[0] > color[2]), "a Garrison round strikes in fire");
    }

    fn launch(kind: ProjectileKind, splash: i32) -> Launch {
        let projectile = ProjectileView {
            splash,
            from: Some([0, 0, 0]),
            ..shell(5, kind)
        };
        Launch {
            projectile,
            at: [10.0, 0.0, 5.0],
            direction: [1.0, 0.0, 0.0],
            bore: 0.5,
            blueprint: u16::MAX,
            blast: None,
        }
    }

    /// A gun flashes at its muzzle for a moment as it fires, out the way the shell goes, and
    /// puffs smoke out after it, which drifts on and thins away over a second or two; the
    /// heavier the gun, the bigger both. A bomb falls with neither.
    #[test]
    fn a_gun_flashes_and_smokes_at_its_muzzle_as_it_fires() {
        let flash_at = |effects: &mut Effects, time: f64| {
            let mut out = InstanceBatches::default();
            effects.build(time, [0.0; 3], &mut out);
            out.shape(Shape::MuzzleFlash)
                .first()
                .map(|flash| (flash.model_matrix[3], flash.model_matrix[1][0]))
        };
        let mut gun = Effects::new();
        gun.muzzle(&[launch(ProjectileKind::Shell, 0)], 1.0, None);
        let (center, length) = flash_at(&mut gun, 1.0).expect("a flash as it fires");
        assert!(
            center[0] > 10.0 && length > 0.0,
            "out from the muzzle the way the shell goes: {center:?}"
        );
        assert!(flash_at(&mut gun, 1.2).is_none(), "gone in a moment");
        let smoke = |effects: &mut Effects, time: f64| {
            let mut out = InstanceBatches::default();
            effects.build(time, [0.0; 3], &mut out);
            out.shape(Shape::Smoke)
                .iter()
                .map(|puff| (puff.model_matrix[3][0], puff.hull[3]))
                .collect::<Vec<_>>()
        };
        let early = smoke(&mut gun, 1.05);
        let late = smoke(&mut gun, 1.4);
        assert!(
            !early.is_empty() && !late.is_empty(),
            "smoke after the shot"
        );
        assert!(
            late[0].0 > early[0].0 && late[0].1 < early[0].1,
            "drifting on after the shell and thinning: {early:?} then {late:?}"
        );
        assert!(smoke(&mut gun, 4.0).is_empty(), "gone in a few seconds");
        let mut heavy = Effects::new();
        heavy.muzzle(&[launch(ProjectileKind::Shell, 4096 * 80)], 1.0, None);
        let (_, heavy_length) = flash_at(&mut heavy, 1.0).expect("a flash");
        assert!(
            heavy_length > length,
            "a long gun's flash is bigger: {heavy_length} against {length}"
        );
        assert!(
            count(&mut heavy, 1.02, Shape::Fireball) > 0,
            "with a ball of fire at its muzzle"
        );
        let mut bomber = Effects::new();
        let mut bomb = launch(ProjectileKind::Shell, 4096 * 30);
        bomber.shots.push((
            bomb.projectile.id,
            ShotStyle {
                look: ShotLook::Bomb,
                scale: 1.0,
                survey: false,
            },
        ));
        bomb.bore = 0.0;
        bomber.muzzle(&[bomb], 1.0, None);
        assert_eq!(
            count(&mut bomber, 1.02, Shape::MuzzleFlash) + count(&mut bomber, 1.02, Shape::Smoke),
            0,
            "a bomb just falls"
        );
    }

    /// A missile leaves its launcher in a burst of rocket fire and a cloud of smoke.
    #[test]
    fn a_missile_leaves_its_launcher_in_fire_and_smoke() {
        let mut effects = Effects::new();
        effects.muzzle(&[launch(ProjectileKind::TacticalMissile, 0)], 1.0, None);
        assert_eq!(count(&mut effects, 1.0, Shape::MuzzleFlash), 1);
        assert!(
            count(&mut effects, 1.3, Shape::Smoke) >= 4,
            "a cloud of smoke"
        );
    }
}

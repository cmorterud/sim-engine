//! GPU instance data. Interpolates between two snapshots and converts to camera-relative `f32`.

use std::collections::BTreeMap;
use std::f32::consts::FRAC_1_SQRT_2;

use super::grading::Pad;
use super::meshes::Shape;
use super::pipeline::LOD_DOT_RATIO;
use crate::sim::blueprints::{BlueprintDb, FactionId, Targets, WeaponDef, WeaponKind};
use crate::sim::components::{MoveClass, SimId, Team};
use super::ride::{self, Aloft, Flight, Footing, Ride};
use crate::player_colors::Palette;
use crate::sim::world::{ProjectileKind, ProjectileView, ShieldView, UnitView, WorkLinkView};

/// How long a gun's kick and flash last after it fires, in seconds.
const RECOIL_SECONDS: f64 = 0.3;
/// The most strides a walker takes a second: a fast one lengthens its stride instead.
const MOST_STRIDES_A_SECOND: f64 = 2.5;
/// How long a walker takes to fall into its stride or out of it, in seconds.
const PACE_SECONDS: f64 = 0.3;
/// How far a walker's body sways towards the leg it stands on, in radians, at full pace.
const WALK_SWAY: f32 = 0.035;
/// How quickly working lights pulse, in pulses a second, and how far they dip.
const WORK_PULSES: f64 = 0.8;
const WORK_DIP: f64 = 0.25;

pub(super) const RAW_TO_WORLD: f64 = 1.0 / 4096.0;
/// A shell's tracer, in map units: as thick as this, and more for a shell with a blast, up to
/// `TRACER_MAX_WIDTH`, and `TRACER_LENGTH_SHARE` times as long, so that a shell can be followed
/// in flight close up. A medium tank is 18 across.
const TRACER_WIDTH: f32 = 1.2;
const TRACER_MAX_WIDTH: f32 = 2.2;
const TRACER_LENGTH_SHARE: f32 = 4.0;
/// A gun's round in flight (`build_projectile_instances`): its streak is drawn this share of
/// how far it flies in a tick, as the eye smears it, and its white-hot core and the glow about
/// it this share of its width.
const STREAK_SMEAR: f32 = 0.45;
const STREAK_CORE: f32 = 0.45;
const STREAK_HALO: f32 = 3.2;
/// A missile's motor flame: white-hot at the nozzle, orange behind.
/// The glow about a round with no blast as it flies.
const TRACER_GLOW: [f32; 3] = [0.85, 0.6, 0.28];
const EXHAUST_HOT: [f32; 3] = [1.0, 0.9, 0.7];
const EXHAUST: [f32; 3] = [1.0, 0.5, 0.15];
/// A shell far off shows as a dot this many pixels across, as a glint.
const TRACER_ICON_PX: f32 = 1.5;

/// On-screen half-size of a unit's tactical dot, in pixels.
const UNIT_ICON_PX: f32 = 2.5;
const PROJECTILE_ICON_PX: f32 = 1.0;
/// Geometry with this icon size never collapses to a dot.
pub(super) const NO_ICON: f32 = 0.0;

/// Each team's own color, its first player's (`player_colors`). Shields, beams, and power
/// cables are in their team's.
pub(super) const BLUE: [f32; 3] = crate::player_colors::BLUE_SIDE[0].trim;
/// How dark a remembered structure, out of sight, is drawn, and how much of its color goes grey.
const REMEMBERED_SHADE: f32 = 0.6;
const REMEMBERED_GREY: f32 = 0.5;

/// A color as a remembered structure shows it (`UnitView::remembered`): darker and greyer.
fn remembered_color(color: [f32; 3]) -> [f32; 3] {
    let grey = color[0] * 0.3 + color[1] * 0.59 + color[2] * 0.11;
    color.map(|channel| (channel + (grey - channel) * REMEMBERED_GREY) * REMEMBERED_SHADE)
}
pub(super) const RED: [f32; 3] = crate::player_colors::RED_SIDE[0].trim;
const SELECTED: [f32; 3] = [0.25, 1.00, 0.35];
/// A direct-fire shell with a blast: an orange streak.
const SHELL: [f32; 3] = [1.00, 0.66, 0.26];
/// A round from a gun with no blast: a thin, near-white streak.
const TRACER: [f32; 3] = [1.00, 0.95, 0.78];
/// The glowing base of an artillery round, a bomb, or a flak shell, and its dot from afar.
const ROUND_GLOW: [f32; 3] = [1.00, 0.55, 0.18];
/// A Survey Directorate round: a blue-white core in a cold blue glow, where the Garrison's
/// burn orange, and the glow at the base of its heavy rounds.
const SURVEY_CORE: [f32; 3] = [0.90, 0.96, 1.00];
pub(super) const SURVEY_TRACER_GLOW: [f32; 3] = [0.42, 0.72, 1.00];
const SURVEY_ROUND_GLOW: [f32; 3] = [0.50, 0.78, 1.00];
/// An artillery round at T2, in units: this long and this thick, and more or less by tier.
const ROUND_LENGTH: f32 = 6.0;
const ROUND_WIDTH: f32 = 2.0;
const DISCHARGE_SHELL: [f32; 3] = [0.75, 0.95, 1.00];
const DISCHARGE_SIZE: f32 = 2.4;
const MISSILE: [f32; 3] = [0.92, 0.92, 0.88];
/// A strategic interceptor: pale blue-white, apart from a nuclear missile and a tactical one.
const INTERCEPTOR: [f32; 3] = [0.78, 0.94, 1.0];
const NUKE: [f32; 3] = [1.00, 0.95, 0.30];
const OBSTACLE: [f32; 3] = [0.42, 0.40, 0.38];
const WRECK: [f32; 3] = [0.24, 0.23, 0.22];
const DEPOSIT: [f32; 3] = [0.10, 0.75, 0.62];
const VENT: [f32; 3] = [0.75, 0.55, 0.20];
const GHOST_VALID: [f32; 3] = [0.35, 0.95, 0.45];
const GHOST_INVALID: [f32; 3] = [0.95, 0.25, 0.20];
/// How much of its footprint a structure covers, either way. Walls cover all of theirs.
pub(super) const STRUCTURE_SHARE: f32 = 0.9;
/// How much of a Directorate structure shows above the ground as it is begun: the rest rises
/// out of the ground as it is built.
const RAISE_FROM: f32 = 0.12;
/// How deep a Directorate structure's raising rings are drawn, in world units.
const RAISE_RING_DEPTH: f32 = 1.6;
/// How many turns a second the ring over a rising Directorate structure makes.
const RAISE_RING_TURNS: f64 = 0.2;
/// How much wider a structure's foundation is than its footprint, and how thick it is, in
/// world units, half of it below the ground so that it sits flush on a slope.
const APRON_WIDTH: f32 = 1.1;
const APRON_HEIGHT: f32 = 2.4;
/// How far above the ground a unit's underside may be and still stand on it, in world units.
const GROUNDED_WITHIN: f64 = 3.0;
/// How far up into the foundation the concrete footing under it on a slope reaches, from the
/// foundation's underside, in world units: a little, so that no gap shows between the two.
const FOOTING_OVERLAP: f64 = 0.2;
/// The faction's hull color, a dark gunmetal: every unit and structure's body is this, whatever
/// it is and whoever's, and the team's color is on its trim. Until 2026-11-23 each kind of unit
/// had a hull color of its own, a yellow engineer beside a tan tank, which read as many factions.
/// It takes on none of the team's color, so that Blue's trim stands as far from it as Red's does.
/// Until 2026-12-12 it was a pale grey-blue (0.80, 0.86, 0.91), which read almost as white as
/// the Survey Directorate's ceramic, so the two factions looked alike from the camera.
pub(super) const FACTION_HULL: [f32; 3] = [0.40, 0.44, 0.48];
/// The Survey Directorate's sealed white ceramic (#E6E3DC), its body in place of the Garrison
/// Corps' grey-blue armor: a warmer, brighter white with no plates or bolts showing (`fs_unit`).
pub(super) const SURVEY_CERAMIC: [f32; 3] = [0.90, 0.89, 0.86];
/// The survey-white (#EAF2FF) of the Directorate's halos, a little under full so that bloom
/// keeps it a ring rather than a blur.
const SURVEY_WHITE: [f32; 3] = [0.80, 0.86, 0.95];
/// The Survey Directorate, as `data/factions.toml` numbers it (checked by a test).
pub const DIRECTORATE: FactionId = FactionId(2);
/// How a faction's units are drawn over the shared models, in a part's marks from
/// `MARKS_STYLE_SHIFT` (`fs_unit`): 0 for the Garrison Corps' painted armor, 1 for the Survey
/// Directorate's ceramic, gold foil and black glass.
pub const STYLE_SURVEY: u32 = 1;
/// A halo over a Directorate unit: how wide, as a share of the unit's footprint, and at most in
/// world units, so that a long ship's is no wider than a cruiser's turret ring; then how thick
/// and how far above the unit's middle, as shares of its width, or of its drawn length if more,
/// which lifts a ship's over its masts.
const HALO_WIDTH: f32 = 0.4;
const HALO_MOST: f32 = 12.0;
const HALO_THICKNESS: f32 = 0.08;
const HALO_LIFT: f32 = 0.9;
const HALO_LIFT_LENGTH: f32 = 0.3;
/// How much faster a halo turns as its unit goes: turns a second more for each of its own drawn
/// lengths it goes a second, at most `HALO_FASTEST_TURNS`, smoothed over this many seconds.
const HALO_TURNS_PER_LENGTH: f64 = 0.35;
const HALO_FASTEST_TURNS: f64 = 0.6;
const HALO_SMOOTHING_SECONDS: f64 = 0.5;
/// A halo flares towards full white as its unit fires, by this share at the shot.
const HALO_FLARE: f32 = 0.8;
/// How far glowing parts are lifted towards white.
const GLOW_WHITEN: f32 = 0.25;
/// How far a unit must have moved in a tick, in raw squared units, to count as heading somewhere.
const HEADING_MIN_MOVE_SQUARED: f64 = 400.0 * 400.0;
/// How quickly a unit turns towards its new heading, per frame.
const HEADING_BLEND: f32 = 0.2;
/// How far selection markers sit above the ground, so that gentle slopes do not hide them.
const SELECTION_LIFT: f64 = 1.5;
const SELECTION_THICKNESS: f32 = 1.0;

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct UnitInstanceRaw {
    /// Interpolated, camera-relative 3D transform.
    pub model_matrix: [[f32; 4]; 4],
    /// The team's color, as RGB, with the tactical dot's half-size in pixels in the last component.
    pub color: [f32; 4],
    /// The body's color, for parts painted as hull, then the phase of moving parts, from 0 to
    /// 1: how far round spinning parts are, or how far through a stride legs are.
    pub hull: [u8; 4],
    /// The color of parts that glow, then the action, from 0 to 1: how hard guns are kicking
    /// back from a shot, or how brightly working lights shine.
    pub glow: [u8; 4],
    /// What is painted on it (`marks`): a hull number for a vehicle or ship, 0 for nothing.
    pub marks: u32,
}

fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A color from 0 to 1 as bytes, as the GPU reads them back, with nothing moving.
fn bytes(color: [f32; 3]) -> [u8; 4] {
    [byte(color[0]), byte(color[1]), byte(color[2]), 0]
}

fn mix(from: [f32; 3], to: [f32; 3], share: f32) -> [f32; 3] {
    std::array::from_fn(|channel| from[channel] + (to[channel] - from[channel]) * share)
}

/// A color at full brightness, lifted a little towards white, for parts lit from inside.
fn glowing(color: [f32; 3]) -> [f32; 3] {
    let brightest = color.iter().copied().fold(0.01_f32, f32::max);
    mix(color.map(|channel| channel / brightest), [1.0; 3], GLOW_WHITEN)
}

/// A unit's facing as a unit vector, which is where a shape's +Y axis points.
const NORTH: [f32; 2] = [0.0, 1.0];
/// What a factory is building faces one of the bay's open ends.
const EAST: [f32; 2] = [1.0, 0.0];
const WEST: [f32; 2] = [-1.0, 0.0];
const SOUTH: [f32; 2] = [0.0, -1.0];

/// A naval factory, drawn turned a quarter so that its slip, built east to west, runs north and
/// south.
fn is_dock(shape: Shape) -> bool {
    matches!(shape, Shape::NavalFactory | Shape::NavalFactoryT2 | Shape::NavalFactoryT3 | Shape::NavalFactoryT2Support | Shape::NavalFactoryT3Support)
        || matches!(shape, Shape::SurveyNavalFactory | Shape::SurveyNavalFactoryT2 | Shape::SurveyNavalFactoryT3 | Shape::SurveyNavalFactoryT2Support | Shape::SurveyNavalFactoryT3Support)
}

fn instance(center: [f64; 3], size: [f32; 3], heading: [f32; 2], color: [f32; 3], icon_px: f32, eye: [f64; 3]) -> UnitInstanceRaw {
    let [x, y] = heading;
    UnitInstanceRaw {
        model_matrix: [
            [y * size[0], -x * size[0], 0.0, 0.0],
            [x * size[1], y * size[1], 0.0, 0.0],
            [0.0, 0.0, size[2], 0.0],
            [(center[0] - eye[0]) as f32, (center[1] - eye[1]) as f32, (center[2] - eye[2]) as f32, 1.0],
        ],
        color: [color[0], color[1], color[2], icon_px],
        hull: bytes(color),
        glow: bytes(color),
        marks: 0,
    }
}

/// A unit's marks (`UnitInstanceRaw::marks`, `fs_unit`): a hull number from 10 to 99, the same
/// for the unit all its life and scattered so that neighbours differ, with the bit above its
/// byte set for one that moves (structures carry no number); in the third byte how much
/// health it has left, in 255ths, for the scorching on a badly hurt unit; and above that how
/// its faction draws it (`style`).
pub(super) fn marks(unit: &UnitView) -> u32 {
    let health = (u32::from(unit.health_permille.min(1000)) * 255 + 500) / 1000;
    let health = health << MARKS_HEALTH_SHIFT | style(unit.faction) << MARKS_STYLE_SHIFT;
    if unit.is_structure {
        return health;
    }
    let scattered = unit.id.0.wrapping_mul(2_654_435_761) >> 16;
    (10 + scattered % 90) | MARKS_MOBILE | health
}

/// How far up a part's marks hold how much health its unit has left (`marks`).
pub const MARKS_HEALTH_SHIFT: u32 = 16;

/// How far up a part's marks hold how its faction draws it (`style`).
pub const MARKS_STYLE_SHIFT: u32 = 24;

/// How a faction's units are drawn over the shared models (`STYLE_SURVEY`).
pub(super) fn style(faction: FactionId) -> u32 {
    if faction == DIRECTORATE {
        STYLE_SURVEY
    } else {
        0
    }
}

/// A unit's body color: its faction's.
pub(super) fn hull_color(faction: FactionId) -> [f32; 3] {
    if faction == DIRECTORATE {
        SURVEY_CERAMIC
    } else {
        FACTION_HULL
    }
}

/// The bit of a part's marks that says it is a vehicle's or ship's, which wears its number.
pub const MARKS_MOBILE: u32 = 1 << 8;

/// Whether a part is so far from the eye that all of it is drawn as its tactical dot, as the
/// shader works out for each of its vertices (`dot_morph`): a square in its team color, the same
/// whatever its shape. Such a unit is drawn from a plain box, a dozen triangles in place of its
/// model's hundreds, with nothing to tell them apart on screen.
fn is_dot(part: &UnitInstanceRaw) -> bool {
    let length = |[x, y, z, _]: [f32; 4]| (x * x + y * y + z * z).sqrt();
    part.color[3] > NO_ICON && length(part.model_matrix[0]) / length(part.model_matrix[3]).max(0.001) <= LOD_DOT_RATIO
}

/// A unit's part, with its hull and glowing parts colored apart from its team color.
#[allow(clippy::too_many_arguments)]
pub(super) fn painted(center: [f64; 3], size: [f32; 3], heading: [f32; 2], trim: [f32; 3], hull: [f32; 3], glow: [f32; 3], icon_px: f32, eye: [f64; 3]) -> UnitInstanceRaw {
    UnitInstanceRaw { hull: bytes(hull), glow: bytes(glow), ..instance(center, size, heading, trim, icon_px, eye) }
}

/// Instances grouped by shape, ready for one draw per shape.
pub struct InstanceBatches {
    by_shape: [Vec<UnitInstanceRaw>; Shape::COUNT],
    /// The slabs structures stand on this frame, for grading the ground round them
    /// (grading.rs), in the order of the structures' ids.
    pub pads: Vec<Pad>,
}

// Arrays only derive `Default` up to 32 long.
impl Default for InstanceBatches {
    fn default() -> Self {
        Self { by_shape: std::array::from_fn(|_| Vec::new()), pads: Vec::new() }
    }
}

impl InstanceBatches {
    pub fn clear(&mut self) {
        for batch in &mut self.by_shape {
            batch.clear();
        }
        self.pads.clear();
    }

    pub fn push(&mut self, shape: Shape, instance: UnitInstanceRaw) {
        self.by_shape[shape as usize].push(instance);
    }

    pub fn shape(&self, shape: Shape) -> &[UnitInstanceRaw] {
        &self.by_shape[shape as usize]
    }

    pub fn total(&self) -> usize {
        self.by_shape.iter().map(Vec::len).sum()
    }
}

/// Which way units are facing. Kept between frames, so that a unit that stops keeps its facing.
pub type Headings = BTreeMap<SimId, [f32; 2]>;

/// A walker's stride: where it was last frame, how far through its stride it is, and how much
/// it is walking, from 0 standing to 1 in full stride, as of `time`.
#[derive(Copy, Clone, Debug)]
struct Stride {
    last: [f64; 2],
    /// How far through its stride it is, from 0 to 1.
    phase: f64,
    /// How fast it is walking, smoothed, in world units a second.
    speed: f64,
    pace: f64,
    time: f64,
}

/// A unit's latest shot: the newest shell it fired, and when it was seen.
#[derive(Copy, Clone, Debug)]
struct Shot {
    shell: SimId,
    at: f64,
}

/// How long a gun holds the way it last fired, and how high, before it settles back to rest.
const GUN_HOLD_SECONDS: f64 = 3.0;
/// How quickly a barrel comes up to a new shot's elevation, and settles back to rest after, as
/// the time over which it closes most of the way.
const RAISE_SECONDS: f64 = 0.06;
const SETTLE_SECONDS: f64 = 0.5;
/// How quickly a gun that the simulation does not turn turns to its latest shot.
const SWING_SECONDS: f64 = 0.08;
/// How long a new shot is drawn closing from the muzzle it left onto the path the simulation
/// flies it on, from the top of its unit. Long enough to read as leaving the barrel, and short
/// enough that it is on its true path well before it gets anywhere.
const LAUNCH_BLEND_SECONDS: f64 = 0.25;
/// The highest a gun is raised, and the lowest it is laid, in radians.
const MAX_ELEVATION: f32 = 1.35;
const MAX_DEPRESSION: f32 = 0.3;

/// A gun's latest shot: when, which way, and how high it was fired, and how many it has fired,
/// for taking its barrels in turn.
#[derive(Copy, Clone, Debug)]
struct GunShot {
    at: f64,
    heading: [f32; 2],
    /// How high, in radians in the world, for a gun raised to fire.
    pitch: Option<f32>,
    count: u32,
}

/// How high a gun is drawn raised, in radians in the world, and when that was.
#[derive(Copy, Clone, Debug)]
struct Raise {
    pitch: f32,
    time: f64,
}

/// A shot just fired, which has not yet been drawn leaving its muzzle: it will be, as its
/// unit is drawn.
#[derive(Copy, Clone, Debug)]
struct NewShot {
    projectile: ProjectileView,
    unit: SimId,
    weapon: u8,
    /// Which of its gun's barrels, counting on round them all.
    barrel: u32,
    /// Where the simulation fired it from, in the world.
    from: [f64; 3],
    /// Which way it flew off, as a unit vector.
    direction: [f32; 3],
}

/// A shot leaving its gun, for the flash and smoke there (`Effects::muzzle`).
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Launch {
    pub projectile: ProjectileView,
    /// The muzzle it left, in the world: the tip of the barrel or the mouth of the launcher it
    /// was fired from, or where the simulation fired it from, for a gun not drawn.
    pub at: [f64; 3],
    /// Which way it flew off, as a unit vector.
    pub direction: [f32; 3],
    /// How wide its gun's bore is drawn, in world units: zero for a gun not drawn.
    pub bore: f32,
    /// The unit that fired it, as a raw blueprint id.
    pub blueprint: u16,
    /// For an artillery installation's long gun, its muzzle blast (`UnitLook::muzzle_blast`) and
    /// the ground at the gun's foot, which the blast scours; `None` for any other gun.
    pub blast: Option<(f32, [f64; 3])>,
}

/// How units move between frames, beyond where they are: facing, strides, and gunfire. Kept
/// between frames, and only ever read from the snapshots, never written back.
#[derive(Default)]
pub struct Motion {
    /// The simulation's time at the frame being drawn, in seconds. Spinning parts, pulsing
    /// lights, and recoil follow it, so that they stop while the game is paused.
    pub time: f64,
    headings: Headings,
    strides: BTreeMap<SimId, Stride>,
    /// How each vehicle's hull is riding its tracks or wheels.
    rides: BTreeMap<SimId, Ride>,
    /// How each aircraft is flying.
    flights: BTreeMap<SimId, Flight>,
    shots: BTreeMap<SimId, Shot>,
    /// Each laser turret's latest beam, by its unit and its weapon: a turret flashes as it
    /// fires, and its unit's other turrets do not.
    beam_shots: BTreeMap<(SimId, u8), Shot>,
    /// The ground, for standing structures level on a slope. Without it, a structure stands at
    /// the height of the ground at its middle.
    ground: Option<crate::render::camera::HeightField>,
    /// The ground as drawn, graded round finished structures (grading.rs), when it is: units on
    /// the ground stand on it, raised or lowered from where the simulation has them by as much
    /// as the grading moved the ground under them.
    graded: Option<crate::render::camera::HeightField>,
    /// The clock the waves move on, in seconds, for ships riding the swell the water shows.
    pub wave_time: f64,
    /// The height of the map's water, if it has any.
    pub water: Option<f64>,
    /// Silos with their doors moving, by id: how far open at the last tick and at this one,
    /// from 0 to 1, sorted.
    doors: Vec<(SimId, f32, f32)>,
    /// Each gun's latest shot, by its unit and its weapon.
    guns: BTreeMap<(SimId, u8), GunShot>,
    /// How high each gun is drawn raised, by its unit and its weapon.
    raises: BTreeMap<(SimId, u8), Raise>,
    /// Which way each gun that the simulation does not turn is drawn facing, and when.
    swings: BTreeMap<(SimId, u8), ([f32; 2], f64)>,
    /// Shots fired since the last frame, waiting to be drawn leaving their muzzles.
    new_shots: Vec<NewShot>,
    /// Shots lately fired: how far their muzzle was from where the simulation fired them, and
    /// when, for drawing them closing from the one onto the other.
    launched: BTreeMap<SimId, ([f64; 3], f64)>,
    /// Shots that have left their muzzles since the effects last took them.
    launches: Vec<Launch>,
    /// Builders with their arms out, by id: how far out at the last tick and at this one, from
    /// 0 for stowed to 1, sorted.
    arms: Vec<(SimId, f32, f32)>,
    /// Where each builder at work was drawn with its tools this frame, in the world, by id: the
    /// points its build beams leave from, one for each arm that carries a tool.
    tool_tips: BTreeMap<SimId, Vec<[f64; 3]>>,
    /// How far round each Directorate unit's halo has turned, from 0 to 1, where the unit was,
    /// and when: a halo turns faster as its unit goes.
    halos: BTreeMap<SimId, Halo>,
    /// The bays of the finished factories drawn this frame, for an aircraft just made in one
    /// to lift off from.
    bays: Vec<Bay>,
    /// Aircraft lifting off from the bays they were made in, by id.
    lifts: BTreeMap<SimId, Lift>,
}

/// How a Directorate unit's halo is turning, kept from frame to frame.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Halo {
    turn: f64,
    at: [f64; 2],
    time: f64,
    /// Smoothed speed, in its own drawn lengths a second.
    speed: f64,
}

/// A factory's bay as drawn this frame: its middle, how far out it reaches, and the height of
/// its floor.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Bay {
    at: [f64; 2],
    reach: f64,
    floor: f64,
}

/// An aircraft lifting off from its factory's bay: where it stood there, and when it began.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Lift {
    from: [f64; 3],
    start: f64,
}

/// How long a new aircraft takes to lift off its factory's bay and join where the simulation
/// has it, in seconds. The simulation makes it at its flying height and speed over the bay; it
/// is drawn rising off the floor where it was built, first nearly straight up, then pulling
/// away, until it is where the simulation says.
pub const LIFT_OFF_SECONDS: f64 = 3.0;

/// Where an aircraft lifting off is drawn, `share` of the way through its lift-off from `from`
/// to where the simulation has it, `to`: it eases up off the floor and climbs, and only then
/// pulls away along the ground.
fn lifting(from: [f64; 3], to: [f64; 3], share: f64) -> [f64; 3] {
    let share = share.clamp(0.0, 1.0);
    let up = share * share * (3.0 - 2.0 * share);
    let out = share * share * share;
    [from[0] + (to[0] - from[0]) * out, from[1] + (to[1] - from[1]) * out, from[2] + (to[2] - from[2]) * up]
}

impl Motion {
    pub fn new() -> Self {
        Self::default()
    }

    /// Gives it the map's ground, for standing structures level on slopes.
    /// The ground graded round finished structures, or `None` where none is.
    pub fn set_graded(&mut self, graded: Option<crate::render::camera::HeightField>) {
        self.graded = graded;
    }

    /// How far the grading round structures moved the ground at a point, up or down.
    fn graded_by(&self, x: f64, y: f64) -> f64 {
        match (&self.ground, &self.graded) {
            (Some(ground), Some(graded)) => graded.height_at(x, y) - ground.height_at(x, y),
            _ => 0.0,
        }
    }

    pub fn set_ground(&mut self, ground: crate::render::camera::HeightField) {
        self.ground = Some(ground);
    }

    /// The lowest and highest ground under a square `half` either way of a point, at every
    /// terrain corner in it and at its own corners.
    fn ground_under(&self, x: f64, y: f64, half: f64) -> Option<(f64, f64)> {
        Some(self.ground.as_ref()?.drawn_range(x, y, half))
    }

    /// Forgets units for which `keep` is false.
    pub fn retain(&mut self, keep: impl Fn(&SimId) -> bool) {
        self.headings.retain(|id, _| keep(id));
        self.strides.retain(|id, _| keep(id));
        self.rides.retain(|id, _| keep(id));
        self.halos.retain(|id, _| keep(id));
        self.flights.retain(|id, _| keep(id));
        self.shots.retain(|id, _| keep(id));
        self.beam_shots.retain(|(id, _), _| keep(id));
        self.guns.retain(|(id, _), _| keep(id));
        self.raises.retain(|(id, _), _| keep(id));
        self.swings.retain(|(id, _), _| keep(id));
        self.lifts.retain(|id, _| keep(id));
    }

    /// Notes which laser turrets fired in the latest tick, from their beams, which are never
    /// seen in flight, only landed: so that each flashes as it fires, and only it.
    pub fn note_beams(&mut self, landed: &[ProjectileView], units: &[UnitView], looks: &[UnitLook]) {
        let time = self.time;
        for beam in landed.iter().filter(|shot| shot.kind == ProjectileKind::Beam) {
            let Some(from) = beam.from else { continue };
            let Ok(index) = units.binary_search_by_key(&beam.source, |unit| unit.id) else { continue };
            let unit = &units[index];
            let from = [f64::from(from[0]) * RAW_TO_WORLD, f64::from(from[1]) * RAW_TO_WORLD, f64::from(from[2]) * RAW_TO_WORLD];
            let Some((weapon, _)) = looks.get(usize::from(unit.blueprint)).and_then(|look| laser_turret(look, unit, from)) else { continue };
            let shot = self.beam_shots.entry((unit.id, weapon)).or_insert(Shot { shell: beam.id, at: time });
            if beam.id > shot.shell {
                *shot = Shot { shell: beam.id, at: time };
            }
        }
    }

    /// How bright a laser turret's flash is, from 1 as it fires to 0.
    fn beam_flash(&self, id: SimId, weapon: u8) -> f32 {
        self.beam_shots.get(&(id, weapon)).map_or(0.0, |shot| (1.0 - (self.time - shot.at) / RECOIL_SECONDS).clamp(0.0, 1.0) as f32)
    }

    /// Notes which units fired since the last snapshot: those whose shells are new in it, and
    /// which of their guns fired each, which way and how high, so that the gun is drawn turned
    /// and raised to fire it and the shell is drawn leaving its muzzle. `units` are the latest
    /// snapshot's, sorted by id.
    pub fn note_shots(
        &mut self,
        previous: &[ProjectileView],
        current: &[ProjectileView],
        units: &[UnitView],
        looks: &[UnitLook],
    ) {
        let time = self.time;
        // A clock that went backwards is a new game.
        self.launched
            .retain(|_, (_, born)| time - *born < LAUNCH_BLEND_SECONDS && *born <= time);
        self.new_shots.clear();
        merge_by_id(
            previous,
            current,
            |projectile| projectile.id,
            |before, projectile| {
                if before.is_some() {
                    return;
                }
                let shot = self.shots.entry(projectile.source).or_insert(Shot {
                    shell: projectile.id,
                    at: time,
                });
                if projectile.id > shot.shell {
                    *shot = Shot {
                        shell: projectile.id,
                        at: time,
                    };
                }
                // Each shot is noted once, though it is new in every frame until the next snapshot.
                let Some(from) = projectile.from else { return };
                if self.launched.contains_key(&projectile.id) {
                    return;
                }
                self.launched.insert(projectile.id, ([0.0; 3], time));
                let Ok(index) = units.binary_search_by_key(&projectile.source, |unit| unit.id)
                else {
                    return;
                };
                let unit = &units[index];
                let from = from.map(|axis| f64::from(axis) * RAW_TO_WORLD);
                let now = [projectile.x, projectile.y, projectile.z]
                    .map(|axis| f64::from(axis) * RAW_TO_WORLD);
                let delta = [now[0] - from[0], now[1] - from[1], now[2] - from[2]];
                let length =
                    (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
                let facing = unit_vector(unit.facing).unwrap_or(NORTH);
                let direction = if length > 1e-6 {
                    delta.map(|axis| (axis / length) as f32)
                } else {
                    [facing[0], facing[1], 0.0]
                };
                let look = looks.get(usize::from(unit.blueprint));
                let weapon =
                    look.map_or(0, |look| self.gun_that_fired(look, unit, projectile, from));
                let gun = look.and_then(|look| look.guns[usize::from(weapon)]);
                let across = (f64::from(direction[0])).hypot(f64::from(direction[1]));
                let heading = if across > 1e-6 {
                    [
                        (f64::from(direction[0]) / across) as f32,
                        (f64::from(direction[1]) / across) as f32,
                    ]
                } else {
                    facing
                };
                let pitch = gun.filter(|gun| gun.raised).map(|_| {
                    (f64::from(direction[2]).atan2(across) as f32)
                        .clamp(-MAX_DEPRESSION, MAX_ELEVATION)
                });
                let entry = self.guns.entry((unit.id, weapon)).or_insert(GunShot {
                    at: time,
                    heading,
                    pitch,
                    count: 0,
                });
                *entry = GunShot {
                    at: time,
                    heading,
                    pitch,
                    count: entry.count.wrapping_add(1),
                };
                self.new_shots.push(NewShot {
                    projectile: *projectile,
                    unit: unit.id,
                    weapon,
                    barrel: entry.count,
                    from,
                    direction,
                });
            },
        );
    }

    /// Which of a unit's weapons fired a shot: of those that fire its kind of shot with its
    /// blast, the one mounted nearest where it was fired from, and of those mounted alike, the
    /// one that fired longest ago, so that guns that fire together take their shots in turn.
    fn gun_that_fired(
        &self,
        look: &UnitLook,
        unit: &UnitView,
        projectile: &ProjectileView,
        from: [f64; 3],
    ) -> u8 {
        let fires = |gun: &GunLook, exact: bool| {
            gun.kind == projectile.kind
                && (!exact || gun.kind != ProjectileKind::Shell || gun.splash == projectile.splash)
        };
        let exact = look.guns.iter().flatten().any(|gun| fires(gun, true));
        let facing = unit_vector(unit.facing).unwrap_or(NORTH);
        let center = [
            f64::from(unit.x) * RAW_TO_WORLD,
            f64::from(unit.y) * RAW_TO_WORLD,
        ];
        let mut best: Option<(u8, f64, f64)> = None;
        for (index, gun) in look.guns.iter().enumerate() {
            let Some(gun) = gun.filter(|gun| fires(gun, exact)) else {
                continue;
            };
            let weapon = index as u8;
            // To the right of a body facing (x, y) is (y, -x).
            let (right, forward) = (f64::from(gun.mount[0]), f64::from(gun.mount[1]));
            let (x, y) = (f64::from(facing[0]), f64::from(facing[1]));
            let at = [
                center[0] + right * y + forward * x,
                center[1] - right * x + forward * y,
            ];
            let distance = (at[0] - from[0]).hypot(at[1] - from[1]);
            let fired = self
                .guns
                .get(&(unit.id, weapon))
                .map_or(f64::MIN, |shot| shot.at);
            let better = best.is_none_or(|(_, near, last)| {
                distance < near - 0.5 || (distance < near + 0.5 && fired < last)
            });
            if better {
                best = Some((weapon, distance, fired));
            }
        }
        best.map_or(0, |(weapon, _, _)| weapon)
    }

    /// Which way a gun that the simulation does not turn is drawn facing: to its latest shot,
    /// swung round to it, and back to `rest` once it has held it a while.
    fn swing(&mut self, unit: SimId, weapon: u8, rest: [f32; 2]) -> [f32; 2] {
        let time = self.time;
        let target = self
            .guns
            .get(&(unit, weapon))
            .filter(|shot| time - shot.at < GUN_HOLD_SECONDS)
            .map_or(rest, |shot| shot.heading);
        let (heading, then) = self.swings.entry((unit, weapon)).or_insert((rest, time));
        let share = 1.0 - (-(time - *then).max(0.0) / SWING_SECONDS).exp();
        let turned = [
            heading[0] + (target[0] - heading[0]) * share as f32,
            heading[1] + (target[1] - heading[1]) * share as f32,
        ];
        let length = turned[0].hypot(turned[1]);
        *heading = if length > 1e-3 {
            [turned[0] / length, turned[1] / length]
        } else {
            target
        };
        *then = time;
        *heading
    }

    /// How high a gun is drawn raised, in radians in the world: to its latest shot's elevation,
    /// and back to `rest`, as it is modeled, once it has held it a while.
    /// A gun the simulation lays, `laid` (in radians in the world), follows it instead.
    fn raise(&mut self, unit: SimId, weapon: u8, rest: f32, laid: Option<f32>) -> f32 {
        let time = self.time;
        let shot = self
            .guns
            .get(&(unit, weapon))
            .filter(|shot| time - shot.at < GUN_HOLD_SECONDS)
            .and_then(|shot| shot.pitch);
        let (target, pace) = match (laid, shot) {
            (Some(pitch), _) | (None, Some(pitch)) => (pitch, RAISE_SECONDS),
            (None, None) => (rest, SETTLE_SECONDS),
        };
        let raise = self
            .raises
            .entry((unit, weapon))
            .or_insert(Raise { pitch: rest, time });
        let share = 1.0 - (-(time - raise.time).max(0.0) / pace).exp();
        raise.pitch += (target - raise.pitch) * share as f32;
        raise.time = time;
        raise.pitch
    }

    /// Whether a gun has fired within the time it holds its aim after a shot.
    fn fired_lately(&self, unit: SimId, weapon: u8) -> bool {
        self.guns
            .get(&(unit, weapon))
            .is_some_and(|shot| self.time - shot.at < GUN_HOLD_SECONDS)
    }

    /// How hard one gun is kicking back, from 1 as it fires to 0.
    fn gun_recoil(&self, unit: SimId, weapon: u8) -> f32 {
        self.guns.get(&(unit, weapon)).map_or(0.0, |shot| {
            (1.0 - (self.time - shot.at) / RECOIL_SECONDS).clamp(0.0, 1.0) as f32
        })
    }

    /// Gives each new shot of a unit its muzzle, from where its guns' muzzles are drawn, by
    /// weapon: the muzzle it left, taking each gun's barrels in turn. `muzzles` are the unit's,
    /// as `(weapon, where, bore)`.
    fn fire_from(&mut self, unit: &UnitView, muzzles: &[(u8, [f64; 3], f32)], blast: f32) {
        if self.new_shots.is_empty() {
            return;
        }
        let time = self.time;
        let mut index = 0;
        while index < self.new_shots.len() {
            let shot = self.new_shots[index];
            let theirs: Vec<_> = muzzles
                .iter()
                .filter(|muzzle| muzzle.0 == shot.weapon)
                .collect();
            if shot.unit != unit.id || theirs.is_empty() {
                index += 1;
                continue;
            }
            self.new_shots.swap_remove(index);
            let (_, at, bore) = *theirs[shot.barrel as usize % theirs.len()];
            // Torpedoes go under the water from where the simulation looses them: no barrel to leave.
            let torpedo = shot
                .projectile
                .from
                .is_some_and(|from| from[2] < unit.z.saturating_add(unit.radius));
            let at = if torpedo { shot.from } else { at };
            let offset = [
                at[0] - shot.from[0],
                at[1] - shot.from[1],
                at[2] - shot.from[2],
            ];
            self.launched.insert(shot.projectile.id, (offset, time));
            self.launches.push(Launch {
                projectile: shot.projectile,
                at,
                direction: shot.direction,
                bore,
                blueprint: unit.blueprint,
                blast: (blast > 0.0).then(|| {
                    let foot = f64::from(unit.z.saturating_sub(unit.radius)) * RAW_TO_WORLD;
                    (blast, [f64::from(unit.x) * RAW_TO_WORLD, f64::from(unit.y) * RAW_TO_WORLD, foot])
                }),
            });
        }
    }

    /// Shots whose guns were not drawn, as far off as dots, leave from where the simulation fired
    /// them. Called once every unit is drawn.
    fn fire_the_rest(&mut self, units: &[UnitView]) {
        for shot in std::mem::take(&mut self.new_shots) {
            let blueprint = units
                .binary_search_by_key(&shot.unit, |unit| unit.id)
                .map_or(u16::MAX, |index| units[index].blueprint);
            self.launches.push(Launch {
                projectile: shot.projectile,
                at: shot.from,
                direction: shot.direction,
                bore: 0.0,
                blueprint,
                blast: None,
            });
        }
    }

    /// The shots that have left their muzzles since this was last called, for their flash and smoke.
    pub fn take_launches(&mut self) -> Vec<Launch> {
        std::mem::take(&mut self.launches)
    }

    /// How far from where the simulation has a shot it is drawn, in the world: from its muzzle
    /// as it leaves, closing to nothing over `LAUNCH_BLEND_SECONDS`.
    pub fn launch_offset(&self, projectile: SimId) -> Option<[f64; 3]> {
        let &(offset, born) = self.launched.get(&projectile)?;
        let share = 1.0 - (self.time - born) / LAUNCH_BLEND_SECONDS;
        (share > 0.0 && offset != [0.0; 3]).then(|| offset.map(|axis| axis * share * share))
    }

    /// Notes how far open each silo's doors are, from the last two snapshots' `silo_doors`. A
    /// silo in neither has them shut.
    pub fn note_doors(&mut self, previous: &[(SimId, u16)], current: &[(SimId, u16)]) {
        self.doors = between(previous, current);
    }

    /// How far open a silo's doors are drawn, from 0 to 1, between the last two ticks, easing
    /// in and out of each move.
    fn doors(&self, id: SimId, alpha: f64) -> f32 {
        eased(&self.doors, id, alpha)
    }

    /// Notes how far out each builder's arms are, from the last two snapshots' `arms`. A
    /// builder in neither has them stowed.
    pub fn note_arms(&mut self, previous: &[(SimId, u16)], current: &[(SimId, u16)]) {
        self.arms = between(previous, current);
    }

    /// How far out a builder's arms are drawn, from 0 for stowed to 1, between the last two
    /// ticks, easing in and out of each move.
    fn reach(&self, id: SimId, alpha: f64) -> f32 {
        eased(&self.arms, id, alpha)
    }

    /// Where a builder's build beams leave it this frame, in the world: the tips of the tools
    /// on its arms, if it is drawn with any.
    pub fn tool_tips(&self, id: SimId) -> Option<&[[f64; 3]]> {
        self.tool_tips.get(&id).map(Vec::as_slice)
    }

    /// How hard a unit's guns are kicking back, from 1 as it fires to 0.
    /// How far round a Directorate unit's halo has turned this frame, from 0 to 1, at `at`,
    /// drawn `length` long: slowly at rest, each a little apart from the next, and faster the
    /// faster it goes, up to `HALO_FASTEST_TURNS` more a second.
    fn halo_turn(&mut self, id: SimId, at: [f64; 3], length: f32) -> f32 {
        let time = self.time;
        let rest = f64::from(Shape::Halo.spin_rate().unwrap_or(0.0));
        let halo = self.halos.entry(id).or_insert(Halo { turn: f64::from(id.0) * 0.618, at: [at[0], at[1]], time, speed: 0.0 });
        let seconds = (time - halo.time).clamp(0.0, 0.1);
        let moved = (at[0] - halo.at[0]).hypot(at[1] - halo.at[1]) / f64::from(length.max(1.0));
        halo.at = [at[0], at[1]];
        halo.time = time;
        if seconds > 0.0 && moved < 4.0 {
            halo.speed += (moved / seconds - halo.speed) * (seconds / HALO_SMOOTHING_SECONDS).min(1.0);
        }
        halo.turn = (halo.turn + seconds * (rest + (halo.speed * HALO_TURNS_PER_LENGTH).min(HALO_FASTEST_TURNS))).rem_euclid(1.0);
        halo.turn as f32
    }

    fn recoil(&self, id: SimId) -> f32 {
        self.shots.get(&id).map_or(0.0, |shot| (1.0 - (self.time - shot.at) / RECOIL_SECONDS).clamp(0.0, 1.0) as f32)
    }

    /// How far through a stride a walker is, from how far it has walked, and how much it is
    /// walking, from 0 standing to 1 in full stride: its legs swing by that, and so come back
    /// straight once it stops.
    fn stride(&mut self, id: SimId, at: [f64; 3], size: f32, legs: Shape) -> (f32, f32) {
        let reach = f64::from(size * legs.stride_share());
        let time = self.time;
        let stride = self.strides.entry(id).or_insert(Stride { last: [at[0], at[1]], phase: 0.0, speed: 0.0, pace: 0.0, time });
        let moved = (at[0] - stride.last[0]).hypot(at[1] - stride.last[1]);
        stride.last = [at[0], at[1]];
        let seconds = (time - stride.time).clamp(0.0, 0.1);
        stride.time = time;
        let walking = moved > reach * 0.002 && moved < reach * 4.0;
        let share = (seconds / PACE_SECONDS).min(1.0);
        stride.pace += (f64::from(u8::from(walking)) - stride.pace) * share;
        if seconds > 0.0 {
            stride.speed += (if walking { moved / seconds } else { 0.0 } - stride.speed) * share;
        }
        if walking {
            // A stride as long as a planted foot sweeps, unless that would step faster than
            // legs can: then longer, and the feet slide a little.
            let length = reach.max(stride.speed / MOST_STRIDES_A_SECOND);
            stride.phase = (stride.phase + moved / length).rem_euclid(1.0);
        }
        (stride.phase as f32, stride.pace as f32)
    }

    /// How a walker's body moves with its stride, at `phase` through it, at `pace`: down as the
    /// leg it stands on leans, so that the foot stays on the ground, and swayed over that leg.
    fn gait(legs: Shape, phase: f32, pace: f32, center: [f64; 3], heading: [f32; 2], size: f32) -> Tilt {
        let planted = |through: f32| through < 0.5;
        let left = phase.rem_euclid(1.0);
        let through = if planted(left) { left } else { (left + 0.5).rem_euclid(1.0) };
        let lean = super::meshes::SWING_ANGLE * (1.0 - 4.0 * through) * pace;
        let drop = legs.leg_length() * (1.0 - lean.cos()) * size;
        let sway = WALK_SWAY * pace * (left * std::f32::consts::TAU).sin();
        let [x, y] = heading;
        let mut tilt = Tilt::about([center[0], center[1], center[2] - f64::from(size) * 0.5], [x, y, 0.0], -sway);
        tilt.lift = -f64::from(drop);
        tilt
    }

    /// How a vehicle's hull sits this frame, at `center` facing `heading`, `length` long: the
    /// turn that lays it on the ground and rocks it, about the middle of its underside, and
    /// how far its tracks have crawled.
    fn ride(&mut self, unit: &UnitView, look: &UnitLook, center: [f64; 3], heading: [f32; 2], length: f32) -> (Tilt, [f32; 2]) {
        let ground = self.graded.as_ref().or(self.ground.as_ref()).map(|ground| ride::ground_points(center, heading, length).map(|[x, y]| ground.height_at(x, y)));
        let bottom = center[2] - f64::from(length) * 0.5;
        let shot = self.shots.get(&unit.id).map(|shot| {
            let aim = unit_vector(unit.aim).unwrap_or(heading);
            (shot.at, aim, look.shot_scale)
        });
        // A ship rides the swell, as the water draws it, while it is at the surface, and so
        // does a hovercraft over the water.
        let hovers = look.moves == Moves::Hovers;
        // A Directorate vehicle glides on its skirt rather than driving on tracks or wheels.
        let glides = look.moves == Moves::Drives && style(unit.faction) == STYLE_SURVEY;
        let over_water = self.water.is_some_and(|water| center[2] - f64::from(length) * 0.5 <= water + 2.0);
        let afloat = matches!(look.moves, Moves::Sails | Moves::Dives) || hovers && over_water;
        let ground = if afloat {
            let wave_time = self.wave_time;
            self.water.filter(|&water| center[2] + f64::from(length) * 0.15 >= water).map(|water| ride::ground_points(center, heading, length).map(|point| water + ride::swell_height(point, wave_time)))
        } else {
            ground
        };
        let footing = Footing { at: center, heading, length, ground, bottom, shot, afloat, hovers: hovers || glides };
        let time = self.time;
        let seat = self.rides.entry(unit.id).or_insert_with(|| Ride::new(&footing, time)).update(&footing, time);
        let pivot = if afloat { center } else { [center[0], center[1], bottom] };
        let [x, y] = heading;
        let mut tilt = Tilt::about(pivot, [y, -x, 0.0], seat.pitch).then(&Tilt::about(pivot, [x, y, 0.0], -seat.roll));
        if afloat {
            // Up and down with the water about the level it floats at.
            let level = self.water.unwrap_or(0.0);
            tilt.lift = (f64::from(seat.heave) - level).clamp(-2.0, 2.0);
        }
        if hovers {
            // And bobbing on its cushion, each a little apart from the next.
            tilt.lift += ride::HOVER_BOB * (std::f64::consts::TAU * (self.time * ride::HOVER_BOB_HZ + f64::from(unit.id.0) * 0.37)).sin();
        }
        if glides {
            // A Directorate vehicle floats clear of the ground on its field, never touching it:
            // lifted a little, bobbing slowly, and drifting about level, each apart from the next.
            let phase = f64::from(unit.id.0) * 0.37;
            let wave = |hz: f64, offset: f64| (std::f64::consts::TAU * (self.time * hz + phase + offset)).sin();
            let length = f64::from(length);
            tilt.lift += length * (ride::GLIDE_LIFT + ride::GLIDE_BOB * wave(ride::GLIDE_BOB_HZ, 0.0));
            let drift = |hz: f64, offset: f64| (ride::GLIDE_DRIFT * wave(hz, offset)) as f32;
            tilt = tilt.then(&Tilt::about(pivot, [y, -x, 0.0], drift(ride::GLIDE_DRIFT_HZ[0], 0.25))).then(&Tilt::about(pivot, [x, y, 0.0], drift(ride::GLIDE_DRIFT_HZ[1], 0.6)));
        }
        (tilt, seat.treads)
    }

    /// How an aircraft flies this frame, at `center` facing `heading`: the turn that banks it
    /// into its turns and pitches it to climb and dive, about its middle.
    fn flight(&mut self, unit: &UnitView, look: &UnitLook, center: [f64; 3], heading: [f32; 2]) -> Tilt {
        let height = self.ground.as_ref().map(|ground| center[2] - f64::from(unit.radius) * RAW_TO_WORLD - ground.height_at(center[0], center[1]));
        let aloft = Aloft { at: center, heading, height, hangs: look.moves == Moves::Hangs };
        let time = self.time;
        let attitude = self.flights.entry(unit.id).or_insert_with(|| Flight::new(&aloft, time)).update(&aloft, time);
        let [x, y] = heading;
        Tilt::about(center, [y, -x, 0.0], attitude.pitch).then(&Tilt::about(center, [x, y, 0.0], attitude.bank))
    }
}

/// Each id in either of two ticks' lists of shares in thousandths, with its share at each, from
/// 0 to 1, and 0 at a tick it is missing from, sorted.
fn between(previous: &[(SimId, u16)], current: &[(SimId, u16)]) -> Vec<(SimId, f32, f32)> {
    let share = |list: &[(SimId, u16)], id: SimId| list.binary_search_by_key(&id, |&(id, _)| id).map_or(0.0, |index| f32::from(list[index].1) / 1_000.0);
    let mut ids: Vec<SimId> = previous.iter().chain(current).map(|&(id, _)| id).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.into_iter().map(|id| (id, share(previous, id), share(current, id))).collect()
}

/// An id's share from `between`, from 0 to 1, `alpha` of the way from the last tick to this one,
/// easing in and out of each move. 0 for one not there.
fn eased(list: &[(SimId, f32, f32)], id: SimId, alpha: f64) -> f32 {
    let Ok(index) = list.binary_search_by_key(&id, |&(id, _, _)| id) else { return 0.0 };
    let (_, before, now) = list[index];
    let share = (before + (now - before) * alpha as f32).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// Where the tools that a builder's build beams leave from are on its shape, in its own space,
/// with its arms reached out by `reach`. Empty for a shape without any drawn, whose beams leave
/// from its front.
fn tool_tips(shape: Shape, reach: f32) -> Vec<[f32; 3]> {
    use super::meshes::{engineer_tool_tips, COMMANDER_TOOL_TIP, FIELD_RIG_TOOL_TIP};
    match shape {
        Shape::Commander => vec![COMMANDER_TOOL_TIP],
        Shape::FieldRig => vec![FIELD_RIG_TOOL_TIP],
        Shape::Engineer => engineer_tool_tips(1, reach).collect(),
        Shape::EngineerT2 => engineer_tool_tips(2, reach).collect(),
        Shape::EngineerT3 => engineer_tool_tips(3, reach).collect(),
        _ => Vec::new(),
    }
}

/// Whether a shape's arms fold away while it is not at work: an engineer's.
const fn folds_arms(shape: Shape) -> bool {
    matches!(shape, Shape::Engineer | Shape::EngineerT2 | Shape::EngineerT3)
}

fn interpolate(previous: [i32; 3], current: [i32; 3], alpha: f64) -> [f64; 3] {
    let lerp = |from: i32, to: i32| (f64::from(from) + (f64::from(to) - f64::from(from)) * alpha) * RAW_TO_WORLD;
    [lerp(previous[0], current[0]), lerp(previous[1], current[1]), lerp(previous[2], current[2])]
}

/// Walks two lists sorted by id, calling `visit` with each current item and its previous
/// position if it had one. New entities are drawn where they are, without interpolation.
pub(super) fn merge_by_id<T>(previous: &[T], current: &[T], id: impl Fn(&T) -> SimId, mut visit: impl FnMut(Option<&T>, &T)) {
    let mut cursor = 0;
    for item in current {
        while cursor < previous.len() && id(&previous[cursor]) < id(item) {
            cursor += 1;
        }
        let matched = previous.get(cursor).filter(|candidate| id(candidate) == id(item));
        visit(matched, item);
    }
}

/// How a blueprint is drawn.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct UnitLook {
    pub shape: Shape,
    /// The color of its glowing parts, such as lights, cores, and tools: the team's, if none. Its
    /// body is the faction's hull color whatever this is.
    pub tint: Option<[f32; 3]>,
    /// A structure's height, as a share of its width.
    pub height_share: f32,
    /// A lower part that faces the way the unit moves, under a `shape` that can face its work.
    pub base: Option<Shape>,
    /// How wide a mobile unit is drawn, in world units, for drawing it in a factory's bay
    /// before it exists. Zero from `unit_look`, which knows only the key; `unit_looks` sets it.
    pub size: f32,
    /// How long a ship, vehicle, or aircraft is drawn, in world units, where that is not its
    /// footprint: zero for its footprint. From above, units are told apart by their outline and
    /// length, so these keep apart some that share a footprint in the simulation.
    pub length: f32,
    /// How far a structure's gun is drawn past its box, fore and aft and up, as shares of its
    /// footprint and height: [1, 1] for one that keeps to them. The artillery installations'
    /// long barrels overhang their plots, as a real gun's does its emplacement, so that they look
    /// as heavy as they hit. The gun stands where it did; it is only drawn bigger.
    pub gun_reach: [f32; 2],
    /// How big a structure's muzzle blast is, from 0, a gun's usual flash and smoke, to 1, the
    /// T3 artillery's: a ball of fire, a cloud of smoke, and dust scoured off the ground round it.
    pub muzzle_blast: f32,
    /// Whether it stands on a concrete foundation: structures on land, but walls. False from
    /// `unit_look`; `unit_looks` sets it.
    pub apron: bool,
    /// Gun turrets drawn on their own, each turning to its weapon's aim.
    pub turrets: [Option<TurretMount>; MOUNTS],
    /// What the shells of each of its weapons look like, by the weapon's splash radius in raw
    /// `Fp` bits, which is how a shot in a snapshot is told back to the weapon that fired it.
    /// Empty from `unit_look`; `unit_looks` sets it.
    pub shots: [Option<(i32, ShotLook)>; 4],
    /// How big its artillery rounds and bombs are drawn, by its tier.
    pub shot_scale: f32,
    /// What each of its weapons fires, and from where, for telling a new shot back to the gun
    /// that fired it, which is drawn firing it. Empty from `unit_look`; `unit_looks` sets it.
    pub guns: [Option<GunLook>; 4],
    /// Whether it flies: its guns are fixed to its airframe, and are not raised to aim, but
    /// for those on turrets of their own. False from `unit_look`; `unit_looks` sets it.
    pub flies: bool,
    /// How it gets about, which decides how it is drawn moving. `Stands` from `unit_look`;
    /// `unit_looks` sets it.
    pub moves: Moves,
}

/// How a unit gets about, for drawing it moving: a vehicle's hull rides its tracks or wheels
/// over the ground (`render::ride`).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Moves {
    /// A structure, or a unit drawn without moving parts of its own.
    #[default]
    Stands,
    /// On tracks or wheels, over land.
    Drives,
    /// On legs.
    Walks,
    Hovers,
    Sails,
    Dives,
    Flies,
    /// Hangs in the air over what it fights, as a gunship does.
    Hangs,
}

/// The most turrets drawn on their own on one unit: the battleship's three, and its four
/// anti-air guns.
pub const MOUNTS: usize = 8;

/// What one of a unit's weapons fires, and from where, for telling its shots apart from its
/// other weapons'. Drawing only.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct GunLook {
    /// What its shots are in a snapshot.
    pub kind: ProjectileKind,
    /// How far its blast reaches, in raw `Fp` bits, as a shot in a snapshot carries it.
    pub splash: i32,
    /// Where it fires from, from the unit's middle, as `[right, forward]` in units.
    pub mount: [f32; 2],
    /// A shell, which a gun is raised to fire: not a missile, a bomb, or a torpedo.
    pub raised: bool,
    /// Whether the simulation turns it to aim (`UnitView::aim`). One that it does not is drawn
    /// turning to its latest shot.
    pub aims: bool,
    /// Whether the simulation rests it facing the stern.
    pub aft: bool,
}

impl GunLook {
    fn of(weapon: &WeaponDef) -> Option<Self> {
        let kind = match weapon.kind {
            WeaponKind::TacticalMissile => ProjectileKind::TacticalMissile,
            WeaponKind::StrategicMissile => ProjectileKind::StrategicMissile,
            WeaponKind::Laser => ProjectileKind::Beam,
            WeaponKind::Tractor => return None,
            WeaponKind::Shell | WeaponKind::Bomb | WeaponKind::Flak => ProjectileKind::Shell,
        };
        let raised = matches!(weapon.kind, WeaponKind::Shell | WeaponKind::Flak)
            && weapon.targets != Targets::Naval;
        Some(Self {
            kind,
            splash: weapon.splash_radius.to_bits(),
            mount: weapon.mount.map(|axis| axis.to_num::<f32>()),
            raised,
            aims: weapon.turn_rate.is_some(),
            aft: weapon.aft,
        })
    }
}

/// What a shot looks like, in flight and where it lands, by the kind of weapon that fired it.
/// Drawing only: the simulation knows nothing of it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ShotLook {
    /// A direct-fire round with no blast, from a tank, a point defense, or an anti-air gun.
    Tracer,
    /// A direct-fire shell with a small blast.
    Cannon,
    /// A lobbed artillery shell.
    Artillery,
    /// A long-range gun's shell, such as a battleship's: an artillery round with less of a bang.
    HeavyGun,
    /// A shell that bursts among aircraft.
    Flak,
    Bomb,
    Torpedo,
}

/// Direct-fire shells with a blast reaching this far, in units, are heavy guns' rounds.
const HEAVY_GUN_RANGE: i32 = 2_000;

impl ShotLook {
    /// What a weapon's shots look like, if it fires shells, flak, or bombs.
    pub fn of(weapon: &WeaponDef) -> Option<Self> {
        let blast = weapon.splash_radius > crate::math::fp::Fp::ZERO;
        match weapon.kind {
            WeaponKind::Bomb => Some(Self::Bomb),
            WeaponKind::Flak => Some(Self::Flak),
            WeaponKind::Shell => Some(match weapon.targets {
                Targets::Naval => Self::Torpedo,
                Targets::Air if blast => Self::Flak,
                Targets::Air => Self::Tracer,
                _ if weapon.artillery => Self::Artillery,
                _ if !blast => Self::Tracer,
                _ if weapon.range >= crate::math::fp::fp_int(HEAVY_GUN_RANGE) => Self::HeavyGun,
                _ => Self::Cannon,
            }),
            _ => None,
        }
    }
}

/// A shot's look and how big it is drawn.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ShotStyle {
    pub look: ShotLook,
    pub scale: f32,
    /// Fired by a Survey Directorate unit, whose rounds burn blue-white rather than orange,
    /// its guns flash clean with little smoke, and its rounds pop in a blue-white flash.
    pub survey: bool,
}

/// Shells with a blast reaching at least this far, in units, from a gun out of sight, are taken
/// for artillery.
const GUESSED_ARTILLERY_SPLASH: i32 = 60;

impl ShotStyle {
    /// What a shell fired by a unit drawn as `shooter` looks like: the look of its weapon whose
    /// blast matches the shell's. Of two that match, a torpedo only if the shell starts under
    /// water. With no shooter in sight, or no weapon that matches, a guess from its blast.
    pub fn resolve(projectile: &ProjectileView, shooter: Option<&UnitLook>, under_water: bool) -> Self {
        let mut found: Option<ShotLook> = None;
        for &(splash, look) in shooter.iter().flat_map(|shooter| shooter.shots.iter().flatten()) {
            if splash != projectile.splash {
                continue;
            }
            let fits = (look == ShotLook::Torpedo) == under_water;
            if found.is_none() || fits {
                found = Some(look);
            }
            if fits {
                break;
            }
        }
        let Some(look) = found else { return Self::guess(projectile, under_water) };
        let scale = match look {
            ShotLook::Artillery | ShotLook::Bomb => shooter.map_or(1.0, |shooter| shooter.shot_scale),
            _ => 1.0,
        };
        Self { look, scale, survey: false }
    }

    /// This look as `faction` fires it.
    pub fn of_faction(self, faction: FactionId) -> Self {
        Self { survey: style(faction) == STYLE_SURVEY, ..self }
    }

    /// A shell's look from its blast alone, for one whose gun is not in sight.
    pub fn guess(projectile: &ProjectileView, under_water: bool) -> Self {
        let look = if under_water {
            ShotLook::Torpedo
        } else if projectile.splash == 0 {
            ShotLook::Tracer
        } else if projectile.splash >= GUESSED_ARTILLERY_SPLASH << 12 {
            ShotLook::Artillery
        } else {
            ShotLook::Cannon
        };
        Self { look, scale: 1.0, survey: false }
    }
}

/// How big rounds and bombs are drawn at each tier.
fn tier_scale(tier: u8) -> f32 {
    match tier {
        0 | 1 => 0.7,
        2 => 1.0,
        _ => 1.4,
    }
}

/// A turret on a hull, drawn on its own so that it turns to its weapon's aim.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TurretMount {
    /// What it is drawn as: a gun turret (`Shape::NavalTurret`), or a laser's (`Shape::LaserTurret`).
    pub shape: Shape,
    /// Which weapon it is: 0 for the main one, then the extra ones in order.
    pub weapon: u8,
    /// Where its foot stands in the hull's box, as `[right, forward, up]`. Across and along, it
    /// is the weapon's `mount` in the blueprint, as a share of the drawn size.
    pub at: [f32; 3],
    /// It faces the stern when it has nothing to aim at, as the weapon's turret does.
    pub aft: bool,
    /// How large it is drawn, as a share of its hull's drawn size: 1 for a turret modeled at
    /// its hull's scale, as the battleship's are, less for a small gun modeled large.
    pub scale: f32,
}

/// A look's turrets, from a list of up to `MOUNTS` of them.
fn mounts<const N: usize>(list: [Option<TurretMount>; N]) -> [Option<TurretMount>; MOUNTS] {
    let mut all = [None; MOUNTS];
    all[..N].copy_from_slice(&list);
    all
}

/// The work yellow the engineers' tools glow, the same at every tier.
const ENGINEER_YELLOW: [f32; 3] = [1.00, 0.70, 0.12];

/// How far the artillery installations' guns reach past their plots (`UnitLook::gun_reach`):
/// the T2's pad is one cell, so its gun overhangs by half again; the T3's emplacement is four,
/// and its gun is modeled long within it, so it needs less. Each is drawn as much taller, the
/// T3's more to undo its emplacement's low box (its height share), and modeled low to make up,
/// so that its barrel is as long raised as laid flat.
const T2_ARTILLERY_GUN_REACH: [f32; 2] = [1.55, 1.55];
const T3_ARTILLERY_GUN_REACH: [f32; 2] = [1.3, 1.3 / T3_ARTILLERY_HEIGHT_SHARE];
const T3_ARTILLERY_HEIGHT_SHARE: f32 = 0.6;

/// Maps a blueprint to its look. Unknown keys fall back to a plain cube.
pub fn unit_look(key: &str) -> UnitLook {
    let look = |shape, tint, height_share| UnitLook {
        shape,
        tint,
        height_share,
        base: None,
        size: 0.0,
        length: 0.0,
        gun_reach: [1.0, 1.0],
        muzzle_blast: 0.0,
        apron: false,
        turrets: [None; MOUNTS],
        shots: [None; 4],
        shot_scale: 1.0,
        guns: [None; 4],
        flies: false,
        moves: Moves::Stands,
    };
    let turret = |weapon, at, aft| {
        Some(TurretMount {
            shape: Shape::NavalTurret,
            weapon,
            at,
            aft,
            scale: 1.0,
        })
    };
    let laser = |weapon, at, aft| {
        Some(TurretMount {
            shape: Shape::LaserTurret,
            weapon,
            at,
            aft,
            scale: 1.0,
        })
    };
    let mount = |shape, weapon, at, aft, scale| {
        Some(TurretMount {
            shape,
            weapon,
            at,
            aft,
            scale,
        })
    };
    // A ship's gun, drawn as large as its ship's own was modeled on its hull.
    let deck_gun =
        |weapon, at, aft, radius: f32| mount(Shape::DeckGun, weapon, at, aft, radius / 0.1);
    // A ship's anti-air gun or SAM rack, the same size in the world on every ship, by how long
    // the ship is drawn.
    let ship_mount = |shape, weapon, at, length: f32| {
        let size = if shape == Shape::ShipSam {
            super::meshes::SHIP_SAM_SIZE
        } else {
            super::meshes::SHIP_ANTI_AIR_SIZE
        };
        mount(
            shape,
            weapon,
            at,
            false,
            size / length / super::meshes::SHIP_MOUNT_SHARE,
        )
    };
    match key {
        "command_rig" => UnitLook { base: Some(Shape::CommanderLegs), ..look(Shape::Commander, Some([1.00, 1.00, 1.00]), 1.0) },
        "field_rig" => UnitLook { base: Some(Shape::FieldRigLegs), ..look(Shape::FieldRig, Some([0.70, 0.75, 0.85]), 1.0) },
        "rig_yard" => look(Shape::RigYard, Some([0.55, 0.60, 1.00]), 0.6),
        "geothermal_plant" => look(Shape::GeothermalPlant, Some([0.85, 0.60, 0.25]), 0.7),
        "mass_fabricator" => look(Shape::Fabricator, Some([0.40, 0.95, 0.85]), 1.0),
        "mass_fabricator_t3" => look(Shape::FabricatorT3, Some([0.70, 0.45, 1.00]), 0.8),
        // About their bodies' size, as the T1 Engineer is drawn, which puts the T3 Engineer at
        // about twice the T1's footprint (Cody, 2026-12-07: it was drawn 33 long, more than three
        // times the T1's footprint, and looked huge). The T3's 25, a little under its body's 26,
        // keeps it apart from the Heavy Tank from above.
        "t2_engineer" => UnitLook { base: Some(Shape::EngineerHull), ..look(Shape::EngineerT2, Some(ENGINEER_YELLOW), 1.0) },
        "t3_engineer" => UnitLook { base: Some(Shape::EngineerHull), length: 25.0, ..look(Shape::EngineerT3, Some(ENGINEER_YELLOW), 1.0) },
        "land_factory_t3" => look(Shape::FactoryT3, Some([0.10, 0.10, 0.20]), 0.85),
        "t1_engineer" => UnitLook {
            base: Some(Shape::EngineerHull),
            ..look(Shape::Engineer, Some(ENGINEER_YELLOW), 1.0)
        },
        "t1_light_walker" => UnitLook {
            base: Some(Shape::BotLegs),
            ..look(Shape::Bot, Some([0.78, 0.70, 0.50]), 1.0)
        },
        "t1_land_scout" => UnitLook {
            length: 14.0,
            turrets: mounts([mount(Shape::PintleGun, 0, [0.0, 0.03, -0.12], false, 0.35)]),
            ..look(Shape::LandScout, Some([0.75, 0.95, 1.00]), 1.0)
        },
        "t1_medium_tank" => UnitLook {
            base: Some(Shape::TankHull),
            ..look(Shape::Tank, Some([0.80, 0.85, 0.70]), 1.0)
        },
        "t2_grenadier_walker" => UnitLook {
            base: Some(Shape::BotLegs),
            ..look(Shape::GrenadierWalker, Some([0.72, 0.58, 0.40]), 1.0)
        },
        "t2_mobile_shield" => UnitLook {
            base: Some(Shape::ShieldCarrier),
            length: 15.0,
            ..look(Shape::ShieldEmitter, Some([0.55, 0.85, 1.00]), 1.0)
        },
        "t2_combat_engineer" => UnitLook {
            base: Some(Shape::CombatEngineerHull),
            length: 19.0,
            turrets: mounts([mount(Shape::PintleGun, 0, [0.3, 0.12, -0.17], false, 0.5)]),
            ..look(Shape::Engineer, Some([0.95, 0.32, 0.22]), 1.0)
        },
        "t3_heavy_walker" => UnitLook {
            base: Some(Shape::HeavyWalkerLegs),
            ..look(Shape::HeavyWalker, Some([0.58, 0.46, 0.36]), 1.0)
        },
        "t3_siege_walker" => UnitLook {
            base: Some(Shape::BotLegs),
            ..look(Shape::SiegeWalker, Some([0.70, 0.70, 0.75]), 1.0)
        },
        "t2_torpedo_boat" => UnitLook {
            length: 24.0,
            ..look(Shape::TorpedoBoat, Some([0.90, 0.78, 0.30]), 0.5)
        },
        "t3_heavy_point_defense" => UnitLook {
            base: Some(Shape::HeavyDefenseBase),
            ..look(Shape::HeavyPointDefense, Some([0.95, 0.35, 0.30]), 1.0)
        },
        "t3_heavy_shield" => look(Shape::ShieldGeneratorT3, Some([0.45, 0.70, 1.00]), 0.9),
        "wall" => look(Shape::Wall, Some([0.70, 0.70, 0.70]), 0.9),
        "t1_light_transport" => look(Shape::Transport, Some([0.85, 0.80, 0.60]), 1.0),
        "t2_transport" => UnitLook {
            turrets: mounts([mount(Shape::ChinTurret, 0, [0.0, 0.34, -0.08], false, 0.3)]),
            ..look(Shape::TransportT2, Some([0.70, 0.75, 0.80]), 1.0)
        },
        "t3_heavy_transport" => UnitLook {
            turrets: mounts([
                mount(Shape::ChinTurret, 0, [0.0, 0.36, -0.08], false, 0.35),
                mount(Shape::DorsalTurret, 1, [0.0, 0.14, 0.13], false, 0.25),
            ]),
            ..look(Shape::TransportT3, Some([0.55, 0.60, 0.75]), 1.0)
        },
        "t1_light_artillery" => UnitLook { base: Some(Shape::ArtilleryHull), length: 22.0, ..look(Shape::Artillery, Some([0.74, 0.66, 0.52]), 1.0) },
        "t2_heavy_tank" => UnitLook { base: Some(Shape::HeavyTankHull), length: 26.0, ..look(Shape::HeavyTank, Some([0.62, 0.52, 0.48]), 1.0) },
        "t2_assault_hovercraft" => UnitLook { base: Some(Shape::HoverHull), ..look(Shape::Tank, Some([0.45, 0.65, 0.75]), 1.0) },
        "land_factory_t1" => look(Shape::Factory, Some([0.35, 0.35, 0.45]), 0.55),
        "land_factory_t2" => look(Shape::FactoryT2, Some([0.20, 0.20, 0.30]), 0.7),
        "mass_extractor" => look(Shape::Extractor, Some([0.10, 0.95, 0.75]), 0.8),
        "mass_extractor_t2" => look(Shape::ExtractorT2, Some([0.10, 0.75, 0.95]), 1.0),
        "mass_extractor_t3" => look(Shape::ExtractorT3, Some([0.55, 0.40, 1.00]), 1.2),
        "power_generator" => look(Shape::Generator, Some([1.00, 0.95, 0.75]), 1.2),
        "mass_storage" => look(Shape::Storage, Some([0.60, 0.90, 0.60]), 0.65),
        "energy_storage" => look(Shape::EnergyStorage, Some([1.00, 0.90, 0.40]), 0.65),
        "t2_artillery" => UnitLook { base: Some(Shape::ArtilleryPad), gun_reach: T2_ARTILLERY_GUN_REACH, muzzle_blast: 0.5, ..look(Shape::ArtilleryGun, Some([0.70, 0.62, 0.50]), 1.0) },
        "t3_artillery" => UnitLook { base: Some(Shape::ArtilleryEmplacement), gun_reach: T3_ARTILLERY_GUN_REACH, muzzle_blast: 1.0, ..look(Shape::ArtilleryGunT3, Some([0.46, 0.40, 0.34]), T3_ARTILLERY_HEIGHT_SHARE) },
        "t3_mobile_artillery" => UnitLook { base: Some(Shape::CasemateHull), length: 30.0, ..look(Shape::HeavyArtillery, Some([0.55, 0.45, 0.35]), 1.0) },
        "radar" => look(Shape::Radar, Some([0.40, 0.90, 0.55]), 1.3),
        "deep_scan_array" => look(Shape::DeepScan, Some([0.75, 0.55, 1.00]), 1.2),
        "stealth_field_generator" => look(Shape::StealthGenerator, Some([0.30, 0.30, 0.35]), 1.2),
        "shield_generator" => look(Shape::ShieldGenerator, Some([0.55, 0.85, 1.00]), 1.0),
        "tactical_missile_launcher" => look(Shape::MissileLauncher, Some([0.85, 0.85, 0.80]), 0.9),
        "tactical_missile_defense" => look(Shape::MissileDefense, Some([1.00, 0.55, 0.45]), 1.2),
        "strategic_missile_launcher" => look(Shape::NukeSilo, Some([1.00, 0.90, 0.30]), 0.5),
        "strategic_missile_defense" => look(Shape::StrategicInterceptorSilo, Some([0.95, 0.95, 0.95]), 0.7),
        "air_factory" => look(Shape::AirFactory, Some([0.45, 0.60, 0.80]), 0.5),
        "airfield" => look(Shape::Airfield, Some([0.70, 0.80, 0.90]), 0.5),
        "naval_factory" => look(Shape::NavalFactory, Some([0.35, 0.45, 0.55]), 0.5),
        // Its gun on the foredeck, and its anti-air gun behind the bridge.
        "t1_frigate" => UnitLook {
            turrets: mounts([
                deck_gun(0, [0.0, 0.2, -0.16], false, 0.055),
                ship_mount(Shape::ShipAntiAir, 1, [0.0, -0.14, -0.02], 28.0),
            ]),
            ..look(Shape::Frigate, Some([0.45, 0.62, 0.28]), 0.5)
        },
        "t1_attack_sub" => UnitLook {
            turrets: mounts([deck_gun(1, [0.0, 0.29, -0.25], false, 0.035)]),
            ..look(Shape::Submarine, Some([0.10, 0.20, 0.30]), 0.3)
        },
        "t2_escort_corvette" => UnitLook {
            length: 30.0,
            ..look(Shape::EscortCorvette, Some([0.55, 0.85, 1.00]), 0.5)
        },
        "t3_missile_sub" => UnitLook {
            // A little longer than the Attack Submarine's 24 (the design owner's, 2026-12-07).
            length: 32.0,
            ..look(Shape::MissileSubmarine, Some([0.05, 0.10, 0.20]), 0.35)
        },
        "t2_mobile_missile_launcher" => UnitLook {
            base: Some(Shape::MissileTruck),
            length: 26.0,
            ..look(Shape::MissileRack, Some([0.80, 0.80, 0.70]), 1.0)
        },
        "t2_torpedo_bomber" => UnitLook {
            length: 26.0,
            ..look(Shape::TorpedoBomber, Some([0.40, 0.55, 0.70]), 0.55)
        },
        "t1_sonar" => look(Shape::Sonar, Some([0.30, 0.60, 0.90]), 1.0),
        "t2_sonar" => look(Shape::SonarT2, Some([0.20, 0.45, 0.85]), 1.2),
        "t3_sonar" => look(Shape::SonarT3, Some([0.15, 0.35, 0.80]), 1.45),
        "t1_torpedo_launcher" => UnitLook {
            base: Some(Shape::PointDefenseBase),
            ..look(Shape::TorpedoLauncher, Some([0.20, 0.68, 0.56]), 0.7)
        },
        "t2_torpedo_launcher" => UnitLook {
            base: Some(Shape::PointDefenseBase),
            ..look(Shape::TorpedoLauncherT2, Some([0.14, 0.55, 0.44]), 0.8)
        },
        // A gun forward and one aft, and its anti-air gun behind the bridge.
        "t2_destroyer" => UnitLook {
            length: 46.0,
            turrets: mounts([
                deck_gun(0, [0.0, 0.28, -0.16], false, 0.046),
                deck_gun(1, [0.0, -0.39, -0.2], true, 0.046),
                ship_mount(Shape::ShipAntiAir, 2, [0.0, -0.04, -0.03], 46.0),
            ]),
            ..look(Shape::Destroyer, Some([0.12, 0.30, 0.62]), 0.5)
        },
        // A gun on the bow, and its SAM rack on the quarterdeck.
        "t2_cruiser" => UnitLook {
            turrets: mounts([
                deck_gun(1, [0.0, 0.36, -0.16], false, 0.045),
                ship_mount(Shape::ShipSam, 2, [0.0, -0.36, -0.2], 40.0),
            ]),
            ..look(Shape::Cruiser, Some([1.00, 1.00, 1.00]), 0.5)
        },
        // Two turrets forward, the second firing over the first, and one aft, and four anti-air
        // guns, two each side of the tower, all one weapon.
        "t3_battleship" => UnitLook {
            turrets: mounts([
                turret(0, [0.0, 0.304, -0.16], false),
                turret(1, [0.0, 0.109, -0.11], false),
                turret(2, [0.0, -0.337, -0.2], true),
                ship_mount(Shape::ShipAntiAir, 3, [-0.14, -0.17, -0.2], 92.0),
                ship_mount(Shape::ShipAntiAir, 3, [-0.14, -0.05, -0.2], 92.0),
                ship_mount(Shape::ShipAntiAir, 3, [0.14, -0.17, -0.2], 92.0),
                ship_mount(Shape::ShipAntiAir, 3, [0.14, -0.05, -0.2], 92.0),
            ]),
            ..look(Shape::Battleship, Some([0.04, 0.04, 0.07]), 0.6)
        },
        // A laser turret on the forecastle and one on the quarterdeck, where the blueprint mounts them.
        "t3_battlecruiser" => UnitLook {
            length: 86.0,
            turrets: mounts([
                laser(0, [0.0, 27.0 / 86.0, -0.16], false),
                laser(1, [0.0, -31.0 / 86.0, -0.2], true),
            ]),
            ..look(Shape::Battlecruiser, Some([0.62, 0.56, 0.48]), 0.55)
        },
        "naval_factory_t2" => look(Shape::NavalFactoryT2, Some([0.25, 0.35, 0.45]), 0.6),
        "naval_factory_t3" => look(Shape::NavalFactoryT3, Some([0.15, 0.22, 0.32]), 0.7),
        "naval_factory_t2_support" => look(Shape::NavalFactoryT2Support, Some([0.64, 0.58, 0.44]), 0.55),
        "naval_factory_t3_support" => look(Shape::NavalFactoryT3Support, Some([0.50, 0.44, 0.32]), 0.65),
        "land_factory_t2_support" => look(Shape::FactoryT2Support, Some([0.62, 0.55, 0.40]), 0.62),
        "land_factory_t3_support" => look(Shape::FactoryT3Support, Some([0.48, 0.42, 0.30]), 0.78),
        "air_factory_t2_support" => look(Shape::AirFactoryT2Support, Some([0.66, 0.60, 0.46]), 0.58),
        "air_factory_t3_support" => look(Shape::AirFactoryT3Support, Some([0.52, 0.46, 0.34]), 0.72),
        "power_generator_t2" => look(Shape::GeneratorT2, Some([1.00, 0.88, 0.62]), 1.0),
        "power_generator_t3" => look(Shape::GeneratorT3, Some([1.00, 0.69, 0.33]), 1.25),
        "radar_t2" => look(Shape::RadarT2, Some([0.50, 0.95, 0.75]), 1.45),
        "t2_point_defense" => UnitLook { base: Some(Shape::PointDefenseBaseT2), ..look(Shape::PointDefenseT2, Some([0.85, 0.30, 0.65]), 1.0) },
        "air_factory_t2" => look(Shape::AirFactoryT2, Some([0.30, 0.45, 0.65]), 0.65),
        "air_factory_t3" => look(Shape::AirFactoryT3, Some([0.15, 0.25, 0.45]), 0.8),
        "t2_gunship" => UnitLook {
            turrets: mounts([mount(Shape::ChinTurret, 0, [0.0, 0.32, -0.24], false, 0.35)]),
            ..look(Shape::Gunship, Some([0.52, 0.66, 0.46]), 0.6)
        },
        "t3_heavy_gunship" => UnitLook {
            turrets: mounts([
                mount(Shape::ChinTurret, 0, [0.0, 0.3, -0.26], false, 0.35),
                mount(Shape::DorsalTurret, 1, [0.0, -0.02, 0.02], false, 0.225),
            ]),
            ..look(Shape::HeavyGunship, Some([0.20, 0.20, 0.25]), 0.6)
        },
        "t3_spy_plane" => look(Shape::SpyPlane, Some([0.30, 0.30, 0.35]), 0.5),
        "t3_air_superiority" => UnitLook { length: 28.0, ..look(Shape::AirSuperiority, Some([0.95, 0.95, 1.00]), 0.5) },
        // The largest aircraft with wings, longer and wider than even the heavy transport.
        "t3_strategic_bomber" => UnitLook { length: 44.0, ..look(Shape::StrategicBomber, Some([0.50, 0.52, 0.38]), 0.5) },
        "t2_fighter_bomber" => look(Shape::FighterBomber, Some([0.85, 0.70, 0.55]), 0.55),
        "t2_flak" => UnitLook { base: Some(Shape::FlakPit), ..look(Shape::FlakGun, Some([0.35, 0.75, 0.95]), 1.0) },
        "t2_mobile_flak" => UnitLook { base: Some(Shape::FlakHull), length: 23.0, ..look(Shape::FlakTurret, Some([0.22, 0.70, 0.98]), 1.0) },
        "t3_sam" => UnitLook { base: Some(Shape::SamOutriggers), ..look(Shape::SamLauncher, Some([0.15, 0.72, 1.00]), 1.1) },
        "t1_air_scout" => look(Shape::Scout, Some([0.85, 0.90, 0.95]), 0.5),
        "t1_interceptor" => look(Shape::Aircraft, Some([0.86, 0.88, 0.78]), 0.5),
        "t1_bomber" => look(Shape::Bomber, Some([0.82, 0.72, 0.52]), 0.6),
        "t1_aa_turret" => UnitLook { base: Some(Shape::AntiAirMount), ..look(Shape::AntiAirGun, Some([0.35, 0.75, 0.95]), 0.9) },
        "t1_mobile_aa" => UnitLook { base: Some(Shape::WheeledHull), length: 19.0, ..look(Shape::TruckAntiAir, Some([0.30, 0.78, 0.98]), 1.0) },
        "t1_point_defense" => UnitLook { base: Some(Shape::PointDefenseBase), ..look(Shape::PointDefense, Some([0.75, 0.25, 0.85]), 0.9) },
        // An experimental is drawn as a placeholder until its designer has a model made for it
        // (2026-12-05): a walker's body on heavy legs on land, a battleship's hull at sea, in a
        // warning red, at its own size.
        _ => match crate::experimentals::spec(key) {
            Some(spec) if spec.domain == "navy" => look(Shape::Battleship, Some(EXPERIMENTAL_RED), 0.6),
            Some(_) => UnitLook { base: Some(Shape::HeavyWalkerLegs), ..look(Shape::SiegeWalker, Some(EXPERIMENTAL_RED), 1.0) },
            None => look(Shape::Cube, None, 0.6),
        },
    }
}

/// What a placeholder experimental's glowing parts are tinted.
const EXPERIMENTAL_RED: [f32; 3] = [0.95, 0.22, 0.12];

/// Per-blueprint looks, indexed by raw blueprint id.
pub fn unit_looks(blueprints: &BlueprintDb) -> Vec<UnitLook> {
    blueprints
        .iter()
        .map(|unit| {
            let look = unit_look(&unit.key);
            let mut shots = [None; 4];
            let mut guns = [None; 4];
            for (slot, weapon) in shots
                .iter_mut()
                .zip(unit.weapon.iter().chain(&unit.extra_weapons))
            {
                *slot = ShotLook::of(weapon).map(|look| (weapon.splash_radius.to_bits(), look));
            }
            // By the weapon's index, as the simulation counts them: the main one, then the extra ones.
            for (gun, weapon) in guns.iter_mut().zip(
                std::iter::once(unit.weapon.as_ref()).chain(unit.extra_weapons.iter().map(Some)),
            ) {
                *gun = weapon.and_then(GunLook::of);
            }
            let moves = if unit.is_structure() {
                Moves::Stands
            } else if let Some(flight) = &unit.flight {
                if flight.hovers {
                    Moves::Hangs
                } else {
                    Moves::Flies
                }
            } else {
                match unit.movement {
                    _ if look.base.is_some_and(Shape::walks) => Moves::Walks,
                    MoveClass::Land => Moves::Drives,
                    MoveClass::Seabed => Moves::Walks,
                    MoveClass::Hover => Moves::Hovers,
                    MoveClass::Naval => Moves::Sails,
                    MoveClass::Submarine => Moves::Dives,
                    MoveClass::Air => Moves::Flies,
                }
            };
            UnitLook {
                guns,
                moves,
                flies: unit.flight.is_some(),
                size: if look.length > 0.0 {
                    look.length
                } else {
                    unit.radius.to_num::<f32>() * 2.0
                },
                apron: unit.is_structure() && !unit.on_water && look.shape != Shape::Wall,
                shots,
                shot_scale: tier_scale(unit.tier),
                ..look
            }
        })
        .collect()
}

/// Units with no heading yet face the middle of the map.
const fn default_heading(team: Team) -> [f32; 2] {
    match team {
        Team::Blue => [FRAC_1_SQRT_2, FRAC_1_SQRT_2],
        Team::Red => [-FRAC_1_SQRT_2, -FRAC_1_SQRT_2],
    }
}

/// Turns a heading a step towards a direction, given as a vector of any length.
fn turn_towards(heading: &mut [f32; 2], dx: f64, dy: f64) {
    // By angle, because blending two vectors never leaves a heading exactly opposite the target.
    let length = dx.hypot(dy);
    let target = [(dx / length) as f32, (dy / length) as f32];
    let cross = heading[0] * target[1] - heading[1] * target[0];
    let dot = heading[0] * target[0] + heading[1] * target[1];
    let (sin, cos) = (cross.atan2(dot) * HEADING_BLEND).sin_cos();
    let turned = [heading[0] * cos - heading[1] * sin, heading[0] * sin + heading[1] * cos];
    let size = turned[0].hypot(turned[1]);
    *heading = [turned[0] / size, turned[1] / size];
}

/// Turns a unit towards what it is working on, or else towards `rest` if given, or else the
/// way it moved this tick. A unit that stops keeps its facing.
fn update_heading(headings: &mut Headings, unit: &UnitView, before: Option<&UnitView>, work: Option<&WorkLinkView>, rest: Option<[f32; 2]>) -> [f32; 2] {
    let heading = headings.entry(unit.id).or_insert_with(|| default_heading(unit.team));
    if let Some(work) = work {
        let (dx, dy) = (f64::from(work.target[0] - unit.x), f64::from(work.target[1] - unit.y));
        if dx != 0.0 || dy != 0.0 {
            turn_towards(heading, dx, dy);
        }
    } else if let Some(rest) = rest {
        turn_towards(heading, f64::from(rest[0]), f64::from(rest[1]));
    } else if let Some(before) = before {
        let (dx, dy) = (f64::from(unit.x - before.x), f64::from(unit.y - before.y));
        if dx * dx + dy * dy > HEADING_MIN_MOVE_SQUARED {
            turn_towards(heading, dx, dy);
        }
    }
    *heading
}

/// A raw unit vector as one for drawing, or `None` for zero.
fn unit_vector(raw: [i32; 2]) -> Option<[f32; 2]> {
    if raw == [0, 0] {
        return None;
    }
    let (x, y) = (f64::from(raw[0]), f64::from(raw[1]));
    let length = x.hypot(y);
    Some([(x / length) as f32, (y / length) as f32])
}

/// The body's facing from the simulation, turned smoothly between ticks.
fn body_facing(unit: &UnitView, before: Option<&UnitView>, alpha: f64) -> Option<[f32; 2]> {
    turned(unit.facing, before.map(|before| before.facing), alpha)
}

/// A raw unit vector from the simulation, turned smoothly between ticks from `before`. Zero is
/// no direction.
fn turned(now: [i32; 2], before: Option<[i32; 2]>, alpha: f64) -> Option<[f32; 2]> {
    if now == [0, 0] {
        return None;
    }
    let from = before.filter(|before| *before != [0, 0]).unwrap_or(now);
    let (now, from) = ([f64::from(now[0]), f64::from(now[1])], [f64::from(from[0]), f64::from(from[1])]);
    let blended = [from[0] + (now[0] - from[0]) * alpha, from[1] + (now[1] - from[1]) * alpha];
    let length = blended[0].hypot(blended[1]);
    // Turning right round in one tick passes through nothing, so use where it ends up.
    let [x, y] = if length > 1.0 { blended } else { now };
    let length = x.hypot(y);
    Some([(x / length) as f32, (y / length) as f32])
}

/// Where each of a look's turrets is drawn on its hull, drawn at `center` as large as `extent`
/// and facing `body`: its middle, and which way it faces. `aim` gives a weapon's aim, if it has
/// one; a turret without rests facing the bow, or the stern.
fn mounted_turrets(
    look: &UnitLook,
    center: [f64; 3],
    extent: [f32; 3],
    body: [f32; 2],
    aim: impl Fn(u8) -> Option<[f32; 2]>,
) -> impl Iterator<Item = (Shape, [f64; 3], [f32; 2], [f32; 3])> {
    look.turrets.into_iter().flatten().map(move |mount| {
        let [right, forward, up] = mount.at;
        // To the right of a hull facing (x, y) is (y, -x).
        let (across, along) = (f64::from(right * extent[0]), f64::from(forward * extent[1]));
        let (x, y) = (f64::from(body[0]), f64::from(body[1]));
        let at = [
            center[0] + across * y + along * x,
            center[1] - across * x + along * y,
            center[2] + f64::from(up * extent[2]),
        ];
        let rest = if mount.aft {
            [-body[0], -body[1]]
        } else {
            body
        };
        (
            mount.shape,
            at,
            aim(mount.weapon).unwrap_or(rest),
            extent.map(|axis| axis * mount.scale),
        )
    })
}

/// Where a laser's beam is drawn leaving a unit: the lens of the laser turret it was fired
/// from, the one nearest `from`, turned towards `to`. The simulation fires every weapon from the
/// top of its unit, for what the ground hides from it, which is far above a turret on a deck: a
/// beam drawn from there would hang in the air beside the gun. `from` itself if the unit has no
/// laser turret drawn.
pub(super) fn laser_muzzle(look: &UnitLook, unit: &UnitView, from: [f64; 3], to: [f64; 3]) -> [f64; 3] {
    let Some((_, foot)) = laser_turret(look, unit, from) else { return from };
    let (dx, dy) = (to[0] - foot[0], to[1] - foot[1]);
    let length = dx.hypot(dy).max(1e-6);
    let (forward, up) = (f64::from(super::meshes::LASER_LENS[0] * look.size), f64::from(super::meshes::LASER_LENS[1] * look.size));
    [foot[0] + dx / length * forward, foot[1] + dy / length * forward, foot[2] + up]
}

/// The laser turret on a unit that a beam leaving `from` was fired by, the one nearest it: which
/// weapon it is, and where its foot stands in the world.
fn laser_turret(look: &UnitLook, unit: &UnitView, from: [f64; 3]) -> Option<(u8, [f64; 3])> {
    let center = [f64::from(unit.x) * RAW_TO_WORLD, f64::from(unit.y) * RAW_TO_WORLD, f64::from(unit.z) * RAW_TO_WORLD];
    let body = unit_vector(unit.facing).unwrap_or(NORTH);
    mounted_turrets(look, center, [look.size; 3], body, |_| None)
        .zip(look.turrets.into_iter().flatten())
        .filter(|((shape, _, _, _), _)| *shape == Shape::LaserTurret)
        .map(|((_, foot, _, _), mount)| (mount.weapon, foot))
        .min_by(|(_, first), (_, second)| {
            (first[0] - from[0])
                .hypot(first[1] - from[1])
                .total_cmp(&(second[0] - from[0]).hypot(second[1] - from[1]))
        })
}

/// Which way a unit's weapon aims, as the simulation has it: 0 for the main weapon, then its
/// extra ones. Zero for one that does not swivel.
fn weapon_aim(unit: &UnitView, weapon: u8) -> [i32; 2] {
    match weapon {
        0 => unit.aim,
        extra => unit.extra_aims.get(usize::from(extra) - 1).copied().unwrap_or([0, 0]),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_unit_instances(
    previous: &[UnitView],
    current: &[UnitView],
    alpha: f64,
    eye: [f64; 3],
    selected: &[SimId],
    looks: &[UnitLook],
    work: &[WorkLinkView],
    palette: &Palette,
    motion: &mut Motion,
    out: &mut InstanceBatches,
) {
    let time = motion.time;
    let mut next_selected = 0;
    let mut next_work = 0;
    motion.tool_tips.clear();
    motion.bays.clear();
    merge_by_id(
        previous,
        current,
        |unit| unit.id,
        |before, unit| {
            let now = [unit.x, unit.y, unit.z];
            let from = before.map_or(now, |before| [before.x, before.y, before.z]);
            while next_selected < selected.len() && selected[next_selected] < unit.id {
                next_selected += 1;
            }
            let is_selected = selected.get(next_selected) == Some(&unit.id);
            while next_work < work.len() && work[next_work].builder < unit.id {
                next_work += 1;
            }
            let working_on = work.get(next_work).filter(|link| link.builder == unit.id);
            // The color its player was given, or with ally colors shared, its team's or the allies'.
            let color = palette.unit(unit.team, unit.owner, unit.ally).trim;
            // A faction draws its own models in place of the shared ones, where it has them.
            let shared = looks.get(usize::from(unit.blueprint));
            let faction_look;
            let look = if style(unit.faction) == STYLE_SURVEY {
                faction_look = shared.map(|look| UnitLook {
                    shape: look.shape.survey_shape(),
                    base: look.base.map(Shape::survey_shape),
                    turrets: look.turrets.map(|mount| mount.map(|mount| TurretMount { shape: mount.shape.survey_shape(), ..mount })),
                    ..*look
                });
                faction_look.as_ref()
            } else {
                shared
            };
            let tint = look.and_then(|look| look.tint);
            let hull = hull_color(unit.faction);
            let glow = glowing(tint.unwrap_or(color));
            let shape = look.map_or(Shape::Cube, |look| look.shape);
            let size = (f64::from(unit.radius) * RAW_TO_WORLD * 2.0) as f32;
            let mut center = interpolate(from, now, alpha);
            // A unit on the ground stands on it as drawn, where it is graded round a structure.
            if !unit.is_structure && look.is_some_and(|look| matches!(look.moves, Moves::Drives | Moves::Walks | Moves::Hovers | Moves::Stands)) {
                let shift = motion.graded_by(center[0], center[1]);
                let on_ground = motion.ground.as_ref().is_some_and(|ground| center[2] - f64::from(unit.radius) * RAW_TO_WORLD - ground.height_at(center[0], center[1]) < GROUNDED_WITHIN);
                if shift != 0.0 && on_ground && motion.water.is_none_or(|water| center[2] - f64::from(unit.radius) * RAW_TO_WORLD > water) {
                    center[2] += shift;
                }
            }
            // An aircraft just made lifts off its factory's bay floor, rather than appearing over it.
            if look.is_some_and(|look| matches!(look.moves, Moves::Flies | Moves::Hangs)) {
                if before.is_none() && !motion.lifts.contains_key(&unit.id) {
                    if let Some(bay) = motion.bays.iter().find(|bay| (center[0] - bay.at[0]).hypot(center[1] - bay.at[1]) <= bay.reach) {
                        let from = [bay.at[0], bay.at[1], bay.floor + f64::from(size) * 0.25];
                        motion.lifts.insert(unit.id, Lift { from, start: time });
                    }
                }
                if let Some(lift) = motion.lifts.get(&unit.id).copied() {
                    let share = (time - lift.start) / LIFT_OFF_SECONDS;
                    if share >= 1.0 {
                        motion.lifts.remove(&unit.id);
                    } else {
                        center = lifting(lift.from, center, share);
                    }
                }
            }
            // Guns kick back as they fire, and working lights pulse.
            let pulse = if unit.working {
                (1.0 - WORK_DIP * (0.5 + 0.5 * (time * WORK_PULSES * std::f64::consts::TAU).sin()))
                    as f32
            } else {
                0.0
            };
            // A silo's action is how far open its doors are.
            let action = if look.is_some_and(|look| look.shape.has_doors()) {
                byte(motion.doors(unit.id, alpha))
            } else {
                byte(motion.recoil(unit.id).max(pulse))
            };
            // Spinning parts turn with time, each unit a little apart from the next.
            let spin = look
                .and_then(|look| look.shape.spin_rate())
                .map_or(0, |rate| {
                    byte(((time * f64::from(rate) + f64::from(unit.id.0) * 0.618) % 1.0) as f32)
                });
            let numbered = marks(unit);
            let animated = |mut instance: UnitInstanceRaw, phase: u8| {
                instance.hull[3] = phase;
                instance.glow[3] = action;
                instance.marks = numbered;
                instance
            };
            if is_selected {
                // Selection is shown on the ground, so that the unit keeps its own colors.
                let radius = f64::from(unit.radius) * RAW_TO_WORLD;
                let foot = [center[0], center[1], center[2] - radius + SELECTION_LIFT];
                let (marker, scale) = if unit.is_structure {
                    (Shape::SelectionBox, 1.12)
                } else {
                    (Shape::SelectionRing, 1.4)
                };
                let width = size * scale;
                out.push(
                    marker,
                    instance(
                        foot,
                        [width, width, SELECTION_THICKNESS],
                        NORTH,
                        SELECTED,
                        NO_ICON,
                        eye,
                    ),
                );
            }
            if unit.is_structure {
                // Drawn a little inside its footprint, on a foundation as wide as all of it, so that
                // a strip of floor shows between neighbors, where adjacency wiring runs. Walls fill
                // theirs, to join up.
                let footprint = size;
                // On a slope it stands level, on top of its foundation, which reaches from the highest
                // ground under it down below the lowest, rather than sinking into the hill on one side.
                let half = f64::from(footprint) * 0.5 * f64::from(APRON_WIDTH);
                let slab = motion.ground_under(center[0], center[1], half);
                if let Some((_, high)) = slab {
                    let foot = center[2] - f64::from(unit.radius) * RAW_TO_WORLD;
                    center[2] += (high - foot).max(0.0);
                }
                let size = if shape == Shape::Wall {
                    footprint
                } else {
                    footprint * STRUCTURE_SHARE
                };
                // A structure rises from the ground as it is built, and looks unfinished until then.
                let built = f32::from(unit.built_permille) / 1000.0;
                let height_share = look.map_or(0.6, |look| look.height_share);
                // The Directorate's is not built up but raised whole out of the ground, through a
                // ring of light, rather than in scaffolding (Cody, 2026-12-11): drawn its full
                // height, sunk by what is still to come.
                let surveyed = style(unit.faction) == STYLE_SURVEY;
                let raised = surveyed && unit.built_permille < 1000;
                let height = if raised { size * height_share } else { size * height_share * (0.25 + 0.75 * built) };
                center[2] += f64::from(height - footprint) * 0.5;
                let sunk = if raised { f64::from(height * (1.0 - (RAISE_FROM + (1.0 - RAISE_FROM) * built))) } else { 0.0 };
                if let (Some(floor), true) = (shape.bay_floor(), unit.built_permille >= 1000) {
                    let ground = center[2] - f64::from(height) * 0.5;
                    motion.bays.push(Bay { at: [center[0], center[1]], reach: f64::from(footprint) * 0.5, floor: ground + f64::from(height * floor) });
                }
                let shade = 0.55 + 0.45 * built;
                let (trim, hull) = (
                    color.map(|channel| channel * shade),
                    hull.map(|channel| channel * shade),
                );
                // One remembered out of sight is faded: darker, its team color half grey, and unlit.
                let (trim, hull) = if unit.remembered {
                    (remembered_color(trim), remembered_color(hull))
                } else {
                    (trim, hull)
                };
                // Its foundation and scaffolding too.
                let color = if unit.remembered {
                    remembered_color(color)
                } else {
                    color
                };
                // Nothing glows until it is finished.
                let glow = if unit.built_permille >= 1000 && !unit.remembered {
                    glow
                } else {
                    hull
                };
                // A structure's base stays put, and its gun, if any, turns to aim. Far off, where it
                // is only a dot, one box draws it.
                // A gun the simulation does not turn, such as a missile launcher's, turns to its latest shot.
                let aim = match unit_vector(unit.aim) {
                    Some(aim) => aim,
                    None if look.is_some_and(|look| look.guns[0].is_some_and(|gun| !gun.aims))
                        && unit.built_permille >= 1000 =>
                    {
                        motion.swing(unit.id, 0, NORTH)
                    }
                    // A dock's slip runs north and south, the way its ships face and leave.
                    None if is_dock(shape) => EAST,
                    None => NORTH,
                };
                // A gun drawn taller than its box still stands on the same ground.
                let [along, up] = look.map_or([1.0, 1.0], |look| look.gun_reach);
                let gun_center = [center[0], center[1], center[2] + f64::from(height * (up - 1.0)) * 0.5 - sunk];
                let mut body = animated(
                    painted(
                        gun_center,
                        [size, size * along, height * up],
                        aim,
                        trim,
                        hull,
                        glow,
                        UNIT_ICON_PX * 1.6,
                        eye,
                    ),
                    spin,
                );
                if is_dot(&body) {
                    out.push(Shape::Cube, body);
                } else {
                    if let Some(base) = look.and_then(|look| look.base) {
                        out.push(
                            base,
                            animated(
                                painted(
                                    [center[0], center[1], center[2] - sunk],
                                    [size, size, height],
                                    NORTH,
                                    trim,
                                    hull,
                                    glow,
                                    UNIT_ICON_PX * 1.6,
                                    eye,
                                ),
                                0,
                            ),
                        );
                    }
                    if let (Some(look), true) = (look, unit.built_permille >= 1000) {
                        let mut muzzles = Vec::new();
                        gun_muzzles(
                            motion,
                            unit,
                            look,
                            shape,
                            &mut body,
                            None,
                            eye,
                            &mut muzzles,
                        );
                        motion.fire_from(unit, &muzzles, look.muzzle_blast);
                    }
                    out.push(shape, body);
                }
                // The foundation it stands on, laid before it rises, a little wider than it: a level
                // slab at the highest ground under it, and on a slope, a plain concrete footing
                // under that down below the lowest. The foundation is never stretched to reach:
                // its concrete is the lower part of its box, and stretched, its top sank into
                // the hill on the high side, and its corner marks grew into posts.
                if look.is_some_and(|look| look.apron) {
                    let ground = center[2] - f64::from(height) * 0.5;
                    let width = footprint * APRON_WIDTH;
                    // The soil around a land factory follows the map, outside its level slab.
                    // Portraits have no map ground. Both exits use the factory's fixed east-west axis.
                    if slab.is_some() && matches!(shape, Shape::Factory | Shape::FactoryT2 | Shape::FactoryT3 | Shape::FactoryT2Support | Shape::FactoryT3Support | Shape::SurveyFactory | Shape::SurveyFactoryT2 | Shape::SurveyFactoryT3 | Shape::SurveyFactoryT2Support | Shape::SurveyFactoryT3Support) {
                        let yard = [-1.0, 0.3 + 0.7 * built, 0.0];
                        out.push(Shape::Scar, instance([center[0], center[1], ground], [2.0 * width, 1.4 * width, 1.0], NORTH, yard, NO_ICON, eye));
                    }
                    out.push(Shape::Apron, painted([center[0], center[1], ground], [width, width, APRON_HEIGHT], NORTH, color, hull, hull, NO_ICON, eye));
                    if let Some((low, _)) = slab {
                        let underside = ground - f64::from(APRON_HEIGHT) * 0.5;
                        let (bottom, top) = (low - f64::from(APRON_HEIGHT) * 0.5, underside + FOOTING_OVERLAP);
                        if bottom < underside {
                            out.push(Shape::Footing, painted([center[0], center[1], (top + bottom) * 0.5], [width, width, (top - bottom) as f32], NORTH, color, hull, hull, NO_ICON, eye));
                        }
                        // Once it is finished, the ground round it is graded level with it.
                        out.pads.push(Pad { center: [center[0], center[1]], half: f64::from(width) * 0.5, level: ground, built: unit.built_permille >= 1000 });
                    }
                }
                // The Directorate's rises through a ring of light on the ground, under a thin ring
                // turning where its top will be.
                if raised {
                    let ground = center[2] - f64::from(height) * 0.5;
                    let light = glowing(color);
                    let turn = byte(((time * RAISE_RING_TURNS + f64::from(unit.id.0) * 0.618) % 1.0) as f32);
                    let ring = |at: f64, width: f32, depth: f32, light: [f32; 3], turn: u8| {
                        animated(painted([center[0], center[1], at], [width, width, depth], NORTH, color, hull_color(unit.faction), light, NO_ICON, eye), turn)
                    };
                    out.push(Shape::SurveyRaiseRing, ring(ground + f64::from(RAISE_RING_DEPTH) * 0.5, size * 1.12, RAISE_RING_DEPTH, light, 0));
                    out.push(Shape::SurveyRaiseRing, ring(ground + f64::from(height), size * 0.9, RAISE_RING_DEPTH * 0.5, light.map(|channel| channel * 0.7), turn));
                }
                // Scaffolding stands around the whole of what it will be until it is finished.
                if unit.built_permille < 1000 && !raised {
                    let full = size * height_share;
                    let ground = center[2] - f64::from(height) * 0.5;
                    let frame = [center[0], center[1], ground + f64::from(full) * 0.5];
                    out.push(
                        Shape::Scaffold,
                        painted(
                            frame,
                            [size * 1.04, size * 1.04, full],
                            NORTH,
                            color,
                            hull,
                            glow,
                            NO_ICON,
                            eye,
                        ),
                    );
                }
                // An upgrade shows the next tier going up through the structure as it progresses,
                // unlit, inside scaffolding as tall as it will be.
                if let (Some((into, permille)), true) = (unit.upgrade, unit.built_permille >= 1000)
                {
                    if let Some(next) = looks.get(usize::from(into)) {
                        let progress = f32::from(permille) / 1000.0;
                        let ground = center[2] - f64::from(height) * 0.5;
                        let full = size * next.height_share;
                        let rising = full * (0.1 + 0.9 * progress);
                        let at = [center[0], center[1], ground + f64::from(rising) * 0.5];
                        let next_hull =
                            FACTION_HULL.map(|channel| channel * (0.6 + 0.4 * progress));
                        let next_trim = color.map(|channel| channel * (0.6 + 0.4 * progress));
                        let grown = size * 1.02;
                        if let Some(base) = next.base {
                            out.push(
                                base,
                                painted(
                                    at,
                                    [grown, grown, rising],
                                    NORTH,
                                    next_trim,
                                    next_hull,
                                    next_hull,
                                    NO_ICON,
                                    eye,
                                ),
                            );
                        }
                        out.push(
                            next.shape,
                            painted(
                                at,
                                [grown, grown, rising],
                                NORTH,
                                next_trim,
                                next_hull,
                                next_hull,
                                NO_ICON,
                                eye,
                            ),
                        );
                        let frame = [center[0], center[1], ground + f64::from(full) * 0.5];
                        if surveyed {
                            out.push(Shape::SurveyRaiseRing, painted([center[0], center[1], ground + f64::from(RAISE_RING_DEPTH) * 0.5], [size * 1.12, size * 1.12, RAISE_RING_DEPTH], NORTH, color, hull, glowing(color), NO_ICON, eye));
                        } else {
                            out.push(
                                Shape::Scaffold,
                                painted(
                                    frame,
                                    [size * 1.06, size * 1.06, full],
                                    NORTH,
                                    color,
                                    hull,
                                    hull,
                                    NO_ICON,
                                    eye,
                                ),
                            );
                        }
                    }
                }
                // What a factory is building stands in its bay, rising from the floor as it is built,
                // in its team's colors but unlit and dim, until it drives or flies out.
                if let (Some((item, permille, heading)), Some(floor), true) = (
                    unit.assembling,
                    shape.bay_floor(),
                    unit.built_permille >= 1000,
                ) {
                    if let Some(made) = looks.get(usize::from(item)).filter(|made| made.size > 0.0)
                    {
                        let ground = center[2] - f64::from(height) * 0.5;
                        let progress = f32::from(permille) / 1000.0;
                        // The Directorate's is not built up but raised whole through its bay's
                        // floor, in a ring of light, as its structures are out of the ground.
                        let bay_raised = surveyed;
                        let rise = if bay_raised { made.size } else { made.size * (0.2 + 0.8 * progress) };
                        let sunk = if bay_raised { made.size * (1.0 - (RAISE_FROM + (1.0 - RAISE_FROM) * progress)) } else { 0.0 };
                        let bay_floor = ground + f64::from(height * floor);
                        let at = [
                            center[0],
                            center[1],
                            bay_floor + f64::from(rise * 0.5 - sunk),
                        ];
                        if bay_raised {
                            let light = glowing(color);
                            let turn = byte(((time * RAISE_RING_TURNS + f64::from(unit.id.0) * 0.618) % 1.0) as f32);
                            let ring = |at: f64, width: f32, depth: f32, light: [f32; 3], turn: u8| {
                                animated(painted([center[0], center[1], at], [width, width, depth], NORTH, color, hull_color(unit.faction), light, NO_ICON, eye), turn)
                            };
                            out.push(Shape::SurveyRaiseRing, ring(bay_floor + f64::from(RAISE_RING_DEPTH) * 0.5, made.size * 1.15, RAISE_RING_DEPTH, light, 0));
                            out.push(Shape::SurveyRaiseRing, ring(bay_floor + f64::from(made.size), made.size * 0.95, RAISE_RING_DEPTH * 0.5, light.map(|channel| channel * 0.7), turn));
                        }
                        let dim = 0.55 + 0.45 * progress;
                        let made_trim = color.map(|channel| channel * dim);
                        let made_hull = hull_color(unit.faction).map(|channel| channel * dim);
                        // The factory's faction's own model of it.
                        let made_look;
                        let made = if style(unit.faction) == STYLE_SURVEY {
                            made_look = UnitLook { shape: made.shape.survey_shape(), base: made.base.map(Shape::survey_shape), turrets: made.turrets.map(|mount| mount.map(|mount| TurretMount { shape: mount.shape.survey_shape(), ..mount })), ..*made };
                            &made_look
                        } else {
                            made
                        };
                        let extent = [made.size, made.size, rise];
                        // It faces the way it will leave.
                        let way = [EAST, NORTH, WEST, SOUTH][usize::from(heading % 4)];
                        if let Some(base) = made.base {
                            out.push(
                                base,
                                painted(
                                    at, extent, way, made_trim, made_hull, made_hull, NO_ICON, eye,
                                ),
                            );
                        }
                        out.push(
                            made.shape,
                            painted(
                                at, extent, way, made_trim, made_hull, made_hull, NO_ICON, eye,
                            ),
                        );
                        for (turret, turret_at, facing, turret_extent) in
                            mounted_turrets(made, at, extent, way, |_| None)
                        {
                            out.push(
                                turret,
                                painted(
                                    turret_at,
                                    turret_extent,
                                    facing,
                                    made_trim,
                                    made_hull,
                                    made_hull,
                                    NO_ICON,
                                    eye,
                                ),
                            );
                        }
                    }
                }
            } else {
                // The body faces the way the simulation says. Units that turn instantly, such as the
                // stress test's cubes, have no facing, so they are turned here as before.
                let (body, upper) = match body_facing(unit, before, alpha) {
                    Some(body) => {
                        // Work comes first, then the weapon's aim, and otherwise straight ahead. A gun the
                        // simulation does not turn turns to its latest shot.
                        let fixed = look.is_some_and(|look| {
                            look.guns[0].is_some_and(|gun| !gun.aims) && look.base.is_some()
                        });
                        let rest = unit_vector(unit.aim).unwrap_or_else(|| {
                            if fixed {
                                motion.swing(unit.id, 0, body)
                            } else {
                                body
                            }
                        });
                        let upper = if look.is_some_and(|look| look.base.is_some()) {
                            update_heading(
                                &mut motion.headings,
                                unit,
                                before,
                                working_on,
                                Some(rest),
                            )
                        } else {
                            body
                        };
                        (body, upper)
                    }
                    None => {
                        // The stress test's plain cubes have no front, and skip this to save time.
                        let heading = if look.is_some() {
                            update_heading(&mut motion.headings, unit, before, working_on, None)
                        } else {
                            NORTH
                        };
                        (heading, heading)
                    }
                };
                // A ship, vehicle, or aircraft may be drawn longer or shorter than its footprint.
                let drawn = look
                    .map(|look| look.length)
                    .filter(|&length| length > 0.0)
                    .unwrap_or(size);
                // A vehicle's hull lies along the ground under it and rocks on its tracks or
                // wheels, and everything on it with it.
                // A walker's legs swing through their stride as it goes.
                let striding = look.and_then(|look| look.base).filter(|base| base.walks()).map(|legs| (legs, motion.stride(unit.id, center, drawn, legs)));
                // An aircraft banks into its turns and pitches to climb and dive.
                let riding = look.and_then(|look| match look.moves {
                    Moves::Drives | Moves::Sails | Moves::Dives | Moves::Hovers => Some(motion.ride(unit, look, center, body, drawn)),
                    Moves::Flies | Moves::Hangs => Some((motion.flight(unit, look, center, body), [0.0; 2])),
                    _ if striding.is_some() => striding.map(|(legs, (phase, pace))| (Motion::gait(legs, phase, pace, center, body, drawn), [0.0; 2])),
                    _ => None,
                });
                let tilted = |mut part: UnitInstanceRaw| {
                    if let Some((tilt, _)) = &riding {
                        tilt.apply(&mut part, eye);
                    }
                    part
                };
                // Far off, where it is only a dot, one box draws all of it: hull, body, and turrets.
                let mut top = tilted(animated(
                    painted(
                        center,
                        [drawn; 3],
                        upper,
                        color,
                        hull,
                        glow,
                        UNIT_ICON_PX,
                        eye,
                    ),
                    spin,
                ));
                // An engineer's arms reach out as it starts work and fold away after.
                let reach = if folds_arms(shape) { motion.reach(unit.id, alpha) } else { 1.0 };
                top.model_matrix[1][3] = if folds_arms(shape) { reach } else { 0.0 };
                if working_on.is_some() {
                    let tips = tool_tips(shape, reach);
                    if !tips.is_empty() {
                        let ([x, y], scale) = (upper.map(f64::from), f64::from(drawn));
                        let world = |[across, forward, up]: [f32; 3]| {
                            let [across, forward, up] = [across, forward, up].map(|axis| f64::from(axis) * scale);
                            [center[0] + across * y + forward * x, center[1] - across * x + forward * y, center[2] + up]
                        };
                        let tip = |at: [f64; 3]| riding.as_ref().map_or(at, |(tilt, _)| tilt.point(at));
                        motion.tool_tips.insert(unit.id, tips.into_iter().map(world).map(tip).collect());
                    }
                }
                if is_dot(&top) {
                    out.push(Shape::Cube, top);
                } else {
                    // A Directorate unit carries its halo above it, a ring of survey-white with a
                    // tick in its team's color, turning slowly, each unit a little apart from the next.
                    if style(unit.faction) == STYLE_SURVEY && look.is_some() {
                        let width = (size.min(drawn) * HALO_WIDTH).min(HALO_MOST);
                        let at = [center[0], center[1], center[2] + f64::from((width * HALO_LIFT).max(drawn * HALO_LIFT_LENGTH))];
                        // It flares as its unit fires, rides with its hull, and turns faster as it goes.
                        let flare = motion.recoil(unit.id) * HALO_FLARE;
                        let light = SURVEY_WHITE.map(|channel| channel + (1.0 - channel) * flare);
                        let mut halo = tilted(painted(at, [width, width, width * HALO_THICKNESS], NORTH, color, hull, light, NO_ICON, eye));
                        halo.hull[3] = byte(motion.halo_turn(unit.id, center, drawn));
                        out.push(Shape::Halo, halo);
                    }
                    if let Some(base) = look.and_then(|look| look.base) {
                        let stride = striding.map_or(0, |(_, (phase, _))| byte(phase));
                        let mut part = tilted(animated(
                            painted(
                                center,
                                [drawn; 3],
                                body,
                                color,
                                hull,
                                glow,
                                UNIT_ICON_PX,
                                eye,
                            ),
                            stride,
                        ));
                        // Its tracks crawl as it drives, and its legs swing by how much it walks.
                        if let (Some((_, treads)), Some(Moves::Drives)) = (riding, look.map(|look| look.moves)) {
                            part.model_matrix[2][3] = ride::pack_treads(treads);
                        }
                        if let Some((_, (_, pace))) = striding {
                            part.glow[3] = byte(pace);
                        }
                        out.push(base, part);
                    }
                    if let Some(look) = look {
                        let mut muzzles = Vec::new();
                        gun_muzzles(motion, unit, look, shape, &mut top, None, eye, &mut muzzles);
                        out.push(shape, top);
                        // A gun that the simulation turns to aim faces its aim; one it does not, its
                        // latest shot.
                        let mut aims = [None; 4];
                        for mount in look.turrets.iter().flatten() {
                            let weapon = usize::from(mount.weapon).min(3);
                            let rest = if mount.aft {
                                [-body[0], -body[1]]
                            } else {
                                body
                            };
                            aims[weapon] = match look.guns[weapon] {
                                Some(gun) if !gun.aims => {
                                    Some(motion.swing(unit.id, mount.weapon, rest))
                                }
                                // A turret drawn aft whose gun the simulation rests facing the bow, as
                                // the destroyer's second gun, rests facing the stern while it has not
                                // fired lately, rather than over its own ship.
                                Some(gun)
                                    if mount.aft
                                        && !gun.aft
                                        && !motion.fired_lately(unit.id, mount.weapon) =>
                                {
                                    let aim = turned(
                                        weapon_aim(unit, mount.weapon),
                                        before.map(|before| weapon_aim(before, mount.weapon)),
                                        alpha,
                                    );
                                    aim.filter(|aim| aim[0] * body[0] + aim[1] * body[1] < 0.95)
                                }
                                _ => turned(
                                    weapon_aim(unit, mount.weapon),
                                    before.map(|before| weapon_aim(before, mount.weapon)),
                                    alpha,
                                ),
                            };
                        }
                        let aim = |weapon: u8| aims[usize::from(weapon).min(3)];
                        let parts: Vec<_> = mounted_turrets(look, center, [drawn; 3], body, aim)
                            .zip(look.turrets.into_iter().flatten())
                            .collect();
                        for ((turret, at, facing, extent), mount) in parts {
                            let mut part = tilted(animated(
                                painted(at, extent, facing, color, hull, glow, UNIT_ICON_PX, eye),
                                0,
                            ));
                            // A laser turret flashes as it fires itself, not as the ship's other one
                            // does, and a gun on a turret of its own kicks back as it fires itself.
                            part.glow[3] = byte(if turret == Shape::LaserTurret {
                                motion.beam_flash(unit.id, mount.weapon)
                            } else {
                                motion.gun_recoil(unit.id, mount.weapon)
                            });
                            gun_muzzles(
                                motion,
                                unit,
                                look,
                                turret,
                                &mut part,
                                Some(mount.weapon),
                                eye,
                                &mut muzzles,
                            );
                            out.push(turret, part);
                        }
                        motion.fire_from(unit, &muzzles, 0.0);
                    } else {
                        out.push(shape, top);
                    }
                }
            }
        },
    );
    motion.fire_the_rest(current);
}

/// A point in a part's own box, in the world, where the part is drawn.
fn part_point(part: &UnitInstanceRaw, local: [f32; 3], eye: [f64; 3]) -> [f64; 3] {
    let m = part.model_matrix;
    std::array::from_fn(|axis| {
        eye[axis]
            + f64::from(
                m[0][axis] * local[0] + m[1][axis] * local[1] + m[2][axis] * local[2] + m[3][axis],
            )
    })
}

/// How long a part is drawn along an axis of its own box, as the model matrix stretches it.
fn part_extent(part: &UnitInstanceRaw, axis: usize) -> f32 {
    let [x, y, z, _] = part.model_matrix[axis];
    (x * x + y * y + z * z).sqrt()
}

/// Raises a gun part's barrels to its latest shot, and notes where its muzzles are drawn, as
/// `(weapon, where, bore)`. `mount` is the weapon of a turret drawn on its own; for the unit's
/// own shape, each muzzle is its weapon's, but for those on turrets of their own. An aircraft's
/// guns on its airframe are fixed, and not raised.
#[allow(clippy::too_many_arguments)]
fn gun_muzzles(
    motion: &mut Motion,
    unit: &UnitView,
    look: &UnitLook,
    shape: Shape,
    part: &mut UnitInstanceRaw,
    mount: Option<u8>,
    eye: [f64; 3],
    out: &mut Vec<(u8, [f64; 3], f32)>,
) {
    let on_turret = |weapon: u8| {
        look.turrets
            .iter()
            .flatten()
            .any(|turret| turret.weapon == weapon)
    };
    let muzzles = super::meshes::muzzles(shape);
    let weapon_of = |muzzle: &super::meshes::Muzzle| mount.unwrap_or(muzzle.weapon);
    let theirs = |muzzle: &&super::meshes::Muzzle| mount.is_some() || !on_turret(muzzle.weapon);
    // The barrels in one part are raised together, to the shot of the first gun in it that is raised.
    let (along, up) = (part_extent(part, 1), part_extent(part, 2));
    let raised = muzzles.iter().filter(theirs).find(|muzzle| {
        let weapon = weapon_of(muzzle);
        muzzle.hinge != muzzle.at
            && (mount.is_some() || !look.flies)
            && look
                .guns
                .get(usize::from(weapon))
                .copied()
                .flatten()
                .is_some_and(|gun| gun.raised)
    });
    let mut pitch = 0.0;
    if let Some(muzzle) = raised {
        let modeled = muzzle.modeled_pitch();
        // From the part's own box, stretched by its drawn size, to the world, and back.
        let rest = (modeled.sin() * up).atan2(modeled.cos() * along);
        // A gun on a turret in the simulation is drawn raised as far as it has laid its barrels.
        let weapon = weapon_of(muzzle);
        let turns = weapon_aim(unit, weapon) != [0, 0];
        let laid = turns.then(|| (f64::from(unit.pitches.get(usize::from(weapon)).copied().unwrap_or(0)) / 4096.0).clamp(-1.0, 1.0).asin() as f32);
        let world = motion.raise(unit.id, weapon, rest, laid);
        pitch = (world.sin() / up.max(1e-6)).atan2(world.cos() / along.max(1e-6)) - modeled;
        part.model_matrix[0][3] = pitch;
    }
    for muzzle in muzzles.iter().filter(theirs) {
        out.push((
            weapon_of(muzzle),
            part_point(part, muzzle.raised(pitch), eye),
            muzzle.bore * along,
        ));
    }
}

/// The way a missile flies, up and down too, or for one just fired, with no position before,
/// level along `heading`.
fn missile_way(from: [i32; 3], to: [i32; 3], heading: [f32; 2]) -> [f32; 3] {
    if from == to { [heading[0], heading[1], 0.0] } else { flight(from, to) }
}

/// The way a projectile flies, from one tick's position to the next, as a unit vector. One just
/// fired, with no position before, points north.
fn flight(from: [i32; 3], to: [i32; 3]) -> [f32; 3] {
    let delta = [f64::from(to[0] - from[0]), f64::from(to[1] - from[1]), f64::from(to[2] - from[2])];
    let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
    if length > 0.0 { delta.map(|axis| (axis / length) as f32) } else { [0.0, 1.0, 0.0] }
}

/// A shell's tracer, `length` along `direction` and `width` across. The shell's mesh lies along x.
fn tracer_instance(center: [f64; 3], direction: [f32; 3], length: f32, width: f32, color: [f32; 3], icon_px: f32, eye: [f64; 3]) -> UnitInstanceRaw {
    let along = glam::Vec3::from(direction);
    // Across: level, unless it flies straight up or down.
    let across = along.cross(glam::Vec3::Z).try_normalize().unwrap_or(glam::Vec3::X);
    let up = across.cross(along);
    let mut tracer = instance(center, [1.0; 3], NORTH, color, icon_px, eye);
    tracer.model_matrix[0] = [along.x * length, along.y * length, along.z * length, 0.0];
    tracer.model_matrix[1] = [across.x * width, across.y * width, across.z * width, 0.0];
    tracer.model_matrix[2] = [up.x * width, up.y * width, up.z * width, 0.0];
    tracer
}

/// A glowing streak (`Shape::Flare`), `length` along `direction` and `width` across.
pub(super) fn streak_instance(center: [f64; 3], direction: [f32; 3], length: f32, width: f32, color: [f32; 3], eye: [f64; 3]) -> UnitInstanceRaw {
    tracer_instance(center, direction, length, width, color, NO_ICON, eye)
}

/// A missile, `length` along `direction` and `width` across, pointing the way it flies, up and
/// down too: its mesh lies along y. Turned only across the ground, a missile climbing from its
/// launcher, or diving onto its target, flew level, side on to its own trail, and a strategic
/// missile going straight up looked to fly sideways.
fn missile_instance(center: [f64; 3], direction: [f32; 3], length: f32, width: f32, color: [f32; 3], icon_px: f32, eye: [f64; 3]) -> UnitInstanceRaw {
    let along = glam::Vec3::from(direction);
    let across = along.cross(glam::Vec3::Z).try_normalize().unwrap_or(glam::Vec3::X);
    let up = across.cross(along);
    let mut missile = instance(center, [1.0; 3], NORTH, color, icon_px, eye);
    missile.model_matrix[0] = [across.x * width, across.y * width, across.z * width, 0.0];
    missile.model_matrix[1] = [along.x * length, along.y * length, along.z * length, 0.0];
    missile.model_matrix[2] = [up.x * width, up.y * width, up.z * width, 0.0];
    missile
}

/// A muzzle flash, `length` out along `direction` and `width` across, centered at `center`:
/// its mesh lies along y, from its muzzle at -y. Use with `Shape::MuzzleFlash`.
pub(super) fn flash_instance(
    center: [f64; 3],
    direction: [f32; 3],
    length: f32,
    width: f32,
    color: [f32; 3],
    eye: [f64; 3],
) -> UnitInstanceRaw {
    missile_instance(center, direction, length, width, color, NO_ICON, eye)
}

/// Draws the projectiles in flight, and those that struck since the last tick (`landed`) on the
/// way from where they were to where they struck, so that a shell is seen to reach its target.
/// `shot` says what each shell looks like (`Effects::shot`), `water` is the water's height,
/// under which a torpedo is not drawn, and `launched` how far from its path one lately fired is
/// drawn, as it leaves its muzzle (`Motion::launch_offset`).
#[allow(clippy::too_many_arguments)]
pub fn build_projectile_instances(
    previous: &[ProjectileView],
    current: &[ProjectileView],
    landed: &[ProjectileView],
    alpha: f64,
    eye: [f64; 3],
    shot: &dyn Fn(&ProjectileView) -> ShotStyle,
    launched: &dyn Fn(SimId) -> Option<[f64; 3]>,
    water: Option<f64>,
    out: &mut InstanceBatches,
) {
    let mut draw = |before: Option<&ProjectileView>, projectile: &ProjectileView| {
        let now = [projectile.x, projectile.y, projectile.z];
        // One just fired is drawn leaving its gun.
        let from = before.map_or(projectile.from.unwrap_or(now), |before| {
            [before.x, before.y, before.z]
        });
        let mut center = interpolate(from, now, alpha);
        // The simulation fires from the top of the unit; it is drawn leaving the muzzle.
        if let Some(offset) = launched(projectile.id) {
            center = std::array::from_fn(|axis| center[axis] + offset[axis]);
        }
        // A missile points the way it is flying along the ground.
        let heading = {
            let (dx, dy) = (f64::from(now[0] - from[0]), f64::from(now[1] - from[1]));
            let length = dx.hypot(dy);
            if length > 0.0 { [(dx / length) as f32, (dy / length) as f32] } else { NORTH }
        };
        // How far it flies in a tick, in world units: a fast shot's streak is drawn as long as
        // the eye smears it, a share of that.
        let step = {
            let delta: [f64; 3] = std::array::from_fn(|axis| f64::from(now[axis] - from[axis]) * RAW_TO_WORLD);
            (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt() as f32
        };
        // Light about a shot, added over what is behind it (`Shape::Flare`): a soft streak along
        // its flight, or a glow at a round's base or a missile's exhaust.
        let mut glow = |at: [f64; 3], direction: [f32; 3], length: f32, width: f32, color: [f32; 3], strength: f32| {
            let mut flare = tracer_instance(at, direction, length, width, color, NO_ICON, eye);
            flare.hull[3] = (strength * 255.0).round().clamp(0.0, 255.0) as u8;
            out.push(Shape::Flare, flare);
        };
        let behind = |at: [f64; 3], direction: [f32; 3], distance: f32| -> [f64; 3] { std::array::from_fn(|axis| at[axis] - f64::from(direction[axis] * distance)) };
        let mut solid: Vec<(Shape, UnitInstanceRaw)> = Vec::with_capacity(1);
        match projectile.kind {
            ProjectileKind::Shell => {
                let shot = shot(projectile);
                let direction = flight(from, now);
                // A Directorate round burns blue-white, a Garrison one orange.
                let (core, base_glow) = if shot.survey { (SURVEY_CORE, SURVEY_ROUND_GLOW) } else { (TRACER, ROUND_GLOW) };
                let round = |length: f32, width: f32| tracer_instance(center, direction, length, width, base_glow, TRACER_ICON_PX, eye);
                // A gun's round is a white-hot streak in a glow of its color, smeared along its
                // flight as the eye smears it, the faster the longer.
                let mut streak = |width: f32, color: [f32; 3], solid: &mut Vec<(Shape, UnitInstanceRaw)>| {
                    let length = (width * TRACER_LENGTH_SHARE).max(step * STREAK_SMEAR);
                    solid.push((Shape::Shell, tracer_instance(center, direction, length, width * STREAK_CORE, core, TRACER_ICON_PX, eye)));
                    glow(center, direction, length * 1.3, width * STREAK_HALO, color, 0.6);
                };
                match shot.look {
                    ShotLook::Tracer => streak(TRACER_WIDTH * 0.75, if shot.survey { SURVEY_TRACER_GLOW } else { TRACER_GLOW }, &mut solid),
                    ShotLook::Cannon => {
                        let splash = (f64::from(projectile.splash) * RAW_TO_WORLD) as f32;
                        streak((TRACER_WIDTH + splash * 0.03).min(TRACER_MAX_WIDTH), if shot.survey { SURVEY_TRACER_GLOW } else { SHELL }, &mut solid);
                    }
                    // A dark round with a glowing base, the bigger the gun the bigger the round.
                    ShotLook::Artillery | ShotLook::HeavyGun => {
                        let (length, width) = (ROUND_LENGTH * shot.scale, ROUND_WIDTH * shot.scale);
                        solid.push((Shape::Round, round(length, width)));
                        glow(behind(center, direction, length * 0.55), direction, width * 2.6, width * 2.2, base_glow, 0.7);
                    }
                    ShotLook::Bomb => solid.push((Shape::Round, round(ROUND_LENGTH * 0.9 * shot.scale, ROUND_WIDTH * 1.6 * shot.scale))),
                    ShotLook::Flak => {
                        solid.push((Shape::Round, round(ROUND_LENGTH * 0.5, ROUND_WIDTH * 0.6)));
                        glow(center, direction, ROUND_WIDTH * 2.0, ROUND_WIDTH * 1.5, base_glow, 0.5);
                    }
                    // Under water a torpedo shows only by the bubbles over it (effects.rs).
                    ShotLook::Torpedo => {
                        if water.is_none_or(|water| center[2] >= water) {
                            solid.push((Shape::Round, round(ROUND_LENGTH * 0.8, ROUND_WIDTH * 0.7)));
                        }
                    }
                }
            }
            ProjectileKind::Discharge => {
                let direction = flight(from, now);
                solid.push((Shape::Shell, tracer_instance(center, direction, DISCHARGE_SIZE * 3.0, DISCHARGE_SIZE, DISCHARGE_SHELL, UNIT_ICON_PX, eye)));
                glow(center, direction, DISCHARGE_SIZE * 6.0, DISCHARGE_SIZE * 3.5, DISCHARGE_SHELL, 0.9);
            }
            ProjectileKind::TacticalMissile | ProjectileKind::StrategicMissile | ProjectileKind::Interceptor => {
                let (length, width, color, icon) = match projectile.kind {
                    ProjectileKind::TacticalMissile => (9.0, 3.0, MISSILE, UNIT_ICON_PX),
                    ProjectileKind::StrategicMissile => (20.0, 7.0, NUKE, UNIT_ICON_PX * 1.6),
                    _ => (14.0, 5.0, INTERCEPTOR, UNIT_ICON_PX * 1.4),
                };
                let way = missile_way(from, now, heading);
                solid.push((Shape::Missile, missile_instance(center, way, length, width, color, icon, eye)));
                // Its motor's flame: a white-hot glow at its tail, flickering, and a longer,
                // fainter one trailing behind it.
                let flicker = 0.85 + 0.15 * ((projectile.id.0.wrapping_mul(2_654_435_761) ^ (now[0] as u32)) % 100) as f32 / 100.0;
                glow(behind(center, way, length * 0.6), way, width * 1.6 * flicker, width * 1.3 * flicker, EXHAUST_HOT, 1.0);
                glow(behind(center, way, length * 1.1), way, length * 1.2, width * 1.6, EXHAUST, 0.55);
            }
            // A beam is over within its tick: the effects draw it, from its muzzle to its mark.
            ProjectileKind::Beam => {}
        }
        for (shape, part) in solid {
            out.push(shape, part);
        }
    };
    merge_by_id(previous, current, |projectile| projectile.id, &mut draw);
    // One that struck is drawn only on its way there, from where the last tick showed it.
    merge_by_id(previous, landed, |projectile| projectile.id, |before, projectile| {
        if before.is_some() && alpha < 1.0 {
            draw(before, projectile);
        }
    });
}

/// A box obstacle as an instance. Obstacles keep their true size at every zoom.
pub fn obstacle_instance(min: [f64; 2], max: [f64; 2], base: f64, height: f64, eye: [f64; 3]) -> UnitInstanceRaw {
    let center = [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5, base + height * 0.5];
    let size = [(max[0] - min[0]) as f32, (max[1] - min[1]) as f32, height as f32];
    instance(center, size, NORTH, OBSTACLE, NO_ICON, eye)
}

/// A wreck: low, dark debris on the ground. Use with `Shape::Wreck`.
pub fn wreck_instance(center: [f64; 3], radius: f64, eye: [f64; 3]) -> UnitInstanceRaw {
    let width = (radius * 1.6) as f32;
    instance(center, [width, width, width * 0.5], NORTH, WRECK, PROJECTILE_ICON_PX, eye)
}

/// A wreck drawn as the burnt-out shell of the unit it was, `look`, facing as it fell: its own
/// models, charred, squashed down, and sunk a little into the ground, with nothing lit. `tilt`
/// tips the whole of it over, as it falls or sinks (`render::wrecks`).
pub fn wreck_model_instances(center: [f64; 3], radius: f64, look: &UnitLook, facing: [f32; 2], eye: [f64; 3], tilt: Option<&Tilt>, out: &mut InstanceBatches) {
    let size = if look.size > 0.0 { look.size } else { (radius * 2.0) as f32 };
    let height = size * look.height_share.min(1.0) * WRECK_SQUASH;
    let ground = center[2] - radius * 0.5;
    let at = [center[0], center[1], ground + f64::from(height) * 0.35];
    let (char_dark, char_light) = (WRECK, WRECK.map(|channel| channel * 1.35));
    let part = painted(at, [size, size, height], facing, char_dark, char_light, char_dark, PROJECTILE_ICON_PX, eye);
    let mut push = |shape: Shape, mut part: UnitInstanceRaw| {
        if let Some(tilt) = tilt {
            tilt.apply(&mut part, eye);
        }
        out.push(shape, part);
    };
    // Far off, where it is only a dot, one box draws it.
    if is_dot(&part) {
        push(Shape::Cube, part);
        return;
    }
    for shape in look.base.into_iter().chain([look.shape]) {
        push(shape, part);
    }
    for (turret, turret_at, turret_facing, turret_extent) in
        mounted_turrets(look, at, [size, size, height], facing, |_| None)
    {
        push(
            turret,
            painted(
                turret_at,
                turret_extent,
                turret_facing,
                char_dark,
                char_light,
                char_dark,
                PROJECTILE_ICON_PX,
                eye,
            ),
        );
    }
}

/// A turn of a whole model about a point in the world, as a falling or sinking wreck tips over.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Tilt {
    pub pivot: [f64; 3],
    /// Rows of a rotation in world space.
    pub rotation: [[f32; 3]; 3],
    /// How far the whole is then raised, in world units, as the swell lifts a ship.
    pub lift: f64,
}

impl Tilt {
    /// A turn of `angle` radians about the unit vector `axis`, right-handed.
    pub fn about(pivot: [f64; 3], axis: [f32; 3], angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        let [x, y, z] = axis;
        let rest = 1.0 - cos;
        Self {
            pivot,
            lift: 0.0,
            rotation: [
                [cos + x * x * rest, x * y * rest - z * sin, x * z * rest + y * sin],
                [y * x * rest + z * sin, cos + y * y * rest, y * z * rest - x * sin],
                [z * x * rest - y * sin, z * y * rest + x * sin, cos + z * z * rest],
            ],
        }
    }

    /// This turn, and then `after`, about this one's pivot.
    pub fn then(&self, after: &Self) -> Self {
        let (a, b) = (after.rotation, self.rotation);
        let rotation = std::array::from_fn(|row| std::array::from_fn(|column| (0..3).map(|k| a[row][k] * b[k][column]).sum()));
        Self { pivot: self.pivot, rotation, lift: self.lift + after.lift }
    }

    /// Where a point in the world is turned to.
    pub fn point(&self, at: [f64; 3]) -> [f64; 3] {
        let offset: [f32; 3] = std::array::from_fn(|axis| (at[axis] - self.pivot[axis]) as f32);
        let turned = self.turn(offset);
        let lift = [0.0, 0.0, self.lift];
        std::array::from_fn(|axis| self.pivot[axis] + f64::from(turned[axis]) + lift[axis])
    }

    pub fn turn(&self, vector: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|row| (0..3).map(|k| self.rotation[row][k] * vector[k]).sum())
    }

    /// Turns a part drawn relative to `eye` about the pivot: its axes, and where it is.
    pub fn apply(&self, part: &mut UnitInstanceRaw, eye: [f64; 3]) {
        for column in 0..3 {
            let [x, y, z, _] = part.model_matrix[column];
            let [x, y, z] = self.turn([x, y, z]);
            part.model_matrix[column][..3].copy_from_slice(&[x, y, z]);
        }
        let pivot: [f32; 3] = std::array::from_fn(|axis| (self.pivot[axis] - eye[axis]) as f32);
        let [x, y, z, _] = part.model_matrix[3];
        let turned = self.turn([x - pivot[0], y - pivot[1], z - pivot[2]]);
        part.model_matrix[3][..3].copy_from_slice(&std::array::from_fn::<f32, 3, _>(|axis| pivot[axis] + turned[axis]));
        part.model_matrix[3][2] += self.lift as f32;
    }
}

/// How far a wreck is squashed down from the height of what it was.
const WRECK_SQUASH: f32 = 0.55;

/// A shield's dome over its generator. The last component of the color is how opaque it is,
/// which fades as the shield wears down. Use with `Shape::Dome`, in its own see-through pass.
pub fn dome_instance(shield: &ShieldView, eye: [f64; 3]) -> UnitInstanceRaw {
    let radius = f64::from(shield.radius) * RAW_TO_WORLD;
    let height = f64::from(shield.height) * RAW_TO_WORLD;
    let ground = f64::from(shield.center[2]) * RAW_TO_WORLD;
    let center = [f64::from(shield.center[0]) * RAW_TO_WORLD, f64::from(shield.center[1]) * RAW_TO_WORLD, ground + height * 0.5];
    let team = match shield.team {
        Team::Blue => BLUE,
        Team::Red => RED,
    };
    let color: [f32; 3] = std::array::from_fn(|channel| team[channel] * 0.5 + 0.5);
    let health = f32::from(shield.health_permille) / 1000.0;
    let mut dome = instance(center, [(radius * 2.0) as f32, (radius * 2.0) as f32, height as f32], NORTH, color, NO_ICON, eye);
    dome.color[3] = 0.12 + 0.28 * health;
    // For its shimmer: a seed of its own from its generator, so that domes side by side do not
    // shimmer in step, and its health, as its glints come more often as it wears down.
    let seed = shield.id.0.wrapping_mul(2_654_435_761).to_le_bytes();
    dome.hull = [seed[0], seed[1], seed[2], byte(health)];
    dome
}

/// A mass deposit: a flat marker that stays visible at every zoom.
pub fn deposit_instance(center: [f64; 3], width: f64, eye: [f64; 3]) -> UnitInstanceRaw {
    instance(center, [width as f32, width as f32, 1.0], NORTH, DEPOSIT, UNIT_ICON_PX, eye)
}

/// A geothermal vent: a dark, wide patch on the ground.
pub fn vent_instance(center: [f64; 3], width: f64, eye: [f64; 3]) -> UnitInstanceRaw {
    instance(center, [width as f32, width as f32, 1.0], NORTH, VENT, UNIT_ICON_PX, eye)
}

/// A preview of a structure about to be placed, standing on `ground`. Use with the structure's own shape.
pub fn ghost_instance(ground: [f64; 3], width: f64, height_share: f32, valid: bool, eye: [f64; 3]) -> UnitInstanceRaw {
    let color = if valid { GHOST_VALID } else { GHOST_INVALID };
    // Slightly smaller than the real footprint, so that a row of them reads as separate buildings.
    let shown = (width * 0.86) as f32;
    let height = shown * height_share;
    let center = [ground[0], ground[1], ground[2] + f64::from(height) * 0.5];
    instance(center, [shown, shown, height], NORTH, color, NO_ICON, eye)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(id: u32, x: i32) -> UnitView {
        UnitView {
            id: SimId(id),
            team: Team::Blue,
            x,
            y: 0,
            z: 0,
            radius: 4096,
            blueprint: u16::MAX, faction: Default::default(),
            health_permille: 1000,
            built_permille: 1000,
            is_structure: false,
            facing: [0, 0], aim: [0, 0], extra_aims: [[0; 2]; 3], pitches: [0; 4],
            working: false,
            assembling: None,
            upgrade: None,
            remembered: false,
            ally: false,
            owner: None,
        }
    }

    fn translation(instance: &UnitInstanceRaw) -> [f32; 3] {
        let column = instance.model_matrix[3];
        [column[0], column[1], column[2]]
    }

    /// Builds instances with no looks, so that everything lands in the cube batch.
    fn cubes(previous: &[UnitView], current: &[UnitView], alpha: f64, eye: [f64; 3], selected: &[SimId]) -> Vec<UnitInstanceRaw> {
        let mut out = InstanceBatches::default();
        build_unit_instances(previous, current, alpha, eye, selected, &[], &[], &Palette::default(), &mut Motion::new(), &mut out);
        out.shape(Shape::Cube).to_vec()
    }

    #[test]
    fn interpolates_matching_units_and_keeps_new_ones_in_place() {
        let previous = [unit(1, 0), unit(3, 4096)];
        let current = [unit(1, 4096), unit(2, 8192), unit(3, 8192)];
        let out = cubes(&previous, &current, 0.5, [0.0; 3], &[]);
        assert_eq!(out.len(), 3);
        assert_eq!(translation(&out[0])[0], 0.5);
        assert_eq!(translation(&out[1])[0], 2.0);
        assert_eq!(translation(&out[2])[0], 1.5);
    }

    #[test]
    fn dead_units_are_not_drawn() {
        assert_eq!(cubes(&[unit(1, 0), unit(2, 0)], &[unit(2, 0)], 0.5, [0.0; 3], &[]).len(), 1);
    }

    #[test]
    fn selected_units_keep_their_color_and_get_a_ring_at_their_feet() {
        let current = [unit(1, 0), unit(2, 0), unit(3, 0)];
        let mut out = InstanceBatches::default();
        build_unit_instances(&current, &current, 0.0, [0.0; 3], &[SimId(2)], &[], &[], &Palette::default(), &mut Motion::new(), &mut out);
        assert!(out.shape(Shape::Cube).iter().all(|cube| cube.color[..3] == BLUE), "selection must not recolor units");
        let rings = out.shape(Shape::SelectionRing);
        assert_eq!(rings.len(), 1, "only the selected unit gets a ring");
        assert_eq!(rings[0].color[..3], SELECTED);
        assert_eq!(rings[0].color[3], NO_ICON, "a ring must not collapse into a dot");
        // The unit is centered at height 0 with radius 1, so its feet are at -1.
        assert_eq!(translation(&rings[0])[2], -1.0 + SELECTION_LIFT as f32);
        assert!(rings[0].model_matrix[0][0] > 2.0, "the ring must be wider than the unit");
    }

    #[test]
    fn selected_structures_get_a_box_instead_of_a_ring() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut generator = unit(1, 0);
        generator.blueprint = db.id("power_generator").0;
        generator.is_structure = true;
        let mut out = InstanceBatches::default();
        build_unit_instances(&[], &[generator], 0.0, [0.0; 3], &[SimId(1)], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
        assert_eq!(out.shape(Shape::SelectionBox).len(), 1);
        assert_eq!(out.shape(Shape::SelectionRing).len(), 0);
        assert_ne!(out.shape(Shape::Generator)[0].color[..3], SELECTED);
    }

    #[test]
    fn every_blueprint_has_its_own_look() {
        let db = BlueprintDb::standard();
        // Missiles a silo keeps are never on the map.
        let drawn = || db.iter().filter(|unit| unit.class != crate::sim::blueprints::UnitClass::Ammo);
        for unit in drawn() {
            assert_ne!(unit_look(&unit.key).shape, Shape::Cube, "{} has no shape of its own", unit.key);
        }
        // Units listed here may share a shape with another: higher tiers of some structures and the
        // radar's deep scan upgrade share the shape they come from, and the anti-air turret has the
        // mobile anti-air's guns. Everything else is unique. No two units share a whole model, base
        // and all (`every_unit_has_a_model_of_its_own`).
        let shared = [
            "land_factory_t2",
            "land_factory_t3",
            "deep_scan_array",
            "mass_extractor_t2",
            "mass_extractor_t3",
            "air_factory",
            "t1_aa_turret",
            "air_factory_t2",
            "air_factory_t3",
            "power_generator_t2",
            "power_generator_t3",
            "energy_storage",
            "t3_mobile_artillery",
            "t2_destroyer",
            "t1_attack_sub",
            "t2_assault_hovercraft",
            "t2_escort_corvette",
            "t3_missile_sub",
            "t2_mobile_missile_launcher",
            "t1_sonar",
            "t2_cruiser",
            "t3_battleship",
            "t3_battlecruiser",
            "t3_heavy_gunship",
            "t3_air_superiority",
            "t2_flak",
            "t1_medium_tank",
            "t2_combat_engineer",
        ];
        // An experimental's placeholder borrows a walker's or a battleship's shape until its model
        // is made.
        let shapes: Vec<Shape> = drawn().filter(|unit| !shared.contains(&unit.key.as_str()) && !crate::experimentals::is_experimental(&unit.key)).map(|unit| unit_look(&unit.key).shape).collect();
        for (index, shape) in shapes.iter().enumerate() {
            assert!(!shapes[index + 1..].contains(shape), "{shape:?} is used twice");
        }
    }

    /// A unit's length as drawn, and how long it is for its width, from above: its base and
    /// what turns on it, facing the same way.
    fn footprint(set: &super::super::meshes::MeshSet, look: &UnitLook) -> (f32, f32) {
        let (mut half_width, mut ends) = (0.0_f32, [f32::MAX, f32::MIN]);
        for shape in look.base.into_iter().chain([look.shape]) {
            let range = set.ranges[shape as usize].clone();
            for &index in &set.indices[range.start as usize..range.end as usize] {
                let [x, y, _] = set.vertices[index as usize].position;
                half_width = half_width.max(x.abs());
                ends = [ends[0].min(y), ends[1].max(y)];
            }
        }
        let length = (ends[1] - ends[0]) * look.size;
        (length, length / (half_width * 2.0 * look.size))
    }

    /// How much of the box round it a unit fills, seen from straight above: nearly all for a slab,
    /// about half for a cross or a T. Two vehicles of one length and width can still be told
    /// apart from above if one fills its box and the other does not.
    fn filled(set: &super::super::meshes::MeshSet, look: &UnitLook) -> f32 {
        use super::super::meshes::tests::{view, VIEW_SIDE};
        let seen = view(set, &look_parts(look), 90.0);
        let covered: Vec<(usize, usize)> = (0..seen.len()).filter(|&index| seen[index].is_some()).map(|index| (index % VIEW_SIDE, index / VIEW_SIDE)).collect();
        let span = |of: fn(&(usize, usize)) -> usize| covered.iter().map(of).max().unwrap_or(0) + 1 - covered.iter().map(of).min().unwrap_or(0);
        covered.len() as f32 / (span(|point| point.0) * span(|point| point.1)) as f32
    }

    /// Whether two footprints differ by a tenth or more in length or in length for width.
    fn footprints_apart((length_a, slender_a): (f32, f32), (length_b, slender_b): (f32, f32)) -> bool {
        let apart = |a: f32, b: f32| (a - b).abs() >= 0.1 * a.max(b);
        apart(length_a, length_b) || apart(slender_a, slender_b)
    }

    /// From above, which is how the camera sees the sea, a ship is its outline and its length.
    /// So no two surface ships are drawn the same length, and each differs from every other by a
    /// tenth or more in its length or in how long it is for its width.
    #[test]
    fn every_surface_ship_has_a_footprint_of_its_own() {
        use crate::sim::components::MoveClass;
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let set = super::super::meshes::MeshSet::build();
        let ships: Vec<(&str, (f32, f32))> =
            db.iter().filter(|unit| unit.movement == MoveClass::Naval && !unit.is_structure()).map(|unit| (unit.key.as_str(), footprint(&set, &looks[usize::from(unit.id.0)]))).collect();
        assert!(ships.len() >= 7, "the fleet is there");
        for (index, (first, a)) in ships.iter().enumerate() {
            for (second, b) in &ships[index + 1..] {
                let alike = format!("{first}, {:.0} long and {:.1} to 1, and {second}, {:.0} long and {:.1} to 1", a.0, a.1, b.0, b.1);
                assert!((a.0 - b.0).abs() >= 1.0, "{alike}, are drawn the same length");
                assert!(footprints_apart(*a, *b), "{alike}, look alike from above");
            }
        }
    }

    /// Land vehicles are told apart from above the same way: no two of different models within a
    /// tenth of each other in both length and length for width (until 2026-11-20 every one was
    /// about as long as it was wide), or else by a fifth or more in how much of its box each
    /// fills, as the mobile flak's cross beside the heavy tank's slab (2026-11-23). Upgrades of
    /// one model, the engineers, differ by size.
    /// Walkers and the command rigs stand on legs, which set them apart.
    #[test]
    fn every_land_vehicle_has_a_footprint_of_its_own() {
        use crate::sim::components::MoveClass;
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let set = super::super::meshes::MeshSet::build();
        let vehicles: Vec<(&str, &UnitLook)> = db
            .iter()
            .filter(|unit| !unit.is_structure() && !unit.is_air() && unit.class != crate::sim::blueprints::UnitClass::Ammo && !matches!(unit.movement, MoveClass::Naval | MoveClass::Submarine))
            .map(|unit| (unit.key.as_str(), &looks[usize::from(unit.id.0)]))
            .filter(|(_, look)| !look.base.is_some_and(Shape::walks))
            .collect();
        assert!(vehicles.len() >= 12, "the vehicles are there");
        for (index, (first, a)) in vehicles.iter().enumerate() {
            for (second, b) in &vehicles[index + 1..] {
                if (a.shape, a.base) == (b.shape, b.base) {
                    continue;
                }
                let (fa, fb) = (footprint(&set, a), footprint(&set, b));
                // Or by a fifth or more in how much of its box each fills: a cross beside a slab.
                let (fill_a, fill_b) = (filled(&set, a), filled(&set, b));
                let fills_apart = (fill_a - fill_b).abs() >= 0.2 * fill_a.max(fill_b);
                assert!(
                    footprints_apart(fa, fb) || fills_apart,
                    "{first}, {:.0} long, {:.2} to 1, and {:.0}% filled, and {second}, {:.0} long, {:.2} to 1, and {:.0}% filled, look alike from above",
                    fa.0,
                    fa.1,
                    fill_a * 100.0,
                    fb.0,
                    fb.1,
                    fill_b * 100.0
                );
            }
        }
    }

    /// The T3 Engineer is drawn with about twice the T1 Engineer's footprint, and the T2's in
    /// between (Cody, 2026-12-07).
    #[test]
    fn the_t3_engineer_has_twice_the_t1_engineers_footprint() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let set = super::super::meshes::MeshSet::build();
        let area = |key: &str| {
            let (length, ratio) = footprint(&set, &looks[usize::from(db.id(key).0)]);
            length * length / ratio
        };
        let (t1, t2, t3) = (area("t1_engineer"), area("t2_engineer"), area("t3_engineer"));
        assert!((1.8..=2.3).contains(&(t3 / t1)), "the T3 Engineer covers {:.2} times the T1's ground", t3 / t1);
        assert!(t1 < t2 && t2 < t3, "the T2 Engineer is between them");
    }

    /// The two pairs of aircraft that once looked alike from above stay apart: the air
    /// superiority fighter is a long canard delta beside the interceptor's plain one, and the
    /// torpedo bomber has twin booms where the attack bomber has one body.
    #[test]
    fn look_alike_aircraft_have_footprints_apart() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let set = super::super::meshes::MeshSet::build();
        let of = |key: &str| footprint(&set, &looks[usize::from(db.id(key).0)]);
        for (first, second) in [("t1_interceptor", "t3_air_superiority"), ("t1_bomber", "t2_torpedo_bomber"), ("t1_bomber", "t3_strategic_bomber")] {
            assert!(footprints_apart(of(first), of(second)), "{first} and {second} look alike from above");
        }
    }

    /// From above, a fixed-wing aircraft's role shows in its wing: fighters' sweep back 40
    /// degrees or more, bombers' 15 or less, and the fighter-bomber's in between. Every aircraft
    /// with a main wing has its role here, so that a new one is placed too.
    #[test]
    fn fighters_sweep_their_wings_back_and_bombers_keep_them_straight() {
        let db = BlueprintDb::standard();
        let roles = [
            ("t1_interceptor", 40.0..=90.0),
            ("t3_air_superiority", 40.0..=90.0),
            ("t2_fighter_bomber", 20.0..=35.0),
            ("t1_bomber", 0.0..=15.0),
            ("t2_torpedo_bomber", 0.0..=15.0),
            ("t3_strategic_bomber", 0.0..=15.0),
        ];
        for unit in db.iter().filter(|unit| unit.is_air()) {
            let Some(wing) = unit_look(&unit.key).shape.main_wing() else { continue };
            let (_, sweep_range) = roles.iter().find(|(key, _)| *key == unit.key).unwrap_or_else(|| panic!("{} has a main wing but no role here", unit.key));
            let sweep = wing.sweep_degrees();
            assert!(sweep_range.contains(&sweep), "{}'s wing sweeps {sweep:.0} degrees, not {sweep_range:?}", unit.key);
        }
    }

    /// The strategic bomber is the largest aircraft with wings, from tip to tip and nose to
    /// tail, as drawn: larger than the heavy transport and the heavy gunship.
    #[test]
    fn the_strategic_bomber_is_the_largest_winged_aircraft() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let set = super::super::meshes::MeshSet::build();
        let extent = |look: &UnitLook| {
            let (mut span, mut ends) = (0.0_f32, [f32::MAX, f32::MIN]);
            for shape in look.base.into_iter().chain([look.shape]) {
                let range = set.ranges[shape as usize].clone();
                for &index in &set.indices[range.start as usize..range.end as usize] {
                    let [x, y, _] = set.vertices[index as usize].position;
                    span = span.max(x.abs() * 2.0);
                    ends = [ends[0].min(y), ends[1].max(y)];
                }
            }
            (span * look.size, (ends[1] - ends[0]) * look.size)
        };
        let bomber = extent(&looks[usize::from(db.id("t3_strategic_bomber").0)]);
        for unit in db.iter().filter(|unit| unit.is_air() && unit.key != "t3_strategic_bomber") {
            let other = extent(&looks[usize::from(unit.id.0)]);
            assert!(bomber.0 > other.0 && bomber.1 > other.1, "{} is {other:?} across and long, the strategic bomber only {bomber:?}", unit.key);
        }
    }

    /// A land unit's team color is one mark, not a lid: from straight above it covers no more
    /// than two fifths of the unit, so that its shape shows (the mobile anti-air was 61% team
    /// color until 2026-11-20). Aircraft are left out, their color being mostly wingtips and
    /// the transports' cargo bodies.
    #[test]
    fn no_land_unit_is_mostly_team_color_from_above() {
        use super::super::meshes::tests::view;
        use crate::sim::components::MoveClass;
        let db = BlueprintDb::standard();
        let set = super::super::meshes::MeshSet::build();
        for unit in db.iter().filter(|unit| !unit.is_structure() && !unit.is_air() && unit.class != crate::sim::blueprints::UnitClass::Ammo && !matches!(unit.movement, MoveClass::Naval | MoveClass::Submarine)) {
            let seen = view(&set, &look_parts(&unit_look(&unit.key)), 90.0);
            let covered = seen.iter().filter(|material| material.is_some()).count().max(1) as f32;
            let trim = seen.iter().filter(|material| matches!(material, Some(super::super::meshes::Material::Trim))).count() as f32 / covered;
            assert!(trim <= 0.4, "{} is {:.0}% team color from above", unit.key, trim * 100.0);
        }
    }

    /// Every unit has a model of its own, base and all: tiers and variants differ by shape, not
    /// only by color (2026-11-23, when the last units sharing a model were given their own).
    #[test]
    fn every_unit_has_a_model_of_its_own() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        // An experimental's placeholder borrows another's model until its own is made.
        let units: Vec<_> = db.iter().filter(|unit| unit.class != crate::sim::blueprints::UnitClass::Ammo && !crate::experimentals::is_experimental(&unit.key)).collect();
        for (index, first) in units.iter().enumerate() {
            for second in &units[index + 1..] {
                let (a, b) = (&looks[usize::from(first.id.0)], &looks[usize::from(second.id.0)]);
                assert_ne!((a.shape, a.base), (b.shape, b.base), "{} and {} share a model: give one a shape of its own", first.key, second.key);
            }
        }
    }

    /// Every unit on the ground or the water that fires shells at ground targets shows a gun, a
    /// part that kicks back or flashes as it fires, wherever it is drawn: on its body, its base,
    /// or a turret of its own. A gun is how an armed unit reads as armed (2026-11-23, when the
    /// field rig was briefly drawn without its gun). Aircraft guns are too small to draw, and
    /// torpedoes and anti-air missiles are not guns.
    #[test]
    fn every_unit_that_shells_the_ground_shows_a_gun() {
        use crate::sim::blueprints::{Targets, WeaponKind};
        use super::super::meshes::motion;
        let db = BlueprintDb::standard();
        let set = super::super::meshes::MeshSet::build();
        let fires = |shape: Shape| {
            let range = set.ranges[shape as usize].clone();
            !super::super::meshes::muzzles(shape).is_empty()
                || set.indices[range.start as usize..range.end as usize]
                    .iter()
                    .any(|&index| set.vertices[index as usize].material & motion::RECOIL != 0)
        };
        let mut unarmed = Vec::new();
        for unit in db.iter().filter(|unit| unit.class != crate::sim::blueprints::UnitClass::Ammo && !unit.is_air()) {
            if !unit.weapon.iter().chain(&unit.extra_weapons).any(|weapon| matches!(weapon.kind, WeaponKind::Shell | WeaponKind::Laser) && matches!(weapon.targets, Targets::Ground | Targets::Both)) {
                continue;
            }
            let look = unit_look(&unit.key);
            let shapes = look.base.into_iter().chain([look.shape]).chain(look.turrets.iter().flatten().map(|mount| mount.shape));
            if !shapes.into_iter().any(fires) {
                unarmed.push(unit.key.as_str());
            }
        }
        assert!(unarmed.is_empty(), "these shell the ground but show no gun: {unarmed:?}");
    }

    /// Every finished unit and structure is drawn in the faction's one hull color, the same for
    /// either team: what a unit is shows in its shape, and whose it is in its trim. The hull is a
    /// pale blue, and each team's color stands well apart from it.
    #[test]
    fn every_unit_wears_the_factions_hull_color() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        for (team, color) in [(Team::Blue, BLUE), (Team::Red, RED)] {
            let expected = bytes(FACTION_HULL);
            for blueprint in db.iter().filter(|blueprint| blueprint.class != crate::sim::blueprints::UnitClass::Ammo) {
                let mut drawn = unit(1, 0);
                drawn.blueprint = blueprint.id.0;
                drawn.team = team;
                drawn.is_structure = blueprint.is_structure();
                let mut out = InstanceBatches::default();
                build_unit_instances(&[], &[drawn], 0.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
                let look = unit_look(&blueprint.key);
                for shape in look.base.into_iter().chain([look.shape]) {
                    let instance = out.shape(shape).first().unwrap_or_else(|| panic!("{} is drawn", blueprint.key));
                    assert_eq!(instance.hull[..3], expected[..3], "{}'s hull is not the faction's", blueprint.key);
                }
            }
            // Far enough from the team's color in at least one channel to tell trim from hull.
            let apart = (0..3).map(|channel| (FACTION_HULL[channel] - color[channel]).abs()).fold(0.0, f32::max);
            assert!(apart >= 0.5, "{team:?}'s color is only {apart} from the hull's");
        }
        let [red, green, blue] = FACTION_HULL;
        assert!(blue > green && green > red && blue <= 0.55, "the hull is a dark blue-grey: {FACTION_HULL:?}");
        // Far from the Directorate's white ceramic, so the factions tell apart at a glance.
        let from_ceramic = (0..3).map(|channel| (FACTION_HULL[channel] - SURVEY_CERAMIC[channel]).abs()).fold(f32::INFINITY, f32::min);
        assert!(from_ceramic >= 0.35, "the Garrison's hull is only {from_ceramic} from the Directorate's");
    }

    /// A Directorate vehicle floats clear of the ground where a Garrison one sits on it, and
    /// its halo turns faster while it goes than while it stands.
    #[test]
    fn directorate_vehicles_float_and_their_halos_turn_faster_on_the_move() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let blueprint = db.get(db.id("t2_heavy_tank"));
        let mut tank = unit(1, 0);
        tank.blueprint = blueprint.id.0;
        let draw = |tank: &UnitView, motion: &mut Motion| {
            let mut out = InstanceBatches::default();
            build_unit_instances(std::slice::from_ref(tank), std::slice::from_ref(tank), 0.0, [0.0; 3], &[], &looks, &[], &Palette::default(), motion, &mut out);
            out
        };
        let garrison = draw(&tank, &mut Motion::new());
        let sits = translation(&garrison.shape(Shape::HeavyTank)[0])[2];
        tank.faction = DIRECTORATE;
        let mut lowest = f32::MAX;
        let mut motion = Motion::new();
        for frame in 0..60 {
            motion.time = f64::from(frame) * 0.1;
            let survey = draw(&tank, &mut motion);
            lowest = lowest.min(translation(&survey.shape(Shape::SurveyHeavyTank)[0])[2]);
        }
        assert!(lowest > sits + 0.05, "it never comes down onto the ground: {lowest} against {sits}");
        // Standing, then going, for the same while.
        let turned = |speed: i32| {
            let mut motion = Motion::new();
            let mut tank = tank;
            let start = motion.halo_turn(tank.id, [0.0; 3], 10.0);
            let mut total = 0.0;
            let mut last = start;
            for frame in 1..=20 {
                motion.time = f64::from(frame) * 0.05;
                tank.x += speed;
                let turn = motion.halo_turn(tank.id, [f64::from(tank.x) * RAW_TO_WORLD, 0.0, 0.0], 10.0);
                total += (turn - last).rem_euclid(1.0);
                last = turn;
            }
            total
        };
        let (standing, going) = (turned(0), turned(2048));
        assert!(standing > 0.0, "a halo turns even at rest");
        assert!(going > standing * 1.5, "faster on the move: {going} against {standing}");
    }

    /// A Survey Directorate unit is drawn in its ceramic with its style in its marks, and a
    /// mobile one carries a halo over it; a Garrison unit, a structure of either, carries none.
    #[test]
    fn directorate_units_wear_ceramic_and_a_halo() {
        let db = BlueprintDb::standard();
        assert_eq!(db.find_faction("directorate"), Some(DIRECTORATE), "data/factions.toml numbers the Directorate as the renderer does");
        let looks = unit_looks(&db);
        let draw = |key: &str, faction: FactionId| {
            let blueprint = db.get(db.id(key));
            let mut drawn = unit(1, 0);
            drawn.blueprint = blueprint.id.0;
            drawn.is_structure = blueprint.is_structure();
            drawn.faction = faction;
            let mut out = InstanceBatches::default();
            build_unit_instances(&[], &[drawn], 0.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
            let shape = unit_look(key).shape;
            (out, if faction == DIRECTORATE { shape.survey_shape() } else { shape })
        };
        let (survey, shape) = draw("t2_heavy_tank", DIRECTORATE);
        assert_eq!(shape, Shape::SurveyHeavyTank, "the Directorate draws its own heavy tank");
        let body = survey.shape(shape)[0];
        assert_eq!(body.hull[..3], bytes(SURVEY_CERAMIC)[..3]);
        assert_eq!(body.marks >> MARKS_STYLE_SHIFT & 3, STYLE_SURVEY);
        assert_eq!(survey.shape(Shape::Halo).len(), 1);
        let halo = survey.shape(Shape::Halo)[0];
        assert!(translation(&halo)[2] > translation(&body)[2], "the halo floats above the unit");
        let (garrison, shape) = draw("t2_heavy_tank", FactionId::GARRISON);
        assert_eq!(garrison.shape(shape)[0].marks >> MARKS_STYLE_SHIFT, 0);
        assert!(garrison.shape(Shape::Halo).is_empty());
        // Its factories are its own, and so is what they are making.
        let (factory, shape) = draw("land_factory_t1", DIRECTORATE);
        assert_eq!(shape, Shape::SurveyFactory, "the Directorate draws its own factories");
        assert_eq!(factory.shape(shape).len(), 1);
        for key in ["land_factory_t1", "land_factory_t2", "land_factory_t3", "air_factory", "air_factory_t2", "air_factory_t3", "naval_factory", "naval_factory_t2", "naval_factory_t3", "land_factory_t2_support", "land_factory_t3_support", "air_factory_t2_support", "air_factory_t3_support", "naval_factory_t2_support", "naval_factory_t3_support"] {
            let shared = unit_look(key).shape;
            assert_ne!(shared.survey_shape(), shared, "{key} has a Directorate model");
            assert_eq!(shared.survey_shape().bay_floor(), shared.bay_floor(), "{key} builds on the same floor");
        }
        let (base, shape) = draw("power_generator", DIRECTORATE);
        assert_eq!(base.shape(shape)[0].hull[..3], bytes(SURVEY_CERAMIC)[..3]);
        assert!(base.shape(Shape::Halo).is_empty(), "structures carry no halo");
    }

    /// A wreck whose unit is known is drawn with that unit's models, charred, lower than it
    /// stood, and in no team's colors.
    #[test]
    fn a_wreck_is_the_charred_shell_of_what_it_was() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let tank = &looks[usize::from(db.id("t1_medium_tank").0)];
        let mut out = InstanceBatches::default();
        wreck_model_instances([0.0, 0.0, 4.5], 9.0, tank, [1.0, 0.0], [0.0, 0.0, 500.0], None, &mut out);
        let (hull, turret) = (out.shape(Shape::TankHull), out.shape(Shape::Tank));
        assert_eq!((hull.len(), turret.len()), (1, 1), "the tank's hull and turret");
        for part in [hull[0], turret[0]] {
            assert!(part.color[..3].iter().all(|channel| *channel < 0.4), "charred, not team-colored: {:?}", part.color);
            assert!(part.model_matrix[2][2] < tank.size * tank.height_share * 0.6, "squashed down");
        }
    }

    /// The team must show on every unit, whatever else it is painted with.
    #[test]
    fn every_unit_shows_its_team_color() {
        use super::super::meshes::{tests::materials, Material, MeshSet};
        let db = BlueprintDb::standard();
        let set = MeshSet::build();
        for unit in db.iter().filter(|unit| unit.class != crate::sim::blueprints::UnitClass::Ammo) {
            let look = unit_look(&unit.key);
            let parts: Vec<Material> = look.base.into_iter().chain([look.shape]).flat_map(|shape| materials(&set, shape)).collect();
            assert!(parts.contains(&Material::Trim), "{} has nothing in team color", unit.key);
            assert!(parts.len() > 1, "{} is painted all one color", unit.key);
        }
    }

    /// How steeply the camera looks down on units close up, in degrees, for measuring what
    /// shows of them in play.
    pub(crate) const PLAY_PITCH_DEGREES: f32 = 50.0;

    /// A unit's parts as `meshes::tests::view` draws them: its base, what turns on it facing the
    /// same way, and its turrets where they sit, at rest.
    pub(crate) fn look_parts(look: &UnitLook) -> Vec<(Shape, f32, [f32; 3], f32)> {
        let turrets = look.turrets.into_iter().flatten().map(|mount| {
            (
                mount.shape,
                if mount.aft { std::f32::consts::PI } else { 0.0 },
                mount.at,
                mount.scale,
            )
        });
        look.base
            .into_iter()
            .chain([look.shape])
            .map(|shape| (shape, 0.0, [0.0; 3], 1.0))
            .chain(turrets)
            .collect()
    }

    /// What share of a unit, as the camera sees it close up, is each material: its base and
    /// what turns on it, facing the same way.
    pub(crate) fn seen_shares(set: &super::super::meshes::MeshSet, key: &str) -> [f32; 6] {
        use super::super::meshes::tests::view;
        let seen = view(set, &look_parts(&unit_look(key)), PLAY_PITCH_DEGREES);
        let covered = seen.iter().filter(|material| material.is_some()).count().max(1) as f32;
        std::array::from_fn(|index| seen.iter().filter(|material| material.map(|material| material as usize) == Some(index)).count() as f32 / covered)
    }

    /// The team's color shows on every unit as the camera sees it, on at least a sixth of it,
    /// so that whose it is reads at a glance: once only on turrets, many hulls showed too little.
    #[test]
    fn every_units_team_color_shows_from_the_camera() {
        let db = BlueprintDb::standard();
        let set = super::super::meshes::MeshSet::build();
        for unit in db.iter().filter(|unit| unit.class != crate::sim::blueprints::UnitClass::Ammo) {
            let trim = seen_shares(&set, &unit.key)[0];
            assert!(trim >= 0.15, "{} shows {:.0}% team color", unit.key, trim * 100.0);
        }
    }

    fn shell(id: u32, source: u32) -> ProjectileView {
        ProjectileView { id: SimId(id), team: Team::Blue, x: 0, y: 0, z: 0, kind: ProjectileKind::Shell, source: SimId(source), from: None, splash: 0 }
    }

    /// A unit kicks back as a new shell of its own appears, and settles again after.
    #[test]
    fn a_new_shell_kicks_its_gun_back_for_a_moment() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut tank = unit(1, 0);
        tank.blueprint = db.id("t1_medium_tank").0;
        let action = |motion: &mut Motion| {
            let mut out = InstanceBatches::default();
            build_unit_instances(&[tank], &[tank], 1.0, [0.0; 3], &[], &looks, &[], &Palette::default(), motion, &mut out);
            out.shape(Shape::Tank)[0].glow[3]
        };
        let mut motion = Motion::new();
        motion.note_shots(&[], &[], &[], &[]);
        assert_eq!(action(&mut motion), 0, "nothing fired yet");
        motion.note_shots(&[], &[shell(10, 1), shell(11, 2)], &[], &[]);
        assert_eq!(action(&mut motion), 255, "it has just fired");
        motion.time = RECOIL_SECONDS * 0.5;
        // The same shell, a frame later, is not a new shot.
        motion.note_shots(&[], &[shell(10, 1)], &[], &[]);
        let halfway = action(&mut motion);
        assert!(halfway > 64 && halfway < 192, "half settled: {halfway}");
        motion.time = RECOIL_SECONDS * 2.0;
        assert_eq!(action(&mut motion), 0, "settled");
    }

    /// Each dome carries a seed of its own for its shimmer, the same every frame, and its health.
    #[test]
    fn every_dome_shimmers_to_a_seed_of_its_own() {
        let shield = |id: u32, health_permille: u16| ShieldView { id: SimId(id), team: Team::Red, center: [0, 0, 0], radius: 400 << 12, height: 400 << 12, health_permille, up: true, recharging: 0 };
        let seed = |dome: UnitInstanceRaw| [dome.hull[0], dome.hull[1], dome.hull[2]];
        let seeds: Vec<[u8; 3]> = (1..=50).map(|id| seed(dome_instance(&shield(id, 1_000), [0.0; 3]))).collect();
        let mut distinct = seeds.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), seeds.len(), "no two of fifty neighbours share a seed");
        assert_eq!(seed(dome_instance(&shield(7, 1_000), [0.0; 3])), seed(dome_instance(&shield(7, 200), [5.0; 3])), "a dome keeps its seed");
        assert_eq!(dome_instance(&shield(7, 1_000), [0.0; 3]).hull[3], 255);
        assert_eq!(dome_instance(&shield(7, 0), [0.0; 3]).hull[3], 0);
    }

    /// A silo's doors open and close with the snapshots' `silo_doors`, eased between ticks, and
    /// stay shut otherwise; its guns, it has none, never move them.
    #[test]
    fn silo_doors_follow_the_launch_and_stay_shut_otherwise() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut silo = unit(3, 0);
        silo.blueprint = db.id("strategic_missile_launcher").0;
        silo.is_structure = true;
        let action = |motion: &mut Motion, alpha: f64| {
            let mut out = InstanceBatches::default();
            build_unit_instances(&[silo], &[silo], alpha, [0.0; 3], &[], &looks, &[], &Palette::default(), motion, &mut out);
            out.shape(Shape::NukeSilo)[0].glow[3]
        };
        let mut motion = Motion::new();
        motion.note_doors(&[], &[]);
        assert_eq!(action(&mut motion, 0.5), 0, "shut with no launch");
        // A shot of its own, such as the missile leaving, does not move them.
        motion.note_shots(&[], &[shell(10, 3)], &[], &[]);
        assert_eq!(action(&mut motion, 0.5), 0, "no recoil on a silo");
        motion.note_doors(&[(SimId(3), 400)], &[(SimId(3), 600)]);
        let (start, middle, end) = (action(&mut motion, 0.0), action(&mut motion, 0.5), action(&mut motion, 1.0));
        assert!(start < middle && middle < end, "opening between ticks: {start} {middle} {end}");
        assert_eq!(middle, 128, "half open, half way between");
        motion.note_doors(&[(SimId(3), 1_000)], &[(SimId(3), 1_000)]);
        assert_eq!(action(&mut motion, 0.3), 255, "fully open");
        motion.note_doors(&[(SimId(3), 100)], &[]);
        assert_eq!(action(&mut motion, 1.0), 0, "shut once the launch is over");
    }

    /// Legs swing through a stride as a walker moves, and come back straight when it stops.
    #[test]
    fn legs_swing_while_walking_and_settle_when_stopped() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut motion = Motion::new();
        let legs = |motion: &mut Motion, x: i32| {
            motion.time += 1.0 / 60.0;
            let mut bot = unit(1, x);
            bot.blueprint = db.id("t1_light_walker").0;
            let mut out = InstanceBatches::default();
            build_unit_instances(&[bot], &[bot], 1.0, [0.0; 3], &[], &looks, &[], &Palette::default(), motion, &mut out);
            let part = out.shape(Shape::BotLegs)[0];
            (part.hull[3], part.glow[3])
        };
        assert_eq!(legs(&mut motion, 0), (0, 0));
        // A quarter of a stride, for a unit 2 across.
        let quarter = (2.0 * f64::from(Shape::BotLegs.stride_share()) * 0.25 * 4096.0) as i32;
        let (walking, _) = legs(&mut motion, quarter);
        assert!((60..=70).contains(&walking), "a quarter of the way through a stride: {walking}");
        // Walking on, it falls into its full stride.
        let paced = (1..60).map(|step| legs(&mut motion, quarter + step * 200).1).last().expect("ran");
        assert!(paced > 240, "in full stride: {paced}");
        // Stopped, its legs come back straight down, whatever the phase.
        let (_, pace) = (0..100).map(|_| legs(&mut motion, quarter + 59 * 200)).last().expect("ran");
        assert!(pace < 5, "legs straight again: {pace}");
    }

    /// Only a structure still being built stands in scaffolding, as tall as it will be.
    #[test]
    fn scaffolding_stands_around_unfinished_structures() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut site = unit(1, 0);
        site.blueprint = db.id("power_generator").0;
        site.is_structure = true;
        site.built_permille = 300;
        let mut finished = site;
        finished.id = SimId(2);
        finished.built_permille = 1000;
        let mut out = InstanceBatches::default();
        build_unit_instances(&[], &[site, finished], 0.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
        let frames = out.shape(Shape::Scaffold);
        assert_eq!(frames.len(), 1);
        let site_height = out.shape(Shape::Generator)[0].model_matrix[2][2];
        assert!(frames[0].model_matrix[2][2] > site_height, "the scaffold is as tall as the finished building");
    }

    /// A Directorate structure has no scaffolding: it is drawn whole, its full height, rising out
    /// of the ground as it is built, through a ring of light, under a ring where its top will be
    /// (Cody, 2026-12-11).
    #[test]
    fn a_directorate_structure_rises_whole_through_a_ring_of_light() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let raised = |built_permille: u16| {
            let mut site = unit(1, 0);
            site.blueprint = db.id("power_generator").0;
            site.is_structure = true;
            site.faction = DIRECTORATE;
            site.radius = 20 << 12;
            site.built_permille = built_permille;
            let mut out = InstanceBatches::default();
            build_unit_instances(&[], &[site], 0.0, [0.0, -300.0, 300.0], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
            let body = out.shape(Shape::SurveyGenerator)[0];
            (body.model_matrix[2][2], body.model_matrix[3][2], out.shape(Shape::SurveyRaiseRing).len(), out.shape(Shape::Scaffold).len())
        };
        let (early_height, early_middle, early_rings, scaffolds) = raised(100);
        let (late_height, late_middle, _, _) = raised(900);
        let (_, _, finished_rings, _) = raised(1000);
        assert_eq!(scaffolds, 0, "no scaffolding");
        assert_eq!(early_rings, 2, "a ring on the ground and one where its top will be");
        assert_eq!(finished_rings, 0, "no rings once it is finished");
        assert!((early_height - late_height).abs() < 1e-3, "drawn whole, not grown: {early_height} {late_height}");
        assert!(late_middle > early_middle + early_height * 0.5, "it rises as it is built: {early_middle} then {late_middle}");
    }

    /// A structure's upgrade shows the next tier rising through it as the upgrade goes on.
    #[test]
    fn an_upgrade_shows_the_next_tier_rising_through_the_structure() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut factory = unit(1, 0);
        factory.blueprint = db.id("land_factory_t1").0;
        factory.is_structure = true;
        factory.radius = 40 << 12;
        let into = db.id("land_factory_t2").0;
        let heights = |factory: UnitView| {
            let mut out = InstanceBatches::default();
            build_unit_instances(&[], &[factory], 0.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
            out.shape(Shape::FactoryT2).iter().map(|instance| instance.model_matrix[2][2]).collect::<Vec<f32>>()
        };
        assert!(heights(factory).is_empty(), "no upgrade, no T2 shape");
        let early = heights(UnitView { upgrade: Some((into, 100)), ..factory });
        let late = heights(UnitView { upgrade: Some((into, 900)), ..factory });
        assert_eq!((early.len(), late.len()), (1, 1));
        assert!(late[0] > early[0], "it rises as the upgrade goes on");
    }

    /// What a factory is building stands in its bay, rising as it is built, but not in a
    /// factory that is itself still going up.
    #[test]
    fn a_factory_shows_what_it_is_building_in_its_bay() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut factory = unit(1, 0);
        factory.blueprint = db.id("land_factory_t1").0;
        factory.is_structure = true;
        factory.radius = 30 << 12;
        let bot = db.id("t1_light_walker").0;
        let draw = |factory: UnitView| {
            let mut out = InstanceBatches::default();
            build_unit_instances(&[], &[factory], 0.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
            out.shape(Shape::Bot).iter().map(|instance| instance.model_matrix[2][2]).collect::<Vec<f32>>()
        };
        assert!(draw(factory).is_empty(), "an idle factory's bay is empty");
        let early = draw(UnitView { assembling: Some((bot, 100, 0)), ..factory });
        let late = draw(UnitView { assembling: Some((bot, 900, 0)), ..factory });
        assert_eq!((early.len(), late.len()), (1, 1), "the bot stands in the bay");
        assert!(late[0] > early[0], "it rises as it is built: {early:?} then {late:?}");
        assert!(draw(UnitView { assembling: Some((bot, 500, 0)), built_permille: 500, ..factory }).is_empty(), "not while the factory is unfinished");
    }

    /// A Directorate factory raises what it makes whole through its bay's floor, in a ring of
    /// light, as the Directorate's structures rise out of the ground (Cody, 2026-12-11).
    #[test]
    fn a_directorate_factory_raises_what_it_makes_through_its_bay_floor() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut factory = unit(1, 0);
        factory.blueprint = db.id("land_factory_t1").0;
        factory.is_structure = true;
        factory.faction = DIRECTORATE;
        factory.radius = 30 << 12;
        let bot = db.id("t1_light_walker").0;
        let draw = |permille: u16| {
            let mut out = InstanceBatches::default();
            build_unit_instances(&[], &[UnitView { assembling: Some((bot, permille, 0)), ..factory }], 0.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
            let body = out.shape(Shape::Bot.survey_shape())[0];
            (body.model_matrix[2][2], body.model_matrix[3][2], out.shape(Shape::SurveyRaiseRing).len())
        };
        let (early_height, early_middle, rings) = draw(100);
        let (late_height, late_middle, _) = draw(900);
        assert_eq!(rings, 2, "a ring on the bay floor and one where its top will be");
        assert!((early_height - late_height).abs() < 1e-3, "drawn whole, not grown: {early_height} {late_height}");
        assert!(late_middle > early_middle + early_height * 0.5, "it rises as it is built: {early_middle} then {late_middle}");
    }

    /// An aircraft just made lifts off its factory's bay floor, nearly straight up at first, and
    /// is drawn where the simulation has it once the lift-off is over (Cody, 2026-12-11).
    #[test]
    fn a_new_aircraft_lifts_off_its_factorys_bay() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut factory = unit(1, 0);
        factory.blueprint = db.id("air_factory_t3").0;
        factory.is_structure = true;
        factory.radius = 40 << 12;
        let mut plane = unit(2, 0);
        plane.blueprint = db.id("t3_air_superiority").0;
        plane.radius = 12 << 12;
        plane.facing = [4096, 0];
        let high = 60.0;
        let mut motion = Motion::new();
        let mut draw = |time: f64, plane: UnitView, before: &[UnitView]| {
            motion.time = time;
            let mut out = InstanceBatches::default();
            build_unit_instances(before, &[factory, plane], 1.0, [0.0, -200.0, 150.0], &[], &looks, &[], &Palette::default(), &mut motion, &mut out);
            let drawn = out.shape(Shape::AirSuperiority)[0].model_matrix[3];
            [drawn[0], drawn[2] + 150.0]
        };
        let at = |x: f64| UnitView { x: (x * 4096.0) as i32, z: (high * 4096.0) as i32, ..plane };
        let [x0, z0] = draw(0.0, at(0.0), &[factory]);
        assert!(z0 < 20.0, "it starts on the bay floor, not at its flying height: {z0}");
        assert!(x0.abs() < 1.0);
        let [x1, z1] = draw(LIFT_OFF_SECONDS * 0.4, at(40.0), &[factory, at(36.0)]);
        assert!(z1 > z0 + 20.0 && z1 < high as f32, "it climbs: {z1}");
        assert!(x1 < 10.0, "mostly straight up at first: {x1} of 40");
        let [x2, z2] = draw(LIFT_OFF_SECONDS + 0.1, at(120.0), &[factory, at(116.0)]);
        assert!((x2 - 120.0).abs() < 0.5 && (z2 - high as f32).abs() < 0.5, "then it is where the simulation says: {x2} {z2}");
        // One that simply flies over a factory, seen before, is drawn where it is.
        let mut motion = Motion::new();
        motion.time = 0.0;
        let mut out = InstanceBatches::default();
        build_unit_instances(&[factory, at(-4.0)], &[factory, at(0.0)], 1.0, [0.0, -200.0, 150.0], &[], &looks, &[], &Palette::default(), &mut motion, &mut out);
        assert!((out.shape(Shape::AirSuperiority)[0].model_matrix[3][2] + 150.0 - high as f32).abs() < 0.5);
    }

    /// Working lights shine while a unit works, and dim when it stops.
    #[test]
    fn working_lights_shine_only_at_work() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut factory = unit(1, 0);
        factory.blueprint = db.id("land_factory_t1").0;
        factory.is_structure = true;
        let mut busy = factory;
        busy.id = SimId(2);
        busy.working = true;
        let mut out = InstanceBatches::default();
        build_unit_instances(&[], &[factory, busy], 0.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
        let lights: Vec<u8> = out.shape(Shape::Factory).iter().map(|instance| instance.glow[3]).collect();
        assert_eq!(lights[0], 0);
        assert!(lights[1] >= 180, "busy lights shine: {}", lights[1]);
    }

    #[test]
    fn units_wear_armor_apart_from_their_team_color_and_glow_only_once_built() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut generator = unit(1, 0);
        generator.blueprint = db.id("power_generator").0;
        generator.is_structure = true;
        let mut site = generator;
        site.id = SimId(2);
        site.built_permille = 500;
        let mut out = InstanceBatches::default();
        build_unit_instances(&[], &[generator, site], 0.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
        let [finished, building] = out.shape(Shape::Generator) else { panic!("two generators") };
        assert_eq!(finished.color[..3], BLUE, "the trim is the team's own color");
        assert_ne!(bytes(BLUE), finished.hull, "the armor is not the team color");
        assert_ne!(finished.glow, finished.hull, "a finished generator glows");
        assert_eq!(building.glow, building.hull, "a generator being built does not glow yet");
        assert!(building.hull[0] < finished.hull[0], "a site looks unfinished");
    }

    /// A structure stands a little inside its footprint, on a foundation wider than all of it,
    /// so that a strip of floor shows between neighbors for the wiring between them. Walls fill
    /// their footprints, to join up.
    #[test]
    fn structures_leave_a_strip_of_floor_between_neighbors_but_walls_join_up() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let footprint = 20.0;
        let mut generator = unit(1, 0);
        (generator.blueprint, generator.is_structure, generator.radius) = (db.id("power_generator").0, true, (footprint * 0.5 * 4096.0) as i32);
        let wall = UnitView { id: SimId(2), blueprint: db.id("wall").0, ..generator };
        let mut out = InstanceBatches::default();
        build_unit_instances(&[], &[generator, wall], 1.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
        let width = |instance: &UnitInstanceRaw| instance.model_matrix[0][0].hypot(instance.model_matrix[0][1]);
        assert!((width(&out.shape(Shape::Generator)[0]) - footprint * STRUCTURE_SHARE).abs() < 1e-3, "the generator stands inside its footprint");
        assert!(width(&out.shape(Shape::Apron)[0]) > footprint, "on a foundation wider than all of it");
        assert!((width(&out.shape(Shape::Wall)[0]) - footprint).abs() < 1e-3, "a wall fills its footprint");
        let generator = &out.shape(Shape::Generator)[0];
        let bottom = generator.model_matrix[3][2] - generator.model_matrix[2][2] * 0.5;
        // The middle it is given is half its footprint above the ground, as before it shrank.
        assert!((bottom + footprint * 0.5).abs() < 1e-3, "and stands on the ground: {bottom}");
    }

    #[test]
    fn rollout_lanes_belong_to_land_factories_on_the_map() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut motion = Motion::new();
        let mut out = InstanceBatches::default();
        let mut factory = UnitView { blueprint: db.id("land_factory_t3").0, is_structure: true, ..unit(1, 0) };
        let air = UnitView { id: SimId(2), blueprint: db.id("air_factory_t2").0, ..factory };
        let draw = |factory, motion: &mut Motion, out: &mut InstanceBatches| {
            out.clear();
            build_unit_instances(&[], &[factory, air], 1.0, [0.0; 3], &[], &looks, &[], &Palette::default(), motion, out);
        };
        draw(factory, &mut motion, &mut out);
        assert!(out.shape(Shape::Scar).is_empty(), "the portrait has no surrounding map terrain");
        motion.set_ground(crate::render::camera::HeightField::new(5, vec![0; 25], 20.0, 1.0));
        factory.built_permille = 0;
        draw(factory, &mut motion, &mut out);
        let [site] = out.shape(Shape::Scar) else { panic!("only the land factory has rollout lanes") };
        let initial = site.color[1];
        factory.built_permille = 1000;
        draw(factory, &mut motion, &mut out);
        let [yard] = out.shape(Shape::Scar) else { panic!("one factory yard") };
        assert!(yard.model_matrix[0][0] > yard.model_matrix[1][1], "exits are on the east-west axis");
        assert!(yard.color[1] > initial, "traffic wear strengthens as the yard is completed");
    }

    /// On a slope a structure stands level at the highest ground under it, on a foundation that
    /// reaches below the lowest, rather than sinking into the hill on one side.
    #[test]
    fn a_structure_on_a_slope_stands_level_on_a_slab_down_to_the_ground() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        // Ground rising one unit for each unit east.
        let samples = 101;
        let heights: Vec<i16> = (0..samples * samples).map(|index| ((index % samples) * 16 * 20) as i16).collect();
        let mut motion = Motion::new();
        motion.set_ground(crate::render::camera::HeightField::new(samples, heights, 20.0, 1.0 / 16.0));
        let (footprint, x, y) = (40.0_f64, 1_000.0_f64, 1_000.0_f64);
        let raw = |value: f64| (value * 4096.0) as i32;
        let mut generator = unit(1, 0);
        // Its middle half its footprint above the ground at its middle, as the simulation has it.
        (generator.blueprint, generator.is_structure, generator.radius) = (db.id("power_generator").0, true, raw(footprint * 0.5));
        (generator.x, generator.y, generator.z) = (raw(x), raw(y), raw(x + footprint * 0.5));
        let mut out = InstanceBatches::default();
        build_unit_instances(&[], &[generator], 1.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut motion, &mut out);
        let half = footprint * 0.5 * f64::from(APRON_WIDTH);
        let (low, high) = (x - half, x + half);
        let body = &out.shape(Shape::Generator)[0];
        let foot = f64::from(body.model_matrix[3][2] - body.model_matrix[2][2] * 0.5);
        assert!((foot - high).abs() < 0.05, "it stands at the highest ground under it, {high}, not {foot}");
        // The foundation keeps its own thickness, its concrete (the lower six tenths of its box)
        // topping out just above where it stands; stretched, its top sank into the hill.
        let slab = &out.shape(Shape::Apron)[0];
        assert!((slab.model_matrix[2][2] - APRON_HEIGHT).abs() < 1e-4, "the foundation is not stretched to reach the ground");
        let (slab_bottom, concrete_top) = (f64::from(slab.model_matrix[3][2] - slab.model_matrix[2][2] * 0.5), f64::from(slab.model_matrix[3][2] + slab.model_matrix[2][2] * 0.1));
        assert!(concrete_top > foot && concrete_top < foot + 0.5, "its concrete tops out just above where it stands: {concrete_top} against {foot}");
        // A plain footing under it reaches below the lowest ground, up into the foundation.
        let footing = &out.shape(Shape::Footing)[0];
        let (footing_bottom, footing_top) = (f64::from(footing.model_matrix[3][2] - footing.model_matrix[2][2] * 0.5), f64::from(footing.model_matrix[3][2] + footing.model_matrix[2][2] * 0.5));
        assert!(footing_bottom < low, "its footing reaches below the lowest ground, {low}: {footing_bottom}");
        assert!(footing_top > slab_bottom, "and up into the foundation: {footing_top} against {slab_bottom}");
        assert!(out.pads.len() == 1 && out.pads[0].built && (out.pads[0].half - half).abs() < 1e-3, "one finished slab to grade round: {:?}", out.pads);
        assert!((out.pads[0].level - high).abs() < 0.05, "its ground is graded to where it stands");
    }

    /// On flat ground a structure needs no footing under its foundation.
    #[test]
    fn a_structure_on_flat_ground_has_no_footing() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut motion = Motion::new();
        motion.set_ground(crate::render::camera::HeightField::new(101, vec![160; 101 * 101], 20.0, 1.0 / 16.0));
        let raw = |value: f64| (value * 4096.0) as i32;
        let mut generator = unit(1, 0);
        (generator.blueprint, generator.is_structure, generator.radius) = (db.id("power_generator").0, true, raw(20.0));
        (generator.x, generator.y, generator.z) = (raw(1_000.0), raw(1_000.0), raw(30.0));
        let mut out = InstanceBatches::default();
        build_unit_instances(&[], &[generator], 1.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut motion, &mut out);
        assert_eq!(out.shape(Shape::Apron).len(), 1);
        assert!(out.shape(Shape::Footing).is_empty());
    }

    /// Each player's units wear the color they were given before the match; with ally colors
    /// shared, every ally's wear the one lighter shade of the team's, so that the person's own
    /// stand apart from theirs either way.
    #[test]
    fn units_wear_their_players_color_or_with_shared_colors_the_allies_shade() {
        use crate::player_colors::{AllyColors, PlayerColors, BLUE_ALLIES, BLUE_SIDE};
        use crate::sim::components::PlayerId;
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut generator = unit(1, 0);
        (generator.blueprint, generator.is_structure, generator.owner) = (db.id("power_generator").0, true, Some(PlayerId(0)));
        // A 3v3: Blue's players are 0, 2, and 4.
        let first_ally = UnitView { id: SimId(2), ally: true, owner: Some(PlayerId(2)), ..generator };
        let second_ally = UnitView { id: SimId(3), ally: true, owner: Some(PlayerId(4)), ..generator };
        let colors = PlayerColors::assign(&[Team::Blue, Team::Red, Team::Blue, Team::Red, Team::Blue, Team::Red]);
        let drawn = |mode| {
            let mut out = InstanceBatches::default();
            build_unit_instances(&[], &[generator, first_ally, second_ally], 0.0, [0.0; 3], &[], &looks, &[], &colors.shown(mode), &mut Motion::new(), &mut out);
            out.shape(Shape::Generator).iter().map(|generator| <[f32; 3]>::try_from(&generator.color[..3]).expect("a color")).collect::<Vec<_>>()
        };
        assert_eq!(drawn(AllyColors::Unique), [BLUE, BLUE_SIDE[1].trim, BLUE_SIDE[2].trim], "each ally in their own color");
        assert_eq!(drawn(AllyColors::Shared), [BLUE, BLUE_ALLIES.trim, BLUE_ALLIES.trim], "every ally in the one shade");
    }

    #[test]
    fn each_unit_is_drawn_with_its_blueprints_shape() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut tank = unit(1, 0);
        tank.blueprint = db.id("t1_medium_tank").0;
        let mut generator = unit(2, 0);
        generator.blueprint = db.id("power_generator").0;
        generator.is_structure = true;
        let mut out = InstanceBatches::default();
        build_unit_instances(&[], &[tank, generator], 0.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
        assert_eq!(out.shape(Shape::Tank).len(), 1);
        assert_eq!(out.shape(Shape::Generator).len(), 1);
        assert_eq!(out.shape(Shape::Cube).len(), 0);
        assert_eq!(out.shape(Shape::TankHull).len(), 1, "a tank is drawn as a hull and a turret");
        assert_eq!(out.shape(Shape::Apron).len(), 1, "and the generator stands on its foundation");
        assert_eq!(out.total(), 4);
    }

    fn facing(instance: &UnitInstanceRaw) -> [f32; 2] {
        let [x, y, ..] = instance.model_matrix[1];
        let size = x.hypot(y);
        [x / size, y / size]
    }

    /// A turret drawn on its own stands where its gun is mounted in the blueprint, and rests
    /// the same way, and every mounted gun is drawn on a turret of its own: so that shots are
    /// seen to leave the turret that fires them.
    #[test]
    fn every_turret_drawn_stands_where_its_gun_is_mounted() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        for unit in db.iter() {
            let look = &looks[usize::from(unit.id.0)];
            let weapons: Vec<_> = unit.weapon.iter().chain(&unit.extra_weapons).collect();
            for mount in look.turrets.iter().flatten() {
                let weapon = weapons
                    .get(usize::from(mount.weapon))
                    .unwrap_or_else(|| panic!("{} has no weapon {}", unit.key, mount.weapon));
                assert!(
                    usize::from(mount.weapon) <= 3,
                    "{}'s weapon {} has a turret the view shows",
                    unit.key,
                    mount.weapon
                );
                // A gun the blueprint mounts somewhere is drawn there. One it fires from the middle
                // may stand anywhere on the hull: its shots are drawn leaving its muzzle all the same.
                if weapon.mount != [crate::math::fp::Fp::ZERO; 2] {
                    let [right, forward] = weapon.mount.map(|axis| axis.to_num::<f32>());
                    let drawn = [mount.at[0] * look.size, mount.at[1] * look.size];
                    assert!(
                        (drawn[0] - right).hypot(drawn[1] - forward) < 1.0,
                        "{}'s turret {} is drawn at {drawn:?}, mounted at {right}, {forward}",
                        unit.key,
                        mount.weapon
                    );
                }
                assert!(
                    mount.aft || !weapon.aft,
                    "{}'s turret {} rests the way its gun does",
                    unit.key,
                    mount.weapon
                );
            }
            for (index, _) in weapons.iter().enumerate().filter(|(_, weapon)| weapon.mount != [crate::math::fp::Fp::ZERO; 2]) {
                assert!(look.turrets.iter().flatten().any(|mount| usize::from(mount.weapon) == index), "{}'s weapon {index} is mounted but not drawn on a turret", unit.key);
            }
        }
    }

    /// A unit too far off to be more than its dot is drawn from one plain box, in place of its
    /// hull, body, and turrets: the same dot, in the same place and color, for a fraction of
    /// the triangles. Any nearer, it is still its own model.
    #[test]
    fn a_unit_far_enough_to_be_only_a_dot_is_drawn_from_one_box() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let look = &looks[usize::from(db.id("t3_battleship").0)];
        let mut ship = unit(1, 0);
        ship.blueprint = db.id("t3_battleship").0;
        ship.radius = db.get(db.id("t3_battleship")).radius.to_bits();
        ship.facing = [0, 4096];
        let draw = |height: f64| {
            let mut out = InstanceBatches::default();
            build_unit_instances(&[ship], &[ship], 1.0, [0.0, 0.0, height], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
            out
        };
        let near = draw(500.0);
        assert!(near.shape(Shape::Cube).is_empty(), "close up it is its own model");
        assert_eq!(near.shape(Shape::NavalTurret).len(), 3);
        let body = near.shape(look.shape)[0];
        // The distance at which the shader has it wholly a dot.
        let dot_distance = f64::from(body.model_matrix[0][1].hypot(body.model_matrix[0][0]) / LOD_DOT_RATIO);
        let closer = draw(dot_distance * 0.99);
        assert!(closer.shape(Shape::Cube).is_empty() && closer.shape(look.shape).len() == 1, "still partly its model just short of that");
        let far = draw(dot_distance * 1.01);
        assert_eq!(far.total(), 1, "one box for the hull, the body, and the turrets");
        let dot = far.shape(Shape::Cube)[0];
        assert_eq!(dot.color, body.color, "the dot keeps its team color and size");
        assert_eq!(dot.model_matrix[..3], body.model_matrix[..3], "and the size it is judged far by");
    }

    /// Structures and wrecks too. What never becomes a dot, such as a structure's foundation,
    /// is drawn as it was.
    #[test]
    fn a_far_structure_and_a_far_wreck_are_each_drawn_from_one_box() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let key = db.id("t3_artillery");
        let look = &looks[usize::from(key.0)];
        let base = look.base.expect("the T3 artillery stands on an emplacement");
        let mut gun = unit(1, 0);
        gun.blueprint = key.0;
        gun.radius = db.get(key).radius.to_bits();
        gun.is_structure = true;
        let draw = |height: f64| {
            let mut out = InstanceBatches::default();
            build_unit_instances(&[], &[gun], 0.0, [0.0, 0.0, height], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
            out
        };
        let near = draw(300.0);
        assert!(near.shape(Shape::Cube).is_empty() && near.shape(look.shape).len() == 1 && near.shape(base).len() == 1);
        let far = draw(1.0e6);
        assert_eq!(far.shape(Shape::Cube).len(), 1);
        assert!(far.shape(look.shape).is_empty() && far.shape(base).is_empty(), "neither its gun nor its emplacement is sent");
        assert_eq!(far.shape(Shape::Apron).len(), near.shape(Shape::Apron).len(), "its foundation is drawn as before");

        let tank = &looks[usize::from(db.id("t1_medium_tank").0)];
        let wreck = |height: f64| {
            let mut out = InstanceBatches::default();
            wreck_model_instances([0.0, 0.0, 4.5], 9.0, tank, [1.0, 0.0], [0.0, 0.0, height], None, &mut out);
            out
        };
        assert!(wreck(500.0).shape(Shape::Cube).is_empty());
        let far = wreck(1.0e6);
        assert_eq!((far.total(), far.shape(Shape::Cube).len()), (1, 1));
    }

    /// The box's dot is the whole square, as a model's is: its corners lie in all four quarters,
    /// which is all the shader takes from a shape once it is a dot. And what has no dot, such as
    /// a selection ring, is never taken for one however far off.
    #[test]
    fn the_box_makes_a_whole_dot_and_what_has_no_dot_is_never_one() {
        let set = super::super::meshes::MeshSet::build();
        let range = set.ranges[Shape::Cube as usize].clone();
        let mut quarters = [false; 4];
        for &index in &set.indices[range.start as usize..range.end as usize] {
            let [x, y, _] = set.vertices[index as usize].position;
            assert!(x != 0.0 && y != 0.0);
            quarters[usize::from(x > 0.0) * 2 + usize::from(y > 0.0)] = true;
        }
        assert_eq!(quarters, [true; 4]);
        let far = [0.0, 0.0, 1.0e6];
        assert!(is_dot(&instance([0.0; 3], [10.0; 3], NORTH, BLUE, UNIT_ICON_PX, far)));
        assert!(!is_dot(&instance([0.0; 3], [10.0; 3], NORTH, BLUE, NO_ICON, far)));
    }

    /// A ship is drawn with as many tactical missile defense mounts as its blueprint gives it:
    /// the cruiser and the battleship two, the battlecruiser one, and a ship without the defense
    /// none.
    #[test]
    fn every_ship_shows_each_of_its_missile_defense_mounts() {
        let db = BlueprintDb::standard();
        let mut checked = 0;
        for unit in db.iter().filter(|unit| unit.movement == crate::sim::components::MoveClass::Naval) {
            let drawn = super::super::meshes::missile_defense_mounts(unit_look(&unit.key).shape).len();
            let carried = unit.missile_defense.filter(|defense| !defense.strategic).map_or(0, |defense| usize::from(defense.mounts));
            assert_eq!(drawn, carried, "{} is drawn with {drawn} missile defense mounts and carries {carried}", unit.key);
            checked += usize::from(carried > 0);
        }
        assert_eq!(checked, 3, "the cruiser, the battleship, and the battlecruiser");
    }

    /// A laser's beam is drawn leaving the lens of the turret that fired it, at the turret's
    /// height on the deck, not the top of the unit the simulation fires from, and only that
    /// turret flashes: the battlecruiser's aft turret, firing east, here.
    #[test]
    fn a_beam_leaves_the_lens_of_the_turret_that_fired_it_and_only_that_turret_flashes() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let key = db.id("t3_battlecruiser");
        let look = &looks[usize::from(key.0)];
        let mut ship = unit(1, 0);
        ship.blueprint = key.0;
        ship.radius = db.get(key).radius.to_bits();
        ship.facing = [0, 4096];
        let raw = |value: f64| (value * 4096.0) as i32;
        // The aft laser is mounted 31 astern, and the simulation fires it from the unit's top.
        let (from, to) = ([0.0, -31.0, 40.0], [300.0, -31.0, 0.0]);
        let muzzle = laser_muzzle(look, &ship, from, to);
        let lens = super::super::meshes::LASER_LENS.map(|share| f64::from(share * look.size));
        assert!((muzzle[0] - lens[0]).abs() < 0.01 && (muzzle[1] + 31.0).abs() < 0.01, "the lens is out from the aft mount towards the target: {muzzle:?}");
        assert!((muzzle[2] - (f64::from(-0.2 * look.size) + lens[1])).abs() < 0.01 && muzzle[2] < 0.0, "at the turret's height on the quarterdeck: {muzzle:?}");

        let beam = ProjectileView { id: SimId(9), team: Team::Blue, x: raw(to[0]), y: raw(to[1]), z: 0, kind: ProjectileKind::Beam, source: SimId(1), from: Some(from.map(raw)), splash: 0 };
        let mut motion = Motion::new();
        motion.time = 1.0;
        motion.note_beams(&[beam], &[ship], &looks);
        let mut out = InstanceBatches::default();
        build_unit_instances(&[ship], &[ship], 1.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut motion, &mut out);
        let turrets = out.shape(Shape::LaserTurret);
        assert_eq!(turrets.len(), 2, "a laser turret forward and one aft");
        let (fore, aft) = if turrets[0].model_matrix[3][1] > turrets[1].model_matrix[3][1] { (turrets[0], turrets[1]) } else { (turrets[1], turrets[0]) };
        assert!(aft.glow[3] > 200 && fore.glow[3] == 0, "only the turret that fired flashes: fore {}, aft {}", fore.glow[3], aft.glow[3]);
    }

    /// Each of a battleship's turrets turns to its own gun's aim, where it stands on the hull,
    /// and turns with the hull while its gun has no aim.
    #[test]
    fn a_battleships_turrets_each_turn_to_their_own_guns_aim() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let look = &looks[usize::from(db.id("t3_battleship").0)];
        let mut ship = unit(1, 0);
        ship.blueprint = db.id("t3_battleship").0;
        ship.radius = db.get(db.id("t3_battleship")).radius.to_bits();
        ship.facing = [0, 4096];
        let draw = |ship: UnitView| {
            let mut out = InstanceBatches::default();
            build_unit_instances(&[ship], &[ship], 1.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
            out.shape(Shape::NavalTurret).iter().map(|turret| (facing(turret), [turret.model_matrix[3][0], turret.model_matrix[3][1]])).collect::<Vec<_>>()
        };
        let resting = draw(ship);
        assert_eq!(resting.len(), 3, "three turrets");
        for ((heading, at), mount) in resting.iter().zip(look.turrets.iter().flatten()) {
            assert!((heading[1] - if mount.aft { -1.0 } else { 1.0 }).abs() < 1e-3, "turret {} rests {}: {heading:?}", mount.weapon, if mount.aft { "aft" } else { "forward" });
            assert!((at[1] - mount.at[1] * look.size).abs() < 1e-3 && at[0].abs() < 1e-3, "turret {} stands at its mount, north of the middle: {at:?}", mount.weapon);
        }
        // Each gun aims somewhere else: east, west and north-east.
        ship.aim = [4096, 0];
        ship.extra_aims = [[-4096, 0], [2896, 2896], [0, 0]];
        let aimed = draw(ship);
        for ((heading, _), expected) in aimed.iter().zip([[1.0, 0.0], [-1.0, 0.0], [FRAC_1_SQRT_2, FRAC_1_SQRT_2]]) {
            assert!((heading[0] - expected[0]).abs() < 1e-3 && (heading[1] - expected[1]).abs() < 1e-3, "aimed {heading:?}, not {expected:?}");
        }
        // Turned east, the hull carries its turrets round with it.
        ship.facing = [4096, 0];
        let east = draw(UnitView { aim: [0, 0], extra_aims: [[0; 2]; 3], pitches: [0; 4], ..ship });
        let front = look.turrets[0].expect("a front turret").at[1] * look.size;
        assert!((east[0].1[0] - front).abs() < 1e-3 && east[0].1[1].abs() < 1e-3, "the front turret is east of the middle: {:?}", east[0].1);
    }

    /// Every weapon that fires shells, flak, or bombs has a look for its shots, and every unit's
    /// table holds a look for each, by its blast, so that no shot is left a plain yellow tracer.
    #[test]
    fn every_shell_flak_and_bomb_weapon_has_a_look() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut checked = 0;
        for unit in db.iter() {
            for weapon in unit.weapon.iter().chain(&unit.extra_weapons).filter(|weapon| matches!(weapon.kind, WeaponKind::Shell | WeaponKind::Flak | WeaponKind::Bomb)) {
                let look = ShotLook::of(weapon).unwrap_or_else(|| panic!("{}: no look for its {:?}", unit.key, weapon.kind));
                let table = looks[usize::from(unit.id.0)].shots;
                assert!(table.iter().flatten().any(|shot| *shot == (weapon.splash_radius.to_bits(), look)), "{}: its table {table:?} lacks {look:?}", unit.key);
                checked += 1;
            }
        }
        assert!(checked > 30, "only {checked} weapons");
    }

    /// The look of a shell from a unit of `key`, drawn halfway through its flight, and the
    /// length it is drawn.
    fn fired_by(key: &str, under_water: bool) -> (ShotStyle, Shape, f32) {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let unit = db.get(db.id(key));
        let weapon = unit.weapon.expect("it has a weapon");
        let projectile = ProjectileView { splash: weapon.splash_radius.to_bits(), x: 4096 * 10, ..shell(1, 1) };
        let style = ShotStyle::resolve(&projectile, looks.get(usize::from(unit.id.0)), under_water);
        let mut out = InstanceBatches::default();
        build_projectile_instances(
            &[shell(1, 1)],
            &[projectile],
            &[],
            0.5,
            [0.0; 3],
            &|_| style,
            &|_| None,
            None,
            &mut out,
        );
        let (shape, part) = [Shape::Shell, Shape::Round]
            .into_iter()
            .find_map(|shape| out.shape(shape).first().map(|part| (shape, *part)))
            .expect("it is drawn");
        let length = part.model_matrix[0][0]
            .hypot(part.model_matrix[0][1])
            .hypot(part.model_matrix[0][2]);
        (style, shape, length)
    }

    /// Artillery fires rounds, not tracers, the heavier the bigger: T3's larger than T2's, and
    /// T2's than T1's. A battleship's main guns fire T2 artillery's round. Tanks fire tracers.
    #[test]
    fn artillery_and_battleships_fire_rounds_the_heavier_the_bigger() {
        let (light, heavy, siege, battleship) = (fired_by("t1_light_artillery", false), fired_by("t2_artillery", false), fired_by("t3_artillery", false), fired_by("t3_battleship", false));
        for (style, shape, _) in [light, heavy, siege] {
            assert_eq!((style.look, shape), (ShotLook::Artillery, Shape::Round));
        }
        assert_eq!((battleship.0.look, battleship.1), (ShotLook::HeavyGun, Shape::Round));
        assert!(siege.2 > heavy.2 && heavy.2 > light.2, "rounds by tier: {} {} {}", light.2, heavy.2, siege.2);
        assert!((battleship.2 - heavy.2).abs() < 1e-3, "a battleship's round is T2 artillery's: {} and {}", battleship.2, heavy.2);
        assert_eq!(fired_by("t1_medium_tank", false).0.look, ShotLook::Tracer);
        assert_eq!(fired_by("t2_flak", false).0.look, ShotLook::Flak);
        assert_eq!(fired_by("t1_bomber", false).0.look, ShotLook::Bomb);
    }

    /// A destroyer's anti-air gun and its torpedoes both have no blast: a shot that starts under
    /// the water is a torpedo, and one over it anti-air. Out of sight, a shot is guessed from
    /// its blast.
    #[test]
    fn shots_with_the_same_blast_are_told_apart_by_the_water_and_unseen_ones_guessed() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let destroyer = looks.get(usize::from(db.id("t2_destroyer").0));
        assert_eq!(ShotStyle::resolve(&shell(1, 1), destroyer, true).look, ShotLook::Torpedo);
        assert_eq!(ShotStyle::resolve(&shell(1, 1), destroyer, false).look, ShotLook::Tracer);
        let guess = |splash: i32| ShotStyle::resolve(&ProjectileView { splash: splash << 12, ..shell(1, 1) }, None, false).look;
        assert_eq!([guess(0), guess(20), guess(70)], [ShotLook::Tracer, ShotLook::Cannon, ShotLook::Artillery]);
    }

    /// A missile points the way it flies, up and down as well as across the ground: one climbing
    /// steeply from its launcher, or going straight up, is drawn nose up, not level and side on to
    /// its own trail.
    #[test]
    fn missiles_point_the_way_they_fly_up_and_down_too() {
        let missile = |kind: ProjectileKind, dx: i32, dz: i32| {
            let before = ProjectileView { kind, ..shell(1, 1) };
            let after = ProjectileView { x: 4096 * dx, z: 4096 * dz, ..before };
            let mut out = InstanceBatches::default();
            build_projectile_instances(
                &[before],
                &[after],
                &[],
                0.5,
                [0.0; 3],
                &|projectile| ShotStyle::guess(projectile, false),
                &|_| None,
                None,
                &mut out,
            );
            let nose = out.shape(Shape::Missile)[0].model_matrix[1];
            let length = nose[0].hypot(nose[1]).hypot(nose[2]);
            [nose[0] / length, nose[1] / length, nose[2] / length]
        };
        let climbing = missile(ProjectileKind::TacticalMissile, 10, 10);
        assert!((climbing[0] - climbing[2]).abs() < 1e-3 && climbing[2] > 0.7, "climbing at 45 degrees: {climbing:?}");
        let rising = missile(ProjectileKind::StrategicMissile, 0, 30);
        assert!(rising[2] > 0.999, "straight up: {rising:?}");
        let level = missile(ProjectileKind::TacticalMissile, 30, 0);
        assert!(level[0] > 0.999 && level[2].abs() < 1e-3, "level: {level:?}");
    }

    /// A shell on the tick it was fired has already flown a tick, so it is drawn from its gun,
    /// not from where that tick took it.
    #[test]
    fn a_new_shell_is_drawn_leaving_its_gun() {
        let fired = ProjectileView { x: 4096 * 60, from: Some([4096 * 10, 0, 0]), ..shell(1, 1) };
        let draw = |alpha: f64| {
            let mut out = InstanceBatches::default();
            build_projectile_instances(
                &[],
                &[fired],
                &[],
                alpha,
                [0.0; 3],
                &|projectile| ShotStyle::guess(projectile, false),
                &|_| None,
                None,
                &mut out,
            );
            out.shape(Shape::Shell)[0].model_matrix[3][0]
        };
        assert!((draw(0.0) - 10.0).abs() < 1e-3, "at the gun: {}", draw(0.0));
        assert!((draw(0.5) - 35.0).abs() < 1e-3, "halfway out: {}", draw(0.5));
        assert!((draw(1.0) - 60.0).abs() < 1e-3, "where the tick took it: {}", draw(1.0));
    }

    /// Every weapon that fires something drawn, on every unit and structure, has somewhere it
    /// is seen to leave from: a muzzle or a launcher's mouth on the part that carries it, so
    /// that its shots leave the gun, with a flash and smoke there, and not the top of the unit.
    /// The strategic silos fire out of their open doors, at the middle of their roofs, where the
    /// simulation fires from.
    #[test]
    fn every_weapon_has_a_muzzle_drawn() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut bare = Vec::new();
        // An experimental's placeholder has no turret of its own for each of its guns; they fire
        // from its body until its model is made.
        for unit in db.iter().filter(|unit| !crate::experimentals::is_experimental(&unit.key)) {
            let look = &looks[usize::from(unit.id.0)];
            for (index, gun) in look.guns.iter().enumerate() {
                let Some(gun) = gun else { continue };
                if gun.kind == ProjectileKind::StrategicMissile
                    && matches!(look.shape, Shape::NukeSilo)
                {
                    continue;
                }
                // Torpedoes go into the water from under the unit that looses them, where the
                // simulation does, with a ring of foam: there is no barrel to see them leave.
                let weapons: Vec<_> = std::iter::once(unit.weapon.as_ref())
                    .chain(unit.extra_weapons.iter().map(Some))
                    .collect();
                if weapons[index].is_some_and(|weapon| weapon.targets == Targets::Naval)
                    && !unit.is_air()
                {
                    continue;
                }
                let weapon = index as u8;
                let mounted: Vec<_> = look
                    .turrets
                    .iter()
                    .flatten()
                    .filter(|mount| mount.weapon == weapon)
                    .collect();
                let drawn = if mounted.is_empty() {
                    look.base.into_iter().chain([look.shape]).any(|shape| {
                        super::super::meshes::muzzles(shape)
                            .iter()
                            .any(|muzzle| muzzle.weapon == weapon)
                    })
                } else {
                    mounted
                        .iter()
                        .all(|mount| !super::super::meshes::muzzles(mount.shape).is_empty())
                };
                if !drawn {
                    bare.push(format!("{} weapon {index}", unit.key));
                }
            }
        }
        assert!(bare.is_empty(), "these fire from nowhere drawn: {bare:?}");
    }

    /// A unit with its gun on top, firing a shell: what it looks like at its muzzle, drawn.
    fn fire(
        key: &str,
        aim: [f32; 2],
        flight: [f64; 3],
    ) -> (
        Motion,
        Vec<UnitLook>,
        UnitView,
        ProjectileView,
        InstanceBatches,
    ) {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut gun = unit(1, 0);
        gun.blueprint = db.id(key).0;
        gun.radius = 4096 * 8;
        gun.facing = [4096, 0];
        gun.aim = aim.map(|axis| (axis * 4096.0) as i32);
        let from = [0, 0, gun.radius];
        let raw = |value: f64| (value * 4096.0) as i32;
        let splash = looks[usize::from(gun.blueprint)].guns[0].map_or(0, |gun| gun.splash);
        let projectile = ProjectileView {
            x: raw(flight[0]),
            y: raw(flight[1]),
            z: from[2] + raw(flight[2]),
            from: Some(from),
            splash,
            ..shell(7, 1)
        };
        let mut motion = Motion::new();
        let mut out = InstanceBatches::default();
        // Drawn a while first, for its turret to turn to its aim.
        for _ in 0..60 {
            build_unit_instances(
                &[gun],
                &[gun],
                1.0,
                [0.0; 3],
                &[],
                &looks,
                &[],
                &Palette::default(),
                &mut motion,
                &mut out,
            );
            out.clear();
        }
        motion.note_shots(&[], &[projectile], &[gun], &looks);
        build_unit_instances(
            &[gun],
            &[gun],
            1.0,
            [0.0; 3],
            &[],
            &looks,
            &[],
            &Palette::default(),
            &mut motion,
            &mut out,
        );
        (motion, looks, gun, projectile, out)
    }

    /// A shell is drawn leaving the muzzle of the gun that fired it, out in front of the turret,
    /// not the top of its unit where the simulation fires it from, and closes onto the path the
    /// simulation flies it on within a moment; and the gun flashes there as it fires.
    #[test]
    fn a_shell_leaves_its_guns_muzzle_and_closes_onto_its_path() {
        let (mut motion, _, gun, projectile, _) =
            fire("t1_medium_tank", [1.0, 0.0], [60.0, 0.0, 0.0]);
        let launches = motion.take_launches();
        assert_eq!(launches.len(), 1, "one shot leaves its gun");
        let muzzle = launches[0].at;
        let size = f64::from(gun.radius) * RAW_TO_WORLD * 2.0;
        assert!(
            muzzle[0] > size * 0.3,
            "out in front of the turret, the way it aims: {muzzle:?}"
        );
        assert!(
            muzzle[1].abs() < size * 0.2,
            "on the turret's line: {muzzle:?}"
        );
        assert!(
            muzzle[2] < f64::from(gun.radius) * RAW_TO_WORLD,
            "below the top of the unit: {muzzle:?}"
        );
        assert!(launches[0].bore > 0.0, "its bore as drawn");
        let drawn = |motion: &Motion| {
            let mut out = InstanceBatches::default();
            build_projectile_instances(
                &[],
                &[projectile],
                &[],
                0.0,
                [0.0; 3],
                &|projectile| ShotStyle::guess(projectile, false),
                &|id| motion.launch_offset(id),
                None,
                &mut out,
            );
            let at = out.shape(Shape::Shell)[0].model_matrix[3];
            [f64::from(at[0]), f64::from(at[1]), f64::from(at[2])]
        };
        let leaving = drawn(&motion);
        assert!(
            (0..3).all(|axis| (leaving[axis] - muzzle[axis]).abs() < 1e-3),
            "drawn at the muzzle as it leaves: {leaving:?}, {muzzle:?}"
        );
        motion.time += LAUNCH_BLEND_SECONDS;
        let later = drawn(&motion);
        let top = f64::from(gun.radius) * RAW_TO_WORLD;
        assert!(
            later[0].abs() < 1e-3 && (later[2] - top).abs() < 1e-3,
            "on the simulation's path once it has closed: {later:?}"
        );
    }

    /// A gun is drawn raised as far as the simulation has laid it, as an artillery piece lobbing
    /// its rounds high is, and follows it as it is laid down again.
    #[test]
    fn a_gun_is_drawn_raised_as_the_simulation_lays_it() {
        let pitch = |motion: &mut Motion, looks: &[UnitLook], gun: UnitView| {
            let mut out = InstanceBatches::default();
            build_unit_instances(
                &[gun],
                &[gun],
                1.0,
                [0.0; 3],
                &[],
                looks,
                &[],
                &Palette::default(),
                motion,
                &mut out,
            );
            out.shape(Shape::Artillery)[0].model_matrix[0][3]
        };
        let (mut motion, looks, mut gun, _, _) =
            fire("t1_light_artillery", [1.0, 0.0], [20.0, 0.0, 20.0]);
        assert_ne!(gun.aim, [0, 0], "the simulation turns it");
        gun.pitches[0] = 2896;
        motion.time += 0.5;
        let raised = pitch(&mut motion, &looks, gun);
        let muzzle = super::super::meshes::muzzles(Shape::Artillery)[0];
        let elevation = raised + muzzle.modeled_pitch();
        assert!(
            (elevation - std::f32::consts::FRAC_PI_4).abs() < 0.05,
            "raised to the 45 degrees it is laid at: {elevation}"
        );
        gun.pitches[0] = 0;
        motion.time += GUN_HOLD_SECONDS + 3.0;
        let level = pitch(&mut motion, &looks, gun) + muzzle.modeled_pitch();
        assert!(level.abs() < 0.02, "and level once it is laid level: {level}");
    }

    /// The battleship's broadside, its three guns firing at once from where each is mounted,
    /// is drawn as each turret firing its own shell, and turrets fired from kick back.
    #[test]
    fn a_broadside_is_drawn_from_each_turret_that_fires_it() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut ship = unit(1, 0);
        ship.blueprint = db.id("t3_battleship").0;
        ship.radius = db.get(db.id("t3_battleship")).radius.to_bits();
        ship.facing = [0, 4096];
        let look = &looks[usize::from(ship.blueprint)];
        let shells: Vec<ProjectileView> = (0..3)
            .map(|weapon| {
                let mount = look.guns[weapon].expect("a gun").mount;
                let from = [
                    (mount[0] * 4096.0) as i32,
                    (mount[1] * 4096.0) as i32,
                    ship.radius,
                ];
                ProjectileView {
                    id: SimId(10 + weapon as u32),
                    x: from[0] + 4096 * 40,
                    y: from[1],
                    z: from[2] + 4096 * 20,
                    from: Some(from),
                    splash: look.guns[weapon].expect("a gun").splash,
                    ..shell(0, 1)
                }
            })
            .collect();
        let mut motion = Motion::new();
        motion.note_shots(&[], &shells, &[ship], &looks);
        let weapons: Vec<u8> = motion.new_shots.iter().map(|shot| shot.weapon).collect();
        assert_eq!(
            weapons,
            vec![0, 1, 2],
            "each shell from the turret mounted where it left"
        );
        let mut out = InstanceBatches::default();
        build_unit_instances(
            &[ship],
            &[ship],
            1.0,
            [0.0; 3],
            &[],
            &looks,
            &[],
            &Palette::default(),
            &mut motion,
            &mut out,
        );
        let launches = motion.take_launches();
        assert_eq!(launches.len(), 3);
        for launch in &launches {
            let weapon = (launch.projectile.id.0 - 10) as usize;
            let mount = look.guns[weapon].expect("a gun").mount;
            // Out along its barrels, which rest facing the bow, or the stern for the aft one.
            assert!(
                (launch.at[1] - f64::from(mount[1])).abs() < 16.0,
                "shell {weapon} leaves its own turret: {:?} against {mount:?}",
                launch.at
            );
        }
        assert!(
            out.shape(Shape::NavalTurret)
                .iter()
                .all(|turret| turret.glow[3] > 200),
            "all three kick back"
        );
        assert!(
            out.shape(Shape::ShipAntiAir)
                .iter()
                .all(|gun| gun.glow[3] == 0),
            "and the anti-air guns, which did not fire, do not"
        );
    }

    /// A gun on an aircraft turns in the simulation, so a gunship's chin turret is drawn turned
    /// as it is, not as the gunship faces.
    #[test]
    fn a_gunships_turret_is_drawn_as_the_simulation_turns_it() {
        let (mut motion, looks, mut gun, _, _) = fire("t2_gunship", [0.0, 0.0], [0.0, -40.0, -20.0]);
        gun.aim = [0, -4096];
        motion.time += 0.5;
        let mut out = InstanceBatches::default();
        build_unit_instances(
            &[gun],
            &[gun],
            1.0,
            [0.0; 3],
            &[],
            &looks,
            &[],
            &Palette::default(),
            &mut motion,
            &mut out,
        );
        let turret = facing(&out.shape(Shape::ChinTurret)[0]);
        assert!(
            turret[1] < -0.95,
            "turned south, though the gunship faces east: {turret:?}"
        );
    }

    #[test]
    fn units_turn_towards_where_they_are_going_and_keep_facing_when_stopped() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut tank = unit(1, 0);
        tank.blueprint = db.id("t1_medium_tank").0;
        let mut moved = tank;
        moved.x = 4096 * 4;
        let mut motion = Motion::new();
        let mut draw = |before: UnitView, after: UnitView| {
            let mut out = InstanceBatches::default();
            build_unit_instances(&[before], &[after], 1.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut motion, &mut out);
            facing(&out.shape(Shape::Tank)[0])
        };
        let start = draw(tank, tank);
        assert!((start[0] - FRAC_1_SQRT_2).abs() < 1e-3, "Blue starts facing the middle of the map: {start:?}");
        let mut now = start;
        for _ in 0..60 {
            now = draw(tank, moved);
        }
        assert!((now[0] - 1.0).abs() < 1e-3 && now[1].abs() < 1e-2, "moving east should face east: {now:?}");
        assert_eq!(draw(moved, moved), now, "a stopped unit keeps its facing");
    }

    #[test]
    fn a_working_builder_turns_to_face_its_work_and_keeps_facing_it() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut rig = unit(1, 0);
        rig.blueprint = db.id("command_rig").0;
        // Directly north-west of the unit, whichever way it was facing.
        let work = [WorkLinkView { builder: SimId(1), target: [-40_960, 40_960, 0], reclaim: false }];
        let mut motion = Motion::new();
        let mut draw = |before: UnitView, links: &[WorkLinkView]| {
            let mut out = InstanceBatches::default();
            build_unit_instances(&[before], &[rig], 1.0, [0.0; 3], &[], &looks, links, &Palette::default(), &mut motion, &mut out);
            facing(&out.shape(Shape::Commander)[0])
        };
        let start = draw(rig, &[]);
        assert!(start[0] > 0.0, "Blue starts out facing the middle of the map: {start:?}");
        let mut now = start;
        for _ in 0..60 {
            now = draw(rig, &work);
        }
        assert!((now[0] + FRAC_1_SQRT_2).abs() < 1e-2 && (now[1] - FRAC_1_SQRT_2).abs() < 1e-2, "should face its work: {now:?}");

        // Being nudged while working must not turn it away.
        let mut nudged = rig;
        nudged.x = -4096 * 4;
        let settled = draw(nudged, &work);
        assert!((settled[0] + FRAC_1_SQRT_2).abs() < 1e-2);
        assert_eq!(draw(rig, &[]), settled, "it keeps facing the same way when the work is done");
    }

    /// Blue starts out facing north-east, and its first factory can be exactly behind it.
    #[test]
    fn a_unit_can_turn_towards_something_exactly_behind_it() {
        let mut heading = [FRAC_1_SQRT_2, FRAC_1_SQRT_2];
        for _ in 0..60 {
            turn_towards(&mut heading, -50.0, -50.0);
        }
        assert!((heading[0] + FRAC_1_SQRT_2).abs() < 1e-3 && (heading[1] + FRAC_1_SQRT_2).abs() < 1e-3, "still facing {heading:?}");
        assert!((heading[0].hypot(heading[1]) - 1.0).abs() < 1e-3, "a heading must stay a unit vector");
    }

    #[test]
    fn turning_takes_the_short_way_round_in_both_directions() {
        for (dx, dy) in [(1.0_f64, 0.2_f64), (0.2, 1.0), (-1.0, 0.1), (0.1, -1.0)] {
            let mut heading = [FRAC_1_SQRT_2, FRAC_1_SQRT_2];
            let target = dy.atan2(dx) as f32;
            let gap = |heading: [f32; 2]| {
                let delta = (heading[1].atan2(heading[0]) - target).rem_euclid(std::f32::consts::TAU);
                delta.min(std::f32::consts::TAU - delta)
            };
            let before = gap(heading);
            turn_towards(&mut heading, dx, dy);
            assert!(gap(heading) < before, "turning towards ({dx}, {dy}) should close the gap");
        }
    }

    #[test]
    fn a_commanders_legs_face_the_way_it_walks_while_its_body_faces_its_work() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut rig = unit(1, 0);
        rig.blueprint = db.id("command_rig").0;
        // Walking east, and building something to the north.
        rig.facing = [4096, 0];
        let work = [WorkLinkView { builder: SimId(1), target: [0, 40_960, 0], reclaim: false }];
        let mut motion = Motion::new();
        let mut out = InstanceBatches::default();
        for _ in 0..60 {
            out.clear();
            build_unit_instances(&[rig], &[rig], 1.0, [0.0; 3], &[], &looks, &work, &Palette::default(), &mut motion, &mut out);
        }
        let legs = facing(&out.shape(Shape::CommanderLegs)[0]);
        let body = facing(&out.shape(Shape::Commander)[0]);
        assert!((legs[0] - 1.0).abs() < 1e-3, "the legs should face east: {legs:?}");
        assert!((body[1] - 1.0).abs() < 1e-2, "the body should face its work to the north: {body:?}");

        // With the work done, the body settles back over its legs.
        for _ in 0..60 {
            out.clear();
            build_unit_instances(&[rig], &[rig], 1.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut motion, &mut out);
        }
        let body = facing(&out.shape(Shape::Commander)[0]);
        assert!((body[0] - 1.0).abs() < 1e-2, "the body should face the way the legs do: {body:?}");
    }

    #[test]
    fn a_tank_drives_one_way_while_its_turret_aims_another() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut tank = unit(1, 0);
        tank.blueprint = db.id("t1_medium_tank").0;
        tank.facing = [4096, 0];
        tank.aim = [0, -4096];
        let mut motion = Motion::new();
        let mut out = InstanceBatches::default();
        for _ in 0..60 {
            out.clear();
            build_unit_instances(&[tank], &[tank], 1.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut motion, &mut out);
        }
        assert!((facing(&out.shape(Shape::TankHull)[0])[0] - 1.0).abs() < 1e-3, "the hull should face east");
        assert!((facing(&out.shape(Shape::Tank)[0])[1] + 1.0).abs() < 1e-2, "the turret should aim south");
    }

    #[test]
    fn a_point_defense_turns_only_its_gun() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut tower = unit(1, 0);
        tower.blueprint = db.id("t1_point_defense").0;
        tower.is_structure = true;
        tower.aim = [-4096, 0];
        let mut out = InstanceBatches::default();
        build_unit_instances(&[tower], &[tower], 1.0, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
        assert_eq!(facing(&out.shape(Shape::PointDefenseBase)[0]), NORTH, "the base stays put");
        assert!((facing(&out.shape(Shape::PointDefense)[0])[0] + 1.0).abs() < 1e-3, "the gun should aim west");
    }

    #[test]
    fn a_units_body_turns_smoothly_between_ticks() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut before = unit(1, 0);
        before.blueprint = db.id("t1_medium_tank").0;
        before.facing = [4096, 0];
        let mut after = before;
        after.facing = [0, 4096];
        let mut out = InstanceBatches::default();
        build_unit_instances(&[before], &[after], 0.5, [0.0; 3], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut out);
        let halfway = facing(&out.shape(Shape::Tank)[0]);
        assert!((halfway[0] - FRAC_1_SQRT_2).abs() < 1e-3 && (halfway[1] - FRAC_1_SQRT_2).abs() < 1e-3, "{halfway:?}");
    }

    #[test]
    fn only_the_builder_doing_the_work_turns_towards_it() {
        let db = BlueprintDb::standard();
        let looks = unit_looks(&db);
        let mut first = unit(1, 0);
        first.blueprint = db.id("t1_engineer").0;
        let mut second = unit(2, 0);
        second.blueprint = db.id("t1_engineer").0;
        let work = [WorkLinkView { builder: SimId(2), target: [-40_960, 0, 0], reclaim: false }];
        let mut motion = Motion::new();
        let units = [first, second];
        let mut out = InstanceBatches::default();
        for _ in 0..60 {
            out.clear();
            build_unit_instances(&units, &units, 1.0, [0.0; 3], &[], &looks, &work, &Palette::default(), &mut motion, &mut out);
        }
        let engineers = out.shape(Shape::Engineer);
        assert!((facing(&engineers[0])[0] - FRAC_1_SQRT_2).abs() < 1e-3, "the idle one stays as it was");
        assert!((facing(&engineers[1])[0] + 1.0).abs() < 1e-2, "the working one faces west");
    }

    #[test]
    fn turning_keeps_the_shape_undistorted() {
        let instance = instance([0.0; 3], [2.0, 2.0, 2.0], [0.6, 0.8], BLUE, 1.0, [0.0; 3]);
        let [right, forward, ..] = instance.model_matrix;
        assert!((right[0] * forward[0] + right[1] * forward[1]).abs() < 1e-6, "the axes must stay square");
        assert_eq!(forward[..2], [1.2, 1.6], "+Y points along the heading");
        assert!(right[0] * forward[1] - right[1] * forward[0] > 0.0, "turning must not mirror the shape");
    }

    /// At the far edge of the largest map, adjacent raw positions must stay distinct after
    /// the conversion to `f32`, which needs the subtraction to happen in `f64`.
    #[test]
    fn camera_relative_conversion_keeps_precision_far_from_the_origin() {
        let far = 81_000 * 4096;
        let eye = [81_000.0, 0.0, 0.0];
        let out = cubes(&[], &[unit(1, far), unit(2, far + 1)], 0.0, eye, &[]);
        let difference = translation(&out[1])[0] - translation(&out[0])[0];
        assert!((difference - 1.0 / 4096.0).abs() < 1e-6, "difference was {difference}");
    }
}

//! Planetfall: how a match opens. Each commander's rig comes down from orbit in an armored drop
//! pod: a streak of re-entry fire across the sky trailing smoke, retro-rockets braking it hard
//! over the ground and blasting up dust, a touchdown that rings the ground with a wave of dust
//! and leaves a crater, and then the pod's four sides blow their bolts and fall open around the
//! commander, venting steam, its nose cap thrown clear. The camera comes down with it, from high
//! over the map to the commander, and hands back to the player where the match always started.
//!
//! Presentation only, on its own clock: the simulation never sees any of it. The commander is
//! already standing at its start in the first snapshot; it is only hidden from view until its pod
//! is down (`Planetfall::without_hidden`). A match played on this machine is held paused while
//! the camera comes down (the game decides that), so nobody loses a moment of play; online, the
//! relay keeps the clock, and the pods simply land where the commanders are.

use super::camera::{Camera, HeightField};
use super::effects::Effects;
use super::instances::{flash_instance, painted, streak_instance, InstanceBatches, Tilt, RAW_TO_WORLD};
use super::meshes::Shape;
use crate::player_colors::Palette;
use crate::sim::components::SimId;
use crate::sim::world::{SimSnapshot, UnitView};

/// When the followed commander's pod touches down, in seconds from the start, and how long it
/// takes to come down from the top of its fall, the last of it braking on its retro-rockets.
pub const FIRST_LANDING: f64 = 4.2;
const FALL_SECONDS: f64 = 3.6;
const RETRO_SECONDS: f64 = 1.0;
/// When the camera hands back to the player, and the match begins.
pub const CAMERA_SECONDS: f64 = FIRST_LANDING + 2.8;
/// How far the other commanders' pods come down after the followed one, one after another,
/// and the latest any lands after it, so that all are down before the match begins.
const STAGGER: f64 = 0.3;
const LATEST_AFTER: f64 = 1.6;
/// Where a pod's fall begins: this high over its landing spot, and this far off to the side it
/// comes from, and how high it is when it fires its retro-rockets.
const START_HEIGHT: f64 = 2_600.0;
const START_REACH: f64 = 1_500.0;
const RETRO_HEIGHT: f64 = 220.0;
/// How the fall speeds up before the retro-rockets fire: 1 for steady, more for faster at the end.
const FALL_POWER: f64 = 1.15;
/// How the pod's sideways reach shrinks with its height: more for a steeper final approach.
const REACH_POWER: f64 = 1.7;
/// How big a pod is, by the commander's radius: wide enough round it, and taller than it.
const POD_WIDTH_PER_RADIUS: f64 = 3.4;
const POD_HEIGHT_PER_RADIUS: f64 = 3.0;
/// After touching down, how long until the sides blow open, and how long they take to fall.
const OPEN_AFTER: f64 = 0.7;
const OPEN_SECONDS: f64 = 0.9;
/// How far the sides fall open, in degrees: flat on the ground.
const OPEN_DEGREES: f64 = 111.0;
/// How long the open pod lies on the ground once the match is under way, and how long it takes
/// to sink out of sight.
const LINGER_SECONDS: f64 = 45.0;
const SINK_SECONDS: f64 = 5.0;
/// How long the crater it leaves is kept, as long as any shell's (`Effects`).
const SCAR_SECONDS: f64 = 245.0;
/// The nose cap's flight when blown off: up, out, how hard it falls, and how fast it tumbles.
const CAP_UP: f64 = 150.0;
const CAP_OUT: f64 = 55.0;
const CAP_FALL: f64 = 320.0;
const CAP_TUMBLE: f64 = 7.0;
/// How often a falling pod leaves a puff of smoke, in seconds.
const TRAIL_EVERY: f64 = 0.03;
/// How long the ground shakes after the followed pod lands, and how hard, in world units.
const SHAKE_SECONDS: f64 = 0.6;
const SHAKE: f64 = 7.0;
/// The camera riding beside the followed pod as it falls: how far from it, its tilt, and which
/// way it looks, in degrees clockwise from north, at the top of the fall and at the bottom.
const CHASE_DISTANCE: [f64; 2] = [1_700.0, 620.0];
const CHASE_PITCH: [f64; 2] = [72.0, 30.0];
/// How far round from the side the pod comes from the camera looks, in degrees: back up its
/// trail, over the map rather than off its edge, at an angle; and how much of its turn from
/// north it keeps as the pod lands.
const SIDE_ON_DEGREES: f64 = 40.0;
const LANDING_YAW_SHARE: f64 = 0.5;
/// Which way a pod comes in from, in degrees clockwise from north, seen from above, when its
/// commander stands at the very middle of the map.
const APPROACH_DEGREES: f64 = -40.0;

/// The pod's armor: a dark olive grey, darker than a unit's, scorched by its fall.
const POD_HULL: [f32; 3] = [0.34, 0.35, 0.31];
const BEACON: [f32; 3] = [1.0, 0.42, 0.12];
const PLASMA: [f32; 3] = [1.0, 0.58, 0.22];
const PLASMA_CORE: [f32; 3] = [1.0, 0.9, 0.65];
const RETRO_FLAME: [f32; 3] = [1.0, 0.78, 0.42];
const TRAIL: [f32; 3] = [0.78, 0.76, 0.72];
const TRAIL_OLD: [f32; 3] = [0.6, 0.6, 0.6];
const DUST: [f32; 3] = [0.58, 0.5, 0.38];
const DUST_OLD: [f32; 3] = [0.5, 0.47, 0.42];
const STEAM: [f32; 3] = [0.92, 0.93, 0.95];
const STEAM_OLD: [f32; 3] = [0.72, 0.74, 0.76];

/// A moment in the entrance worth a sound, for the game to play.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Cue {
    /// The followed pod begins its fall: the roar of re-entry.
    Reentry,
    /// Its retro-rockets fire.
    Retro,
    /// A pod touches down; `followed` for the one the camera is on, which is heard loudest.
    Touchdown { followed: bool },
    /// The followed pod's sides blow open.
    Open,
}

/// Where the camera is to be, for a frame of the entrance.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Shot {
    pub focus: [f64; 2],
    pub altitude: f64,
    /// Degrees clockwise from north.
    pub yaw: f64,
    /// Degrees down from level.
    pub pitch: f64,
}

/// One commander's pod.
#[derive(Clone, Debug)]
struct Pod {
    id: SimId,
    unit: UnitView,
    /// Where it lands: on the ground under the commander.
    ground: [f64; 3],
    width: f64,
    height: f64,
    /// When it touches down, on the entrance's clock.
    lands_at: f64,
    /// Which way it comes in from, a unit vector across the ground.
    from: [f64; 2],
    seed: u64,
    /// The next time it leaves a puff of smoke, and whether it has touched down and opened.
    next_puff: f64,
    landed: bool,
    opened: bool,
    /// Whether its fall and its retro-rockets have been heard.
    cued: bool,
    retro_cued: bool,
}

/// The entrance under way: its pods, its effects on a clock of its own, and the cues not yet heard.
pub struct Planetfall {
    pods: Vec<Pod>,
    effects: Effects,
    time: f64,
    followed: Option<SimId>,
    cues: Vec<Cue>,
}

impl Planetfall {
    /// An entrance for every commander in `snapshot` (as `is_commander` says), the camera on
    /// `followed`'s, if given and there, or else on the first. `None` if there is none. Each
    /// pod comes in from over the map, from the side of `middle`, its middle.
    pub fn new(snapshot: &SimSnapshot, is_commander: impl Fn(&UnitView) -> bool, heights: &HeightField, followed: Option<SimId>, middle: [f64; 2]) -> Option<Self> {
        let commanders: Vec<&UnitView> = snapshot.units.iter().filter(|unit| is_commander(unit)).collect();
        let followed = followed.filter(|id| commanders.iter().any(|unit| unit.id == *id)).or_else(|| commanders.first().map(|unit| unit.id))?;
        let mut later = 0;
        let pods = commanders
            .iter()
            .map(|unit| {
                let seed = u64::from(unit.id.0).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x51a7;
                let lands_at = if unit.id == followed {
                    FIRST_LANDING
                } else {
                    later += 1;
                    FIRST_LANDING + (STAGGER * f64::from(later)).min(LATEST_AFTER)
                };
                let radius = f64::from(unit.radius) * RAW_TO_WORLD;
                let (x, y) = (f64::from(unit.x) * RAW_TO_WORLD, f64::from(unit.y) * RAW_TO_WORLD);
                // From over the map, so that its trail is drawn across the ground, not off the edge.
                let inward = if (middle[0] - x).hypot(middle[1] - y) > 1.0 { (middle[0] - x).atan2(middle[1] - y).to_degrees() } else { APPROACH_DEGREES };
                let approach = if unit.id == followed { inward } else { inward + (noise(seed) - 0.5) * 50.0 };
                let (sin, cos) = approach.to_radians().sin_cos();
                Pod {
                    id: unit.id,
                    unit: **unit,
                    ground: [x, y, heights.height_at(x, y)],
                    width: radius * POD_WIDTH_PER_RADIUS,
                    height: radius * POD_HEIGHT_PER_RADIUS,
                    lands_at,
                    from: [sin, cos],
                    seed,
                    next_puff: 0.0,
                    landed: false,
                    opened: false,
                    cued: false,
                    retro_cued: false,
                }
            })
            .collect();
        Some(Self { pods, effects: Effects::new(), time: 0.0, followed: Some(followed), cues: Vec::new() })
    }

    /// Seconds since it began.
    pub const fn time(&self) -> f64 {
        self.time
    }

    pub fn advance(&mut self, dt: f64) {
        self.time += dt.max(0.0);
    }

    /// Whether the camera has come down and the match is to begin.
    pub fn camera_done(&self) -> bool {
        self.time >= CAMERA_SECONDS
    }

    /// Whether there is nothing left of it to draw.
    pub fn finished(&self) -> bool {
        self.time >= SCAR_SECONDS
    }

    /// Skips to where the camera hands back: every pod down and open, with its crater, but
    /// none of the fire, dust, or sound.
    pub fn skip(&mut self) {
        if self.time >= CAMERA_SECONDS {
            return;
        }
        self.time = CAMERA_SECONDS;
        self.effects = Effects::new();
        for pod in &mut self.pods {
            pod.landed = true;
            pod.opened = true;
            pod.cued = true;
            self.effects.scar(pod.ground, (pod.width * 0.9) as f32, true, pod.lands_at, pod.seed);
        }
        self.cues.clear();
    }

    /// Whether a commander is still up in its pod, and so not to be drawn.
    pub fn hides(&self, id: SimId) -> bool {
        self.pods.iter().any(|pod| pod.id == id && self.time < pod.lands_at)
    }

    /// `snapshot` without the commanders still up in their pods, or `None` if none is.
    pub fn without_hidden(&self, snapshot: &SimSnapshot) -> Option<SimSnapshot> {
        if !snapshot.units.iter().any(|unit| self.hides(unit.id)) {
            return None;
        }
        let mut shown = snapshot.clone();
        shown.units.retain(|unit| !self.hides(unit.id));
        Some(shown)
    }

    /// Lands each pod still in the air where its commander now is: online the match is under
    /// way as they come down, and a commander may already be walking.
    pub fn track(&mut self, snapshot: &SimSnapshot, heights: &HeightField) {
        for pod in self.pods.iter_mut().filter(|pod| !pod.landed) {
            if let Ok(index) = snapshot.units.binary_search_by_key(&pod.id, |unit| unit.id) {
                let unit = snapshot.units[index];
                let (x, y) = (f64::from(unit.x) * RAW_TO_WORLD, f64::from(unit.y) * RAW_TO_WORLD);
                pod.ground = [x, y, heights.height_at(x, y)];
                pod.unit = unit;
            }
        }
    }

    /// The sounds due since the last call.
    pub fn take_cues(&mut self) -> Vec<Cue> {
        std::mem::take(&mut self.cues)
    }

    /// Where the camera is, coming down from high over the map onto the followed commander's
    /// pod as it lands, circling it as it opens, then moving to the match's usual first view,
    /// `end` (focus and altitude), where it hands back. `None` once it has.
    pub fn shot(&self, camera: &Camera, end: [f64; 3]) -> Option<Shot> {
        if self.camera_done() {
            return None;
        }
        let pod = self.pods.iter().find(|pod| Some(pod.id) == self.followed)?;
        let ground = [pod.ground[0], pod.ground[1]];
        let lands = pod.lands_at;
        // Coming down, the camera rides beside the pod, looking across its fall at it, closing
        // in and levelling out as it nears the ground.
        let t = self.time;
        let chase_ends = lands - 0.15;
        // Looking up the fall, from whichever side is nearer looking north.
        let side = pod.side_on();
        if t < chase_ends {
            let share = smooth(t / chase_ends);
            let pitch = CHASE_PITCH[0] + (CHASE_PITCH[1] - CHASE_PITCH[0]) * share;
            let yaw = side * (1.0 + (LANDING_YAW_SHARE - 1.0) * share);
            let distance = (CHASE_DISTANCE[0].ln() + (CHASE_DISTANCE[1].ln() - CHASE_DISTANCE[0].ln()) * share).exp();
            let at = pod.at(t - (lands - FALL_SECONDS));
            let height = at[2] - pod.ground[2];
            let (sin, cos) = yaw.to_radians().sin_cos();
            let reach = height / pitch.to_radians().tan();
            return Some(Shot { focus: [at[0] + sin * reach, at[1] + cos * reach], altitude: height + distance * pitch.to_radians().sin(), yaw, pitch });
        }
        // Then low beside it as it lands, a little round as it opens, and up to the usual view,
        // looking north.
        let low = CHASE_DISTANCE[1] * CHASE_PITCH[1].to_radians().sin();
        let keys = [
            (chase_ends, ground, low, side * LANDING_YAW_SHARE, CHASE_PITCH[1]),
            (lands + OPEN_AFTER + OPEN_SECONDS + 0.2, ground, low * 0.85, side * LANDING_YAW_SHARE * 0.6, CHASE_PITCH[1] - 2.0),
            (CAMERA_SECONDS, [end[0], end[1]], end[2], 0.0, camera.usual_pitch_at(end[2])),
        ];
        let index = keys.iter().rposition(|key| key.0 <= t).unwrap_or(0).min(keys.len() - 2);
        let (from, to) = (keys[index], keys[index + 1]);
        let share = ((t - from.0) / (to.0 - from.0)).clamp(0.0, 1.0);
        let eased = smooth(share);
        let lerp = |a: f64, b: f64| a + (b - a) * eased;
        let mut focus = [lerp(from.1[0], to.1[0]), lerp(from.1[1], to.1[1])];
        let altitude = (from.2.ln() + (to.2.ln() - from.2.ln()) * eased).exp();
        // The ground shakes as the pod lands.
        let since = t - lands;
        if (0.0..SHAKE_SECONDS).contains(&since) {
            let strength = SHAKE * (1.0 - since / SHAKE_SECONDS).powi(2);
            focus[0] += strength * (since * 71.0).sin();
            focus[1] += strength * (since * 53.0 + 1.3).sin();
        }
        Some(Shot { focus, altitude, yaw: lerp(from.3, to.3), pitch: lerp(from.4, to.4) })
    }

    /// Adds the pods, their fire, smoke, and dust to `out`, and notes the cues that fell due.
    pub fn build(&mut self, eye: [f64; 3], palette: &Palette, out: &mut InstanceBatches) {
        let time = self.time;
        for index in 0..self.pods.len() {
            let pod = self.pods[index].clone();
            let followed = Some(pod.id) == self.followed;
            let starts = pod.lands_at - FALL_SECONDS;
            if time < starts {
                continue;
            }
            let trim = palette.unit(pod.unit.team, pod.unit.owner, pod.unit.ally).trim;
            if !self.pods[index].cued {
                self.pods[index].cued = true;
                if followed && time - starts < 0.5 {
                    self.cues.push(Cue::Reentry);
                }
            }
            if time < pod.lands_at {
                self.falling(index, time, eye, trim, out);
                continue;
            }
            if !pod.landed {
                self.pods[index].landed = true;
                // A pod skipped past its landing lands quietly.
                if time - pod.lands_at < 0.5 {
                    self.touch_down(&pod);
                    self.cues.push(Cue::Touchdown { followed });
                } else {
                    self.effects.scar(pod.ground, (pod.width * 0.9) as f32, true, pod.lands_at, pod.seed);
                }
            }
            let opens = pod.lands_at + OPEN_AFTER;
            if time >= opens && !pod.opened {
                self.pods[index].opened = true;
                if time - opens < 0.5 {
                    self.vent(&pod, opens);
                    if followed {
                        self.cues.push(Cue::Open);
                    }
                }
            }
            let open = ((time - opens) / OPEN_SECONDS).clamp(0.0, 1.0);
            let sunk = ((time - CAMERA_SECONDS.max(pod.lands_at + OPEN_AFTER + OPEN_SECONDS) - LINGER_SECONDS) / SINK_SECONDS).clamp(0.0, 1.0);
            if sunk >= 1.0 {
                continue;
            }
            let base = [pod.ground[0], pod.ground[1], pod.ground[2] - pod.height * 0.3 * sunk];
            let degrees = OPEN_DEGREES * bounce(open);
            pod_instances(&pod, base, [0.0, 0.0, 1.0], degrees.to_radians() as f32, trim, eye, out);
            let cap = self.cap(index, time, opens);
            out.push(Shape::PodCap, cap_instance(&pod, cap, trim, eye, sunk));
        }
        self.effects.build(time, eye, out);
    }

    /// A pod on its way down: its fire, its smoke trail, its retro-rockets, and the dust they
    /// raise from the ground under it.
    fn falling(&mut self, index: usize, time: f64, eye: [f64; 3], trim: [f32; 3], out: &mut InstanceBatches) {
        let pod = self.pods[index].clone();
        let followed = Some(pod.id) == self.followed;
        let fall = time - (pod.lands_at - FALL_SECONDS);
        let at = pod.at(fall);
        let ahead = pod.at(fall + 0.02);
        let velocity: [f64; 3] = std::array::from_fn(|axis| (ahead[axis] - at[axis]) / 0.02);
        let speed = length(velocity).max(1e-6);
        let heading: [f64; 3] = velocity.map(|axis| axis / speed);
        let up = heading.map(|axis| -axis);
        pod_instances(&pod, at, up, 0.0, trim, eye, out);
        out.push(Shape::PodCap, cap_instance(&pod, CapPose::Closed { base: at, up }, trim, eye, 0.0));
        let (width, braking) = (pod.width as f32, fall > FALL_SECONDS - RETRO_SECONDS);
        let ahead_of_shield: [f64; 3] = std::array::from_fn(|axis| at[axis] + heading[axis] * pod.width * 0.15);
        let direction = heading.map(|axis| axis as f32);
        if !braking {
            // Re-entry: the air ahead of the heat shield burning white, a sheath of fire about
            // it, and a long glowing streak behind, fading as it slows.
            let heat = (1.0 - fall / (FALL_SECONDS - RETRO_SECONDS)).clamp(0.0, 1.0).sqrt() as f32 * 0.8 + 0.2;
            let mut core = painted(ahead_of_shield, [width * 0.95, width * 0.95, width * 0.6], [1.0, 0.0], PLASMA_CORE, PLASMA_CORE, PLASMA_CORE, 0.0, eye);
            core.hull[3] = (heat * 255.0) as u8;
            out.push(Shape::Fireball, core);
            let mut glow = painted(ahead_of_shield, [width * 3.0, width * 3.0, width * 3.0], [1.0, 0.0], PLASMA, PLASMA, PLASMA, 0.0, eye);
            glow.hull[3] = (heat * 255.0) as u8;
            out.push(Shape::Flare, glow);
            let streak = f64::from(width) * 7.0 * f64::from(heat);
            let middle: [f64; 3] = std::array::from_fn(|axis| at[axis] - heading[axis] * streak * 0.5);
            let mut tail = streak_instance(middle, direction, streak as f32, width * 0.9, PLASMA, eye);
            tail.hull[3] = (heat * 230.0) as u8;
            out.push(Shape::Flare, tail);
        } else {
            // Retro-rockets: four flames out of the heat shield, flickering, lighting the ground.
            let flicker = 0.85 + 0.15 * (time * 63.0 + pod.seed as f64).sin() as f32;
            let flame = width * 1.5 * flicker;
            for corner in 0..4 {
                let angle = (f64::from(corner) + 0.5) * std::f64::consts::FRAC_PI_2;
                let side = cross(up, [angle.cos(), angle.sin(), 0.0]);
                let spot: [f64; 3] = std::array::from_fn(|axis| at[axis] + side[axis] * pod.width * 0.28 + heading[axis] * f64::from(flame) * 0.5);
                out.push(Shape::MuzzleFlash, flash_instance(spot, direction, flame, width * 0.32, RETRO_FLAME, eye));
            }
            let mut glow = painted(ahead_of_shield, [width * 1.8, width * 1.8, width * 1.8], [1.0, 0.0], RETRO_FLAME, RETRO_FLAME, RETRO_FLAME, 0.0, eye);
            glow.hull[3] = (200.0 * flicker) as u8;
            out.push(Shape::Flare, glow);
            if !self.pods[index].retro_cued {
                self.pods[index].retro_cued = true;
                if followed && fall - (FALL_SECONDS - RETRO_SECONDS) < 0.3 {
                    self.cues.push(Cue::Retro);
                }
            }
        }
        // Smoke behind it all the way down, and dust thrown up off the ground once the rockets'
        // blast reaches it.
        while self.pods[index].next_puff <= time {
            let born = self.pods[index].next_puff.max(pod.lands_at - FALL_SECONDS);
            let fall_then = born - (pod.lands_at - FALL_SECONDS);
            let spot = pod.at(fall_then);
            let height = spot[2] - pod.ground[2];
            let (size, life) = if braking { (width * 0.45, 1.6) } else { (width * 1.1, 3.5) };
            self.effects.cloud(Shape::Smoke, spot, 4.0, born, life + noise(pod.seed ^ born.to_bits()) * 1.5, size, 1.6, 1.0, TRAIL, TRAIL_OLD);
            if braking && height < 200.0 {
                let around = noise(pod.seed ^ born.to_bits().rotate_left(7)) * std::f64::consts::TAU;
                let reach = pod.width * (0.6 + 0.8 * noise(pod.seed ^ born.to_bits().rotate_left(13)));
                let dust = [pod.ground[0] + around.cos() * reach, pod.ground[1] + around.sin() * reach, pod.ground[2] + 2.0];
                let strength = (1.0 - height / 200.0) as f32;
                self.effects.cloud(Shape::Smoke, dust, 6.0, born, 2.4, width * (0.6 + 0.6 * strength), 2.0, 0.55, DUST, DUST_OLD);
            }
            self.pods[index].next_puff = born + TRAIL_EVERY;
        }
    }

    /// The touchdown: a flash and a burst of fire under the pod, earth thrown up, a ring of dust
    /// running out over the ground, more rolling out low, and a crater.
    fn touch_down(&mut self, pod: &Pod) {
        let (at, time, seed, width) = (pod.ground, pod.lands_at, pod.seed, pod.width as f32);
        let effects = &mut self.effects;
        effects.ground_flash(at, width * 0.9, time);
        effects.fireball([at[0], at[1], at[2] + 3.0], width * 0.6, time, seed);
        effects.fountain(at, width * 0.9, 6, false, time, seed);
        effects.ring(at, width * 3.4, 1.8, false, time);
        effects.ring(at, width * 1.7, 1.1, false, time + 0.05);
        effects.smoke(at, width * 0.7, 0.5, 2, time, seed);
        for index in 0..12_u32 {
            let angle = (f64::from(index) + noise(seed ^ u64::from(index))) / 12.0 * std::f64::consts::TAU;
            let reach = pod.width * (0.7 + 0.5 * noise(seed ^ u64::from(index + 40)));
            let spot = [at[0] + angle.cos() * reach, at[1] + angle.sin() * reach, at[2] + 2.0];
            effects.cloud(Shape::Smoke, spot, 3.0, time + 0.04, 3.8, width * 0.8, 2.2, 0.5, DUST, DUST_OLD);
        }
        effects.scar(at, width * 0.9, true, time, seed);
    }

    /// The sides blowing open: puffs of steam out of every seam.
    fn vent(&mut self, pod: &Pod, time: f64) {
        let (width, height) = (pod.width, pod.height);
        for index in 0..8_u32 {
            let angle = (f64::from(index) + 0.5) / 8.0 * std::f64::consts::TAU;
            let reach = width * 0.35;
            let spot = [pod.ground[0] + angle.cos() * reach, pod.ground[1] + angle.sin() * reach, pod.ground[2] + height * (0.3 + 0.5 * noise(pod.seed ^ u64::from(index)))];
            self.effects.cloud(Shape::Smoke, spot, 22.0, time + 0.02 * f64::from(index), 1.8, (width * 0.45) as f32, 1.6, 1.0, STEAM, STEAM_OLD);
        }
        self.effects.sparks([pod.ground[0], pod.ground[1], pod.ground[2] + height * 0.9], glam::Vec3::NEG_Z, 2.0, false, time, pod.seed);
    }

    /// Where the nose cap is: on top of the closed pod, flying off as it opens, or where it
    /// came to rest.
    fn cap(&self, index: usize, time: f64, opens: f64) -> CapPose {
        let pod = &self.pods[index];
        if time < opens {
            return CapPose::Closed { base: pod.ground, up: [0.0, 0.0, 1.0] };
        }
        let out = {
            let angle = noise(pod.seed ^ 0xca9) * std::f64::consts::TAU;
            [angle.cos(), angle.sin()]
        };
        let top = pod.ground[2] + pod.height * 0.92;
        let rest_height = pod.ground[2] + pod.height * 0.08;
        // Up, out, and down: when it comes back to the ground, solved from its rise and fall.
        let lands_after = (CAP_UP + (CAP_UP * CAP_UP + 2.0 * CAP_FALL * (top - rest_height)).sqrt()) / CAP_FALL;
        let flight = (time - opens).min(lands_after);
        let at = [
            pod.ground[0] + out[0] * CAP_OUT * flight,
            pod.ground[1] + out[1] * CAP_OUT * flight,
            top + CAP_UP * flight - 0.5 * CAP_FALL * flight * flight,
        ];
        // It tumbles a whole number of half turns, to land flat, one way up or the other.
        let half_turns = (lands_after * CAP_TUMBLE / std::f64::consts::PI).round().max(1.0);
        CapPose::Flying { at, axis: [-out[1], out[0]], turned: half_turns * std::f64::consts::PI * flight / lands_after }
    }
}

impl Pod {
    /// Which way to look up its fall, in degrees clockwise from north: from whichever side is
    /// nearer looking north, the way the camera ends.
    fn side_on(&self) -> f64 {
        let from = self.from[0].atan2(self.from[1]).to_degrees();
        let wrap = |degrees: f64| (degrees + 180.0).rem_euclid(360.0) - 180.0;
        let (left, right) = (wrap(from + SIDE_ON_DEGREES), wrap(from - SIDE_ON_DEGREES));
        if left.abs() < right.abs() { left } else { right }
    }

    /// Where the middle of its heat shield is, `fall` seconds into its fall.
    fn at(&self, fall: f64) -> [f64; 3] {
        let fall = fall.clamp(0.0, FALL_SECONDS);
        let steady = FALL_SECONDS - RETRO_SECONDS;
        let height = if fall < steady {
            START_HEIGHT - (START_HEIGHT - RETRO_HEIGHT) * (fall / steady).powf(FALL_POWER)
        } else {
            // Braking hard from the speed it came in at to a stop on the ground.
            let speed = (START_HEIGHT - RETRO_HEIGHT) * FALL_POWER / steady;
            let power = speed * RETRO_SECONDS / RETRO_HEIGHT;
            RETRO_HEIGHT * (1.0 - (fall - steady) / RETRO_SECONDS).max(0.0).powf(power)
        };
        let reach = START_REACH * (height / START_HEIGHT).powf(REACH_POWER);
        [self.ground[0] + self.from[0] * reach, self.ground[1] + self.from[1] * reach, self.ground[2] + height]
    }
}

/// Where a pod's nose cap is drawn.
#[derive(Copy, Clone, Debug)]
enum CapPose {
    /// On top of the pod, whose heat shield is at `base`, pointing `up`.
    Closed { base: [f64; 3], up: [f64; 3] },
    /// Thrown clear: its middle, the level axis it tumbles about, and how far it has turned.
    Flying { at: [f64; 3], axis: [f64; 2], turned: f64 },
}

/// The pod's four sides, its heat shield at `base` and pointing `up`, each fallen open `open`
/// radians about its foot.
fn pod_instances(pod: &Pod, base: [f64; 3], up: [f64; 3], open: f32, trim: [f32; 3], eye: [f64; 3], out: &mut InstanceBatches) {
    let size = [pod.width as f32, pod.width as f32, pod.height as f32];
    let center = [base[0], base[1], base[2] + pod.height * 0.5];
    let lean = lean_to(base, up);
    let turn = pod.from[1].atan2(pod.from[0]);
    for side in 0..4 {
        let angle = turn + f64::from(side) * std::f64::consts::FRAC_PI_2;
        let heading = [angle.cos() as f32, angle.sin() as f32];
        let mut part = painted(center, size, heading, trim, POD_HULL, BEACON, 0.0, eye);
        if open > 0.0 {
            // Its foot is on the outside, away from the way its shape faces.
            let foot = [base[0] - f64::from(heading[0]) * pod.width * 0.5, base[1] - f64::from(heading[1]) * pod.width * 0.5, base[2]];
            Tilt::about(foot, [heading[1], -heading[0], 0.0], open).apply(&mut part, eye);
        }
        if let Some(lean) = &lean {
            lean.apply(&mut part, eye);
        }
        out.push(Shape::PodPetal, part);
    }
}

fn cap_instance(pod: &Pod, pose: CapPose, trim: [f32; 3], eye: [f64; 3], sunk: f64) -> super::instances::UnitInstanceRaw {
    let size = [(pod.width * 0.36) as f32, (pod.width * 0.36) as f32, (pod.height * 0.16) as f32];
    let turn = pod.from[1].atan2(pod.from[0]);
    let heading = [turn.cos() as f32, turn.sin() as f32];
    match pose {
        CapPose::Closed { base, up } => {
            let center = [base[0], base[1], base[2] + pod.height * 0.92 - pod.height * 0.3 * sunk];
            let mut cap = painted(center, size, heading, trim, POD_HULL, BEACON, 0.0, eye);
            if let Some(lean) = lean_to(base, up) {
                lean.apply(&mut cap, eye);
            }
            cap
        }
        CapPose::Flying { at, axis, turned } => {
            let center = [at[0], at[1], at[2] - pod.height * 0.3 * sunk];
            let mut cap = painted(center, size, heading, trim, POD_HULL, [0.2, 0.08, 0.04], 0.0, eye);
            Tilt::about(center, [axis[0] as f32, axis[1] as f32, 0.0], turned as f32).apply(&mut cap, eye);
            cap
        }
    }
}

/// The turn that stands something upright at `base` along `up` instead, if it is not already.
fn lean_to(base: [f64; 3], up: [f64; 3]) -> Option<Tilt> {
    let axis = cross([0.0, 0.0, 1.0], up);
    let sine = length(axis);
    if sine < 1e-4 {
        return None;
    }
    let angle = sine.atan2(up[2]);
    Some(Tilt::about(base, axis.map(|part| (part / sine) as f32), angle as f32))
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn length(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn smooth(share: f64) -> f64 {
    share * share * (3.0 - 2.0 * share)
}

/// Falls to 1 and bounces twice on it, smaller each time, as a heavy plate falling flat.
fn bounce(share: f64) -> f64 {
    let share = share.clamp(0.0, 1.0);
    if share < 0.6 {
        let fall = share / 0.6;
        return fall * fall;
    }
    let after = (share - 0.6) / 0.4;
    1.0 - 0.06 * (after * std::f64::consts::PI * 2.0).sin().abs() * (1.0 - after)
}

fn noise(seed: u64) -> f64 {
    let mut value = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    (value >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::components::Team;

    fn commander(id: u32, team: Team, x: i32) -> UnitView {
        UnitView {
            id: SimId(id),
            team,
            x: x << 12,
            y: 1_000 << 12,
            z: 16 << 12,
            radius: 16 << 12,
            blueprint: 0,
            faction: Default::default(),
            health_permille: 1000,
            built_permille: 1000,
            is_structure: false,
            facing: [0, 4096],
            aim: [0, 0],
            extra_aims: [[0; 2]; 3],
            pitches: [0; 4],
            working: false,
            assembling: None,
            upgrade: None,
            remembered: false,
            ally: false,
            owner: None,
        }
    }

    fn ground() -> HeightField {
        HeightField::new(2, vec![0; 4], 4_000.0, 1.0)
    }

    fn entrance() -> (Planetfall, SimSnapshot) {
        let snapshot = SimSnapshot { units: vec![commander(1, Team::Blue, 1_000), commander(2, Team::Red, 3_000)], ..SimSnapshot::default() };
        let planetfall = Planetfall::new(&snapshot, |_| true, &ground(), Some(SimId(2)), [2_000.0, 2_000.0]).expect("there are commanders");
        (planetfall, snapshot)
    }

    #[test]
    fn a_pod_falls_from_high_brakes_and_lands_on_its_commander() {
        let (planetfall, _) = entrance();
        let pod = &planetfall.pods[1];
        let start = pod.at(0.0);
        assert!(start[2] > 2_000.0 && (start[0] - pod.ground[0]).hypot(start[1] - pod.ground[1]) > 1_000.0, "high and off to the side: {start:?}");
        let landed = pod.at(FALL_SECONDS);
        assert!((landed[0] - 3_000.0).abs() < 1e-6 && landed[2].abs() < 1e-6, "on the spot: {landed:?}");
        // It comes in fast and brakes on its rockets: the last tenth of a second is slow.
        let speed = |at: f64| (pod.at(at + 0.05)[2] - pod.at(at)[2]).abs() / 0.05;
        assert!(speed(1.0) > 500.0, "falling fast: {}", speed(1.0));
        assert!(speed(FALL_SECONDS - 0.1) < 60.0, "landing slowly: {}", speed(FALL_SECONDS - 0.1));
        // And always comes down.
        let mut last = f64::INFINITY;
        for step in 0..=72 {
            let height = pod.at(f64::from(step) * 0.05)[2];
            assert!(height <= last + 1e-9);
            last = height;
        }
    }

    #[test]
    fn the_commander_is_hidden_until_its_pod_lands_and_every_pod_is_down_before_play() {
        let (mut planetfall, snapshot) = entrance();
        assert!(planetfall.hides(SimId(2)) && planetfall.hides(SimId(1)));
        assert_eq!(planetfall.without_hidden(&snapshot).expect("both hidden").units.len(), 0);
        planetfall.advance(FIRST_LANDING + 0.01);
        assert!(!planetfall.hides(SimId(2)), "the followed one lands first");
        assert!(planetfall.hides(SimId(1)), "the other a moment after");
        planetfall.advance(CAMERA_SECONDS - planetfall.time());
        assert!(planetfall.without_hidden(&snapshot).is_none(), "all down when the match begins");
        assert!(planetfall.pods.iter().all(|pod| pod.lands_at < CAMERA_SECONDS - OPEN_AFTER));
    }

    #[test]
    fn the_camera_comes_down_onto_the_pod_and_hands_back_at_the_usual_view() {
        let (mut planetfall, _) = entrance();
        let camera = Camera::new(10_000.0, [1440.0, 900.0]);
        let end = [3_000.0, 1_000.0, 900.0];
        let first = planetfall.shot(&camera, end).expect("under way");
        assert!(first.altitude > 3_000.0, "it starts high: {first:?}");
        planetfall.advance(FIRST_LANDING);
        let landing = planetfall.shot(&camera, end).expect("under way");
        assert!(landing.altitude < 400.0 && (landing.focus[0] - 3_000.0).abs() < 20.0, "low over the pod: {landing:?}");
        planetfall.advance(CAMERA_SECONDS - planetfall.time() - 1e-6);
        let last = planetfall.shot(&camera, end).expect("just under way");
        assert!((last.altitude - 900.0).abs() < 1.0 && last.yaw.abs() < 0.01, "{last:?}");
        assert!((last.pitch - camera.usual_pitch_at(900.0)).abs() < 0.01, "and tilted as usual: {last:?}");
        planetfall.advance(1e-3);
        assert!(planetfall.shot(&camera, end).is_none() && planetfall.camera_done());
    }

    #[test]
    fn it_cues_each_sound_once_and_a_skip_is_silent() {
        let (mut planetfall, _) = entrance();
        let palette = Palette::default();
        let mut out = InstanceBatches::default();
        let mut heard = Vec::new();
        while planetfall.time() < CAMERA_SECONDS {
            planetfall.advance(1.0 / 60.0);
            out.clear();
            planetfall.build([0.0, 0.0, 1_000.0], &palette, &mut out);
            heard.extend(planetfall.take_cues());
        }
        let count = |cue: Cue| heard.iter().filter(|heard| **heard == cue).count();
        assert_eq!(count(Cue::Reentry), 1, "{heard:?}");
        assert_eq!(count(Cue::Retro), 1, "{heard:?}");
        assert_eq!(count(Cue::Touchdown { followed: true }), 1, "{heard:?}");
        assert_eq!(count(Cue::Touchdown { followed: false }), 1, "{heard:?}");
        assert_eq!(count(Cue::Open), 1, "{heard:?}");
        assert_eq!(out.shape(Shape::PodPetal).len(), 8, "both pods, open");

        let (mut skipped, _) = entrance();
        skipped.advance(1.0);
        skipped.skip();
        out.clear();
        skipped.build([0.0, 0.0, 1_000.0], &palette, &mut out);
        assert!(skipped.camera_done() && skipped.take_cues().is_empty());
        assert_eq!(out.shape(Shape::PodPetal).len(), 8, "the pods are down");
        assert_eq!(out.shape(Shape::Scar).len(), 2, "with their craters");
        assert!(out.shape(Shape::Fireball).is_empty());
    }

    #[test]
    fn open_pods_lie_flat_then_sink_away() {
        let (mut planetfall, _) = entrance();
        planetfall.skip();
        planetfall.advance(LINGER_SECONDS + SINK_SECONDS + 1.0);
        let mut out = InstanceBatches::default();
        planetfall.build([0.0, 0.0, 1_000.0], &Palette::default(), &mut out);
        assert!(out.shape(Shape::PodPetal).is_empty());
        assert!(!planetfall.finished(), "the craters stay a while");
    }
}

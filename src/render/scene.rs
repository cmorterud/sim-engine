//! Everything drawn in the world for one frame, made from the last two snapshots: units,
//! shells, explosions and smoke, builders' beams, walls, deposits, wrecks and scenery, and
//! shield domes. The game and the polish views (`--polish`) both draw through here, so that a
//! picture taken for review shows exactly what a player sees. The interface, placement ghosts,
//! and order trails are the game's own and are drawn on top by it.

use super::camera::HeightField;
use super::effects::Effects;
use super::flora::Flora;
use super::grading::{grade, Pad};
use super::instances::{self, InstanceBatches, Motion, UnitLook};
use super::links::{self, WorkBeam};
use super::meshes::Shape;
use super::wrecks;
use crate::driver::TICK_DURATION;
use crate::player_colors::Palette;
use crate::sim::components::SimId;
use crate::sim::world::SimSnapshot;

/// Height of each wall segment. Deep enough to reach below the terrain's raised samples.
pub const OBSTACLE_DRAW_HEIGHT: f64 = 18.0;

/// What on the map is drawn every frame and never changes: walls, deposits and vents, and
/// where the water is.
pub struct MapFeatures {
    /// Each wall cell's corner nearest the origin, and the height of its top.
    pub wall_cells: Vec<([f64; 2], f64)>,
    /// Deposits and vents, as terrain cells.
    pub deposits: Vec<(u32, u32)>,
    pub vents: Vec<(u32, u32)>,
    /// The water's height, if the map has any.
    pub water: Option<f64>,
    /// The water's height as the map gives it, even on a dry map, where it lies far below.
    pub water_level: f64,
    pub cell: f64,
    /// What grows on the map, and what its rocks are like.
    pub flora: Flora,
}

/// One frame's own inputs.
pub struct FrameInputs<'a> {
    pub previous: &'a SimSnapshot,
    pub current: &'a SimSnapshot,
    /// How far from `previous` to `current` the frame is drawn, from 0 to 1.
    pub alpha: f64,
    pub eye: [f64; 3],
    pub selected: &'a [SimId],
    pub palette: &'a Palette,
    /// The snapshot whose adjacency wiring and shield domes are drawn: `current`, unless the
    /// game shows a made-up one for its demonstration screenshots.
    pub shown: &'a SimSnapshot,
    /// Builders' beams and wiring, drawn only up close, where they are not clutter.
    pub beams: Option<Vec<WorkBeam>>,
    /// The clock the beams' pulses move on, in seconds.
    pub beam_time: f64,
    /// The clock the waves move on, in seconds, as the water is drawn with it, so that ships
    /// ride the swell the water shows.
    pub wave_time: f64,
    /// Whether grass, flowers, pebbles and reeds are scattered near the camera: on high quality.
    pub ground_cover: bool,
}

/// What a frame drew, for the autotest's report.
pub struct FrameCounts {
    /// Unit parts and shells in flight.
    pub units_and_shells: usize,
}

/// The parts of the world's drawing that carry over from frame to frame: how units are
/// moving (strides, recoil, doors, arms) and the effects still playing out.
pub struct WorldScene {
    pub motion: Motion,
    pub effects: Effects,
    pub looks: Vec<UnitLook>,
    /// The map's ground, and the same graded round finished structures' slabs as the terrain
    /// draws it (grading.rs), for what stands on it: cover, gulls, explosions' scorch.
    base: HeightField,
    ground: HeightField,
    pads: Vec<Pad>,
}

impl WorldScene {
    pub fn new(looks: Vec<UnitLook>, ground: &HeightField) -> Self {
        let mut motion = Motion::new();
        // Structures stand level on slopes, on a slab down to the ground.
        motion.set_ground(copy_of(ground));
        Self { motion, effects: Effects::new(), looks, base: copy_of(ground), ground: copy_of(ground), pads: Vec::new() }
    }

    /// Adds the world's instances for one frame to `out`, and notes what changed between the
    /// two snapshots, so call it every frame, in order.
    pub fn build(&mut self, frame: &FrameInputs<'_>, map: &MapFeatures, out: &mut InstanceBatches) -> FrameCounts {
        let FrameInputs { previous, current, alpha, eye, .. } = *frame;
        let (motion, effects, looks) = (&mut self.motion, &mut self.effects, &self.looks);
        motion.time = (f64::from(previous.tick) + alpha) * TICK_DURATION.as_secs_f64();
        motion.wave_time = frame.wave_time;
        motion.water = map.water;
        motion.note_shots(&previous.projectiles, &current.projectiles, &current.units, looks);
        motion.note_doors(&previous.silo_doors, &current.silo_doors);
        motion.note_arms(&previous.arms, &current.arms);
        motion.note_beams(&current.landed, &current.units, looks);
        instances::build_unit_instances(&previous.units, &current.units, alpha, eye, frame.selected, looks, &current.work_links, frame.palette, motion, out);
        if out.pads != self.pads {
            self.pads.clone_from(&out.pads);
            self.ground = grade(&self.base, &self.pads);
            motion.set_graded(self.pads.iter().any(|pad| pad.built).then(|| copy_of(&self.ground)));
        }
        // Explosions, missile trails, and wakes, made from the snapshots alone. The snapshot's
        // events come first, so that a new shell's look, from the weapon that fired it, is
        // known before it is drawn.
        let ground = &self.ground;
        effects.note_events(previous, current, motion.time, &|x, y| ground.height_at(x, y), map.water, looks);
        let units = out.total();
        instances::build_projectile_instances(
            &previous.projectiles,
            &current.projectiles,
            &current.landed,
            alpha,
            eye,
            &|projectile| effects.shot(projectile),
            &|projectile| motion.launch_offset(projectile),
            map.water,
            out,
        );
        let counts = FrameCounts { units_and_shells: units + current.projectiles.len() };
        effects.trail(previous, current, alpha, looks, Some(map.water_level), motion.time);
        // Each shot leaving its gun flashes at the muzzle and puffs smoke.
        effects.muzzle(&motion.take_launches(), motion.time, map.water);
        effects.build(motion.time, eye, out);
        if let Some(beams) = &frame.beams {
            links::build_work_beam_instances(&links::from_tools(beams.clone(), motion), frame.beam_time, eye, out);
            links::build_wiring_instances(&frame.shown.adjacency, &frame.shown.units, frame.beam_time, eye, out);
        }
        let cell = map.cell;
        for &(min, top) in &map.wall_cells {
            let max = [min[0] + cell, min[1] + cell];
            out.push(Shape::Cube, instances::obstacle_instance(min, max, top - OBSTACLE_DRAW_HEIGHT, OBSTACLE_DRAW_HEIGHT, eye));
        }
        for &(x, y) in &map.deposits {
            let (center_x, center_y) = ((f64::from(x) + 0.5) * cell, (f64::from(y) + 0.5) * cell);
            let center = [center_x, center_y, self.base.height_at(center_x, center_y) + 0.5];
            out.push(Shape::Cube, instances::deposit_instance(center, cell * 0.8, eye));
        }
        // A vent is wider, as wide as the plant that goes on it.
        for &(x, y) in &map.vents {
            let (center_x, center_y) = ((f64::from(x) + 0.5) * cell, (f64::from(y) + 0.5) * cell);
            let center = [center_x, center_y, self.base.height_at(center_x, center_y) + 0.5];
            out.push(Shape::Cube, instances::vent_instance(center, cell * 2.6, eye));
        }
        wrecks::build_wreck_instances(&previous.wrecks, &current.wrecks, alpha, eye, effects, looks, map.water, map.flora, motion.time, out);
        if frame.ground_cover {
            super::cover::build_cover(eye, &self.ground, map.water, map.flora, &current.units, out);
            super::life::build_gulls(eye, &self.ground, map.water, motion.time, out);
        }
        for shield in frame.shown.shields.iter().filter(|shield| shield.up) {
            out.push(Shape::Dome, instances::dome_instance(shield, eye));
        }
        counts
    }
}

fn copy_of(heights: &HeightField) -> HeightField {
    HeightField::new(heights.samples(), heights.heights().to_vec(), heights.cell_units(), heights.units_per_step())
}

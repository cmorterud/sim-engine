//! Ground cover: grass tufts, flowers, pebbles and reeds scattered over the land near the
//! camera, of the kinds that suit the map's climate, so that the ground up close is not bare.
//! Drawn only when zoomed in, and only on high quality, and shrinking away with distance and
//! height so that nothing pops. Each cell of a fixed grid over the map holds at most one,
//! chosen from a hash of the cell, so the same ground always has the same cover. Nothing of it
//! is in the simulation, and units drive through it.

use super::camera::HeightField;
use super::climate::{to_screen, Climate};
use super::flora::{noise, Flora};
use super::instances::{painted, InstanceBatches, RAW_TO_WORLD};
use super::meshes::Shape;
use crate::sim::world::UnitView;

/// How far apart, in world units, the cells that each hold at most one piece of cover are.
const CELL: f64 = 5.0;
/// Cover shows fully below this camera height over the ground, and is gone above the next.
const SHOWN_BELOW: f64 = 90.0;
const GONE_ABOVE: f64 = 150.0;
/// How far out from the point under the camera cover reaches, as a share of the camera's
/// height, and where it starts to shrink away, as a share of that reach.
const REACH: f64 = 1.2;
const FADE_FROM: f64 = 0.6;
/// No cover this close to a structure, as a share of its radius: its foundation is there.
const CLEAR_OF_STRUCTURES: f64 = 1.7;
/// No cover on ground steeper than this rise over run: it is rock there.
const STEEPEST: f64 = 0.45;
/// Cover is this much thinner in its thinnest patches than its thickest, which are this
/// many world units across.
const THINNEST: f32 = 0.3;
const PATCH: f64 = 45.0;
/// Reeds grow in water this deep, in world units.
const REED_DEPTH: [f64; 2] = [0.2, 2.5];

/// What a climate's cover is like: the shares of cells with a tuft, a flower and a pebble, in
/// that order, the rest bare; whether reeds grow in its shallows; and its flowers' colors.
struct Mix {
    tuft: f32,
    flower: f32,
    pebble: f32,
    reeds: bool,
    blossoms: [[f32; 3]; 3],
}

fn mix_for(flora: Flora) -> Mix {
    match flora {
        Flora::Temperate => Mix { tuft: 0.85, flower: 0.06, pebble: 0.07, reeds: true, blossoms: [[0.95, 0.92, 0.85], [0.95, 0.82, 0.25], [0.65, 0.55, 0.9]] },
        Flora::Arid => Mix { tuft: 0.45, flower: 0.02, pebble: 0.18, reeds: false, blossoms: [[0.95, 0.75, 0.3], [0.9, 0.5, 0.35], [0.95, 0.9, 0.7]] },
        Flora::Volcanic => Mix { tuft: 0.35, flower: 0.0, pebble: 0.25, reeds: false, blossoms: [[0.9, 0.9, 0.9]; 3] },
        Flora::Tropical => Mix { tuft: 0.9, flower: 0.1, pebble: 0.05, reeds: true, blossoms: [[0.95, 0.35, 0.45], [0.98, 0.8, 0.3], [0.95, 0.95, 0.9]] },
    }
}

/// A linear climate color as the instance colors take it, as it shows on screen, from 0 to 1.
fn shown(color: [f32; 4]) -> [f32; 3] {
    to_screen(color).map(|channel| f32::from(channel) / 255.0)
}

fn lerp(from: [f32; 4], to: [f32; 4], share: f32) -> [f32; 4] {
    std::array::from_fn(|channel| from[channel] + (to[channel] - from[channel]) * share)
}

/// Adds the cover around the camera at `eye` to `out`, over `ground`, with the water at
/// `water`, clear of the structures in `units`.
pub fn build_cover(eye: [f64; 3], ground: &HeightField, water: Option<f64>, flora: Flora, units: &[UnitView], out: &mut InstanceBatches) {
    let below = ground.height_at(eye[0], eye[1]);
    let height = eye[2] - below;
    if height >= GONE_ABOVE {
        return;
    }
    let by_height = 1.0 - smoothstep(SHOWN_BELOW, GONE_ABOVE, height);
    let reach = height.max(20.0) * REACH;
    let mix = mix_for(flora);
    let climate = flora.climate();
    let structures: Vec<([f64; 2], f64)> = units
        .iter()
        .filter(|unit| unit.is_structure)
        .map(|unit| ([f64::from(unit.x) * RAW_TO_WORLD, f64::from(unit.y) * RAW_TO_WORLD], f64::from(unit.radius) * RAW_TO_WORLD * CLEAR_OF_STRUCTURES))
        .filter(|(at, clear)| (at[0] - eye[0]).hypot(at[1] - eye[1]) < reach + clear)
        .collect();
    let map = ground.cell_units() * (ground.samples() - 1) as f64;
    let [first_x, first_y] = [((eye[0] - reach) / CELL).floor().max(0.0) as i64, ((eye[1] - reach) / CELL).floor().max(0.0) as i64];
    let [last_x, last_y] = [((eye[0] + reach) / CELL).ceil().min(map / CELL - 1.0) as i64, ((eye[1] + reach) / CELL).ceil().min(map / CELL - 1.0) as i64];
    for cell_y in first_y..=last_y {
        for cell_x in first_x..=last_x {
            let seed = (cell_x as u64).wrapping_mul(0x9e37_79b9) ^ (cell_y as u64).wrapping_mul(0x85eb_ca6b) << 1;
            let at = [(cell_x as f64 + 0.15 + 0.7 * f64::from(noise(seed ^ 0x1))) * CELL, (cell_y as f64 + 0.15 + 0.7 * f64::from(noise(seed ^ 0x2))) * CELL];
            let distance = (at[0] - eye[0]).hypot(at[1] - eye[1]);
            if distance > reach {
                continue;
            }
            let scale = by_height * (1.0 - smoothstep(reach * FADE_FROM, reach, distance));
            if scale < 0.05 {
                continue;
            }
            if structures.iter().any(|(center, clear)| (center[0] - at[0]).hypot(center[1] - at[1]) < *clear) {
                continue;
            }
            let floor = ground.height_at(at[0], at[1]);
            let rise = (ground.height_at(at[0] + 1.0, at[1]) - ground.height_at(at[0] - 1.0, at[1])).hypot(ground.height_at(at[0], at[1] + 1.0) - ground.height_at(at[0], at[1] - 1.0)) / 2.0;
            if rise > STEEPEST {
                continue;
            }
            let depth = water.map_or(f64::NEG_INFINITY, |level| level - floor);
            // Thicker in some patches than others, so that it reads as grown, not planted.
            let pick = noise(seed ^ 0x3) / patchiness(at);
            let shade = 0.85 + 0.3 * noise(seed ^ 0x4);
            let angle = noise(seed ^ 0x5) * std::f32::consts::TAU;
            let heading = [angle.cos(), angle.sin()];
            let size = (0.8 + 0.4 * f64::from(noise(seed ^ 0x6))) * scale;
            let (shape, width, tall, trim, hull) = if depth > 0.0 {
                // Reeds in the shallows, and nothing further out.
                if !mix.reeds || depth < REED_DEPTH[0] || depth > REED_DEPTH[1] || pick > 0.5 {
                    continue;
                }
                let stems = scaled(shown(lerp(climate.grass_lush, climate.grass_dry, 0.4)), shade);
                (Shape::Reed, 2.2, 4.0 + depth, stems, [0.30, 0.20, 0.12])
            } else if pick < mix.tuft {
                // Lighter than the ground's own color: blades standing up catch less light.
                let blades = scaled(shown(lerp(lerp(climate.grass_low, climate.grass_high, 0.5 + 0.4 * noise(seed ^ 0x7)), climate.grass_dry, 0.2)), shade * 1.25);
                (Shape::GrassTuft, 2.8, 2.0, blades, blades)
            } else if pick < mix.tuft + mix.flower {
                let blades = scaled(shown(lerp(climate.grass_low, climate.grass_high, 0.6)), shade * 1.1);
                let blossom = mix.blossoms[(noise(seed ^ 0x8) * 2.99) as usize];
                (Shape::Flower, 1.8, 1.6, blades, blossom)
            } else if pick < mix.tuft + mix.flower + mix.pebble {
                let stone = scaled(shown(lerp(climate.pebble, climate.rock, 0.4)), shade * 1.2);
                (Shape::Pebble, 1.1, 0.5, stone, stone)
            } else {
                continue;
            };
            let [width, tall] = [width * size, tall * size];
            // Standing on the drawn reeds' water floor, or the ground, sunk a little into it.
            let center = [at[0], at[1], floor + tall * 0.45];
            let instance = painted(center, [width as f32, width as f32, tall as f32], heading, trim, hull, trim, super::instances::NO_ICON, eye);
            out.push(shape, instance);
        }
    }
}

/// How thickly cover grows around a point, from `THINNEST` to 1, in soft patches about
/// `PATCH` units across.
fn patchiness(at: [f64; 2]) -> f32 {
    let [x, y] = [at[0] / PATCH, at[1] / PATCH];
    let (cell_x, cell_y) = (x.floor(), y.floor());
    let corner = |dx: f64, dy: f64| noise(((cell_x + dx) as i64 as u64).wrapping_mul(0x2545_f491) ^ ((cell_y + dy) as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a) ^ 0x77);
    let smooth = |t: f64| (t * t * (3.0 - 2.0 * t)) as f32;
    let (tx, ty) = (smooth(x - cell_x), smooth(y - cell_y));
    let near = corner(0.0, 0.0) + (corner(1.0, 0.0) - corner(0.0, 0.0)) * tx;
    let far = corner(0.0, 1.0) + (corner(1.0, 1.0) - corner(0.0, 1.0)) * tx;
    THINNEST + (1.0 - THINNEST) * (near + (far - near) * ty)
}

fn scaled(color: [f32; 3], by: f32) -> [f32; 3] {
    color.map(|channel| (channel * by).min(1.0))
}

fn smoothstep(from: f64, to: f64, value: f64) -> f64 {
    let share = ((value - from) / (to - from)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// The climate a flora goes with, for its colors.
impl Flora {
    pub fn climate(self) -> Climate {
        match self {
            Self::Temperate => super::climate::TEMPERATE,
            Self::Arid => super::climate::ARID,
            Self::Volcanic => super::climate::VOLCANIC,
            Self::Tropical => super::climate::TROPICAL,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(height: i16) -> HeightField {
        HeightField::new(65, vec![height; 65 * 65], 20.0, 1.0)
    }

    fn count(out: &InstanceBatches) -> usize {
        [Shape::GrassTuft, Shape::Flower, Shape::Pebble, Shape::Reed].iter().map(|shape| out.shape(*shape).len()).sum()
    }

    #[test]
    fn cover_shows_up_close_and_not_from_high_up() {
        let ground = flat(10);
        let mut near = InstanceBatches::default();
        build_cover([640.0, 640.0, 110.0], &ground, None, Flora::Temperate, &[], &mut near);
        let mut far = InstanceBatches::default();
        build_cover([640.0, 640.0, 10.0 + GONE_ABOVE + 1.0], &ground, None, Flora::Temperate, &[], &mut far);
        assert!(count(&near) > 500, "only {} pieces up close", count(&near));
        assert_eq!(count(&far), 0);
    }

    #[test]
    fn the_same_ground_always_has_the_same_cover() {
        let ground = flat(10);
        let mut first = InstanceBatches::default();
        build_cover([640.0, 640.0, 110.0], &ground, None, Flora::Temperate, &[], &mut first);
        let mut moved = InstanceBatches::default();
        build_cover([643.0, 640.0, 110.0], &ground, None, Flora::Temperate, &[], &mut moved);
        // Each piece is where it was, as the camera moves: positions differ only by the eye.
        let a = first.shape(Shape::GrassTuft)[0].model_matrix[3];
        let b = moved.shape(Shape::GrassTuft).iter().map(|instance| instance.model_matrix[3]).find(|m| (m[0] + 3.0 - a[0]).abs() < 1e-3 && (m[1] - a[1]).abs() < 1e-3);
        assert!(b.is_some(), "a tuft moved when the camera did");
    }

    #[test]
    fn no_cover_on_dry_seabed_or_under_structures_and_reeds_only_in_shallows() {
        let ground = flat(0);
        let mut deep = InstanceBatches::default();
        build_cover([640.0, 640.0, 110.0], &ground, Some(10.0), Flora::Temperate, &[], &mut deep);
        assert_eq!(count(&deep), 0, "nothing ten units under water");
        let mut shallow = InstanceBatches::default();
        build_cover([640.0, 640.0, 110.0], &ground, Some(1.0), Flora::Temperate, &[], &mut shallow);
        assert!(count(&shallow) > 0 && count(&shallow) == shallow.shape(Shape::Reed).len(), "only reeds in the shallows");
    }
}

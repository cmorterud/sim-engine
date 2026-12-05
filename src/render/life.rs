//! Life about the map, drawn only: gulls wheeling over the coasts in small flocks, each on its
//! own slow circle. Like ground cover (cover.rs), it is laid out afresh each frame near the
//! camera from where it is and the time, so it needs no memory and is the same on every
//! machine, and the simulation never knows of it.

use super::camera::HeightField;
use super::flora::noise;
use super::instances::{painted, InstanceBatches, Tilt, NO_ICON};
use super::meshes::Shape;

/// Gulls are drawn only with the camera this low over the ground, and fade out over the last
/// part of it, as ground cover does, since higher up they would be specks.
const SHOWN_BELOW: f64 = 500.0;
const GONE_ABOVE: f64 = 900.0;
/// How far from the point under the camera gulls are laid out, as a multiple of its height.
const REACH: f64 = 1.8;
/// The squares of the map, in world units, each of which may hold one flock, if its middle is
/// on the coast, and how many of those that could do.
const FLOCK_CELL: f64 = 260.0;
const FLOCK_SHARE: f32 = 0.6;
/// How far from a flock's middle, over the water, there must be land for it to count as coast.
const COAST_REACH: f64 = 70.0;
/// How wide a gull is from wing tip to wing tip, in world units, and how fast it glides.
const WINGSPAN: f32 = 4.0;
const GLIDE_SPEED: f64 = 9.0;
/// How high gulls wheel over the water, in world units: the least, and how much higher some go.
const FLIGHT_HEIGHT: [f64; 2] = [16.0, 18.0];
/// How far a gull leans into its circle, in radians.
const BANK: f32 = 0.4;
/// White with grey-black wing tips, as the instance colors take them.
const GULL_WHITE: [f32; 3] = [0.93, 0.94, 0.94];
const GULL_TIPS: [f32; 3] = [0.22, 0.23, 0.25];

/// Adds the gulls near the camera at `eye` to `out`, over `ground` with the water at `water`,
/// at `time` in seconds.
pub fn build_gulls(eye: [f64; 3], ground: &HeightField, water: Option<f64>, time: f64, out: &mut InstanceBatches) {
    let Some(water) = water else { return };
    let height = eye[2] - ground.height_at(eye[0], eye[1]).max(water);
    if height >= GONE_ABOVE {
        return;
    }
    let fade = 1.0 - smoothstep(SHOWN_BELOW, GONE_ABOVE, height);
    let reach = height.max(40.0) * REACH;
    let map = ground.cell_units() * (ground.samples() - 1) as f64;
    let first = [((eye[0] - reach) / FLOCK_CELL).floor().max(0.0) as i64, ((eye[1] - reach) / FLOCK_CELL).floor().max(0.0) as i64];
    let last = [((eye[0] + reach) / FLOCK_CELL).ceil().min(map / FLOCK_CELL - 1.0) as i64, ((eye[1] + reach) / FLOCK_CELL).ceil().min(map / FLOCK_CELL - 1.0) as i64];
    for cell_y in first[1]..=last[1] {
        for cell_x in first[0]..=last[0] {
            let seed = (cell_x as u64).wrapping_mul(0x2545_f491) ^ (cell_y as u64).wrapping_mul(0x9e37_79b9) << 2;
            if noise(seed ^ 0x41) > FLOCK_SHARE {
                continue;
            }
            // Over the water with land close by: the first of a few spots across the square that
            // is, so that most squares a shore crosses have somewhere for their flock.
            let dry = |at: [f64; 2]| ground.height_at(at[0], at[1]) >= water;
            let coast = |at: [f64; 2]| !dry(at) && [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]].into_iter().any(|[x, y]| dry([at[0] + x * COAST_REACH, at[1] + y * COAST_REACH]));
            let start = (noise(seed ^ 0x42) * 9.0) as usize;
            let Some(middle) = (0..9)
                .map(|index| {
                    let spot = (start + index) % 9;
                    [(cell_x as f64 + (0.5 + (spot % 3) as f64) / 3.0) * FLOCK_CELL, (cell_y as f64 + (0.5 + (spot / 3) as f64) / 3.0) * FLOCK_CELL]
                })
                .find(|at| coast(*at))
            else {
                continue;
            };
            let birds = 3 + (noise(seed ^ 0x44) * 4.0) as u64;
            for bird in 0..birds {
                let seed = seed ^ (bird + 1).wrapping_mul(0x632b_e5ab);
                let radius = 14.0 + 26.0 * f64::from(noise(seed ^ 0x51));
                // Some circle one way and some the other, each at its own place round its circle.
                let turn = if noise(seed ^ 0x52) < 0.5 { 1.0 } else { -1.0 };
                let angle = f64::from(noise(seed ^ 0x53)) * std::f64::consts::TAU + turn * time * GLIDE_SPEED / radius;
                let offset = [f64::from(noise(seed ^ 0x54)) * 30.0 - 15.0, f64::from(noise(seed ^ 0x55)) * 30.0 - 15.0];
                let rise = FLIGHT_HEIGHT[0] + FLIGHT_HEIGHT[1] * f64::from(noise(seed ^ 0x56)) + 2.0 * (time * 0.4 + angle).sin();
                let at = [middle[0] + offset[0] + radius * angle.cos(), middle[1] + offset[1] + radius * angle.sin(), water + rise];
                if (at[0] - eye[0]).hypot(at[1] - eye[1]) > reach {
                    continue;
                }
                let heading = [(-angle.sin() * turn) as f32, (angle.cos() * turn) as f32];
                let span = WINGSPAN * fade as f32;
                let mut gull = painted(at, [span, span, span], heading, GULL_TIPS, GULL_WHITE, GULL_WHITE, NO_ICON, eye);
                Tilt::about(at, [heading[0], heading[1], 0.0], BANK * turn as f32).apply(&mut gull, eye);
                out.push(Shape::Gull, gull);
            }
        }
    }
}

fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ground rising gently from the west to the east, so that with the water at 10 a shore runs
    /// from south to north down the middle.
    fn shore() -> HeightField {
        let heights = (0..257 * 257).map(|index| (index % 257) as i16 - 54).collect();
        HeightField::new(257, heights, 10.0, 1.0)
    }

    fn gulls(eye: [f64; 3], water: Option<f64>, time: f64) -> Vec<[f32; 4]> {
        let mut out = InstanceBatches::default();
        build_gulls(eye, &shore(), water, time, &mut out);
        out.shape(Shape::Gull).iter().map(|gull| gull.model_matrix[3]).collect()
    }

    #[test]
    fn gulls_wheel_over_the_coast_and_only_near_the_camera() {
        // Flocks are scattered, so try the shore at a few places along the slope.
        let (eye, water) = (0..12)
            .map(|step| {
                let water = 10.0 + 10.0 * f64::from(step);
                ([640.0 + water * 10.0, 1280.0, water + 400.0], water)
            })
            .find(|(eye, water)| !gulls(*eye, Some(*water), 0.0).is_empty())
            .expect("gulls over a coast");
        let now = gulls(eye, Some(water), 0.0);
        assert!(gulls(eye, None, 0.0).is_empty(), "none on a map with no water");
        assert!(gulls([eye[0], eye[1], water + GONE_ABOVE + 30.0], Some(water), 0.0).is_empty(), "none seen from high up");
        assert!(gulls([eye[0] + 1000.0, eye[1], water + 400.0], Some(water), 0.0).is_empty(), "none inland");
        let later = gulls(eye, Some(water), 2.0);
        assert_eq!(now.len(), later.len(), "the same flocks a moment later");
        assert_ne!(now, later, "but they have flown on");
    }
}

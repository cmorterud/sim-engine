//! Ground graded flat round finished structures (Cody, 2026-12-12): a structure on a slope
//! stands level on its concrete slab, and once it is built the ground under the slab is made
//! level with it and eased back into the hill round it, so that the slab never sinks into the
//! curve of the ground. Drawing only: the simulation keeps the map's heights, so nothing it
//! decides (paths, reach, sight, shells) changes, and matches stay the same on every machine.
//!
//! While a structure is going up, the ground under it keeps the map's shape, and its slab
//! reaches down to it (instances.rs): no other structure's grading reaches over it either, so
//! that the slab, worked out from the map's heights, stays clear of the ground.

use super::camera::HeightField;

/// One structure's slab, as a square seen from above, and the level it is laid at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pad {
    pub center: [f64; 2],
    /// Half its side, in world units.
    pub half: f64,
    /// The height of the ground it is laid on, the highest under it: its concrete stands a
    /// little above this.
    pub level: f64,
    /// Whether the structure is finished: only then is the ground graded round it.
    pub built: bool,
}

/// How far round a slab the ground is eased back into the hill, as a share of the slab's half
/// side, and at least this many height samples.
const EASE_SHARE: f64 = 1.0;
const EASE_SAMPLES: f64 = 3.0;

impl Pad {
    /// How far out from its middle the ground is fully level: one height sample beyond the
    /// slab's edge, so that no triangle of the terrain that the slab's edge crosses tilts up
    /// through it.
    fn flat(&self, cell: f64) -> f64 {
        self.half + cell
    }

    /// How far beyond the level ground the ground is eased back into the hill.
    fn ease(&self, cell: f64) -> f64 {
        (self.half * EASE_SHARE).max(cell * EASE_SAMPLES)
    }

    /// How far out from its middle its grading reaches.
    pub fn reach(&self, cell: f64) -> f64 {
        self.flat(cell) + if self.built { self.ease(cell) } else { 0.0 }
    }
}

/// `base` with the ground round every finished pad graded to it. Under a slab and just round it
/// the ground is at that slab's level, or where two such stretches meet, at the level of the slab
/// it is most within. Where the easing round two slabs meets, it eases towards both, as much as
/// the two together hold it, so that no trench of the hill's own ground is left between
/// neighbors. Ground round a structure still going up keeps the map's shape.
#[must_use]
pub fn grade(base: &HeightField, pads: &[Pad]) -> HeightField {
    let samples = base.samples();
    let cell = base.cell_units();
    let step = base.units_per_step();
    let mut heights = base.heights().to_vec();
    let last = samples as i64 - 1;
    // The samples each pad reaches, as inclusive ranges of columns and rows.
    let span = |pad: &Pad| {
        let reach = pad.reach(cell);
        let along = |at: f64| (((at - reach) / cell).floor().max(0.0) as i64, (((at + reach) / cell).ceil() as i64).min(last));
        (along(pad.center[0]), along(pad.center[1]))
    };
    let Some((min, max)) = pads.iter().filter(|pad| pad.built).map(span).fold(None, |all: Option<([i64; 2], [i64; 2])>, ((x0, x1), (y0, y1))| {
        Some(all.map_or(([x0, y0], [x1, y1]), |(min, max)| ([min[0].min(x0), min[1].min(y0)], [max[0].max(x1), max[1].max(y1)])))
    }) else {
        return HeightField::new(samples, heights, cell, step);
    };
    // Over the stretch the finished pads reach: for each sample, the level stretch it is most
    // within, if any, as how far within the slab it is and the slab's level; how much the
    // easing round slabs holds it, as the share it is left free; the easing's levels, weighed
    // by how strongly each holds it; and whether a structure going up keeps it as it is.
    let width = (max[0] - min[0] + 1) as usize;
    let count = width * (max[1] - min[1] + 1) as usize;
    let mut level_of: Vec<Option<(f64, f64)>> = vec![None; count];
    let mut free = vec![1.0_f64; count];
    let mut weighed = vec![(0.0_f64, 0.0_f64); count];
    let mut kept = vec![false; count];
    for pad in pads {
        let ((x0, x1), (y0, y1)) = span(pad);
        let reach = pad.reach(cell);
        for y in y0.max(min[1])..=y1.min(max[1]) {
            for x in x0.max(min[0])..=x1.min(max[0]) {
                let along = (x as f64 * cell - pad.center[0]).abs().max((y as f64 * cell - pad.center[1]).abs());
                if along > reach {
                    continue;
                }
                let index = (y - min[1]) as usize * width + (x - min[0]) as usize;
                if !pad.built {
                    kept[index] = true;
                    continue;
                }
                let beyond = along - pad.flat(cell);
                if beyond <= 0.0 {
                    // How far within the slab, from its edge: under it, below 0.
                    let within = along - pad.half;
                    if level_of[index].is_none_or(|(nearest, _)| within < nearest) {
                        level_of[index] = Some((within, pad.level));
                    }
                } else {
                    let weight = smooth(1.0 - beyond / pad.ease(cell));
                    free[index] *= 1.0 - weight;
                    weighed[index].0 += weight;
                    weighed[index].1 += weight * pad.level;
                }
            }
        }
    }
    for y in min[1]..=max[1] {
        for x in min[0]..=max[0] {
            let index = (y - min[1]) as usize * width + (x - min[0]) as usize;
            let at = y as usize * samples + x as usize;
            let own = f64::from(heights[at]) * step;
            let graded = match (kept[index], level_of[index], weighed[index]) {
                (true, _, _) => continue,
                (false, Some((_, level)), _) => level,
                (false, None, (weights, levels)) if weights > 0.0 => own + (levels / weights - own) * (1.0 - free[index]),
                _ => continue,
            };
            heights[at] = (graded / step).round().clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
        }
    }
    HeightField::new(samples, heights, cell, step)
}

/// Eased from 0 to 1, flat at both ends.
fn smooth(share: f64) -> f64 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slope rising one unit a unit to the east, 21 samples a side, 10 units apart.
    fn slope() -> HeightField {
        let samples = 21;
        let heights = (0..samples * samples).map(|index| ((index % samples) as f64 * 10.0 * 16.0) as i16).collect();
        HeightField::new(samples, heights, 10.0, 1.0 / 16.0)
    }

    #[test]
    fn a_finished_pad_levels_the_ground_under_it_and_eases_back_into_the_hill() {
        let ground = slope();
        let pad = Pad { center: [100.0, 100.0], half: 20.0, level: 120.0, built: true };
        let graded = grade(&ground, &[pad]);
        for x in [80.0, 90.0, 100.0, 110.0, 120.0, 130.0] {
            assert!((graded.height_at(x, 100.0) - 120.0).abs() < 0.07, "level under the slab and a sample beyond: {x}");
        }
        // Back to the hill beyond the easing, and between the two on the way.
        assert!((graded.height_at(170.0, 100.0) - 170.0).abs() < 0.07);
        assert!((graded.height_at(30.0, 100.0) - 30.0).abs() < 0.07);
        let easing = graded.height_at(140.0, 100.0);
        assert!(easing > 120.0 && easing < 140.0, "eased between the level and the hill: {easing}");
        let below = graded.height_at(60.0, 100.0);
        assert!(below > 60.0 && below < 120.0, "and filled on the downhill side: {below}");
    }

    #[test]
    fn a_structure_going_up_keeps_the_ground_and_holds_off_its_neighbors_grading() {
        let ground = slope();
        let going_up = Pad { center: [100.0, 100.0], half: 20.0, level: 120.0, built: false };
        assert_eq!(grade(&ground, &[going_up]).heights(), ground.heights());
        let finished = Pad { center: [100.0, 160.0], half: 20.0, level: 120.0, built: true };
        let graded = grade(&ground, &[going_up, finished]);
        for x in [80.0, 100.0, 120.0] {
            assert!((graded.height_at(x, 110.0) - x).abs() < 0.07, "the map's ground under the one going up: {x}");
        }
        assert!((graded.height_at(80.0, 160.0) - 120.0).abs() < 0.07, "and the finished one's level under it");
    }

    #[test]
    fn under_two_slabs_side_by_side_each_keeps_its_own_level() {
        let ground = slope();
        let west = Pad { center: [70.0, 100.0], half: 20.0, level: 90.0, built: true };
        let east = Pad { center: [120.0, 100.0], half: 20.0, level: 140.0, built: true };
        let graded = grade(&ground, &[west, east]);
        assert!((graded.height_at(60.0, 100.0) - 90.0).abs() < 0.07);
        assert!((graded.height_at(130.0, 100.0) - 140.0).abs() < 0.07);
    }

    #[test]
    fn between_two_slabs_a_little_apart_no_trench_is_left() {
        // Flat ground at 0, two slabs at 30 with a gap between their easings' level stretches.
        let samples = 41;
        let ground = HeightField::new(samples, vec![0; samples * samples], 10.0, 1.0 / 16.0);
        let west = Pad { center: [120.0, 200.0], half: 20.0, level: 30.0, built: true };
        let east = Pad { center: [200.0, 200.0], half: 20.0, level: 30.0, built: true };
        let graded = grade(&ground, &[west, east]);
        let alone = grade(&ground, &[west]);
        let middle = graded.height_at(160.0, 200.0);
        assert!(middle > alone.height_at(160.0, 200.0) + 1.0, "both slabs hold the ground between them up: {middle}");
        assert!(middle <= 30.0 + 0.07);
    }
}

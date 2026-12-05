//! Trees and rocks as they are drawn: of species that suit the map's climate, in groves of one
//! kind with a few others among them, and each one sized, turned and tinted a little apart, so
//! that a wood or a rock field does not read as one model stamped out. All of it is chosen from
//! the scenery's id and where it stands, so it is the same every frame and on every machine, and
//! the simulation, which knows only trees and rocks, is untouched.

use super::instances::{painted, Tilt, UnitInstanceRaw};
use super::meshes::Shape;
use crate::sim::components::WreckKind;

/// What grows on a map, and what its rocks are like: by its climate (climate.rs), keyed the
/// same way by the map's name.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Flora {
    /// Conifers and broadleaf trees among grey rocks capped with moss.
    #[default]
    Temperate,
    /// Low bushes, a few olive-like trees and dead ones, among ochre rocks with pale tops.
    Arid,
    /// Dark conifers and charred dead trees among black rock.
    Volcanic,
    /// Palms and lush broadleaf trees among pale rocks.
    Tropical,
}

impl Flora {
    /// The flora of the map by this name. Maps not in the table are temperate.
    pub fn for_map(name: &str) -> Self {
        match name {
            "saddleback" => Self::Arid,
            "twin_passes" => Self::Volcanic,
            "scattered_isles" => Self::Tropical,
            _ => Self::Temperate,
        }
    }

    /// The species of a tree, from `pick`, a number from 0 to 1, as shares of each climate's
    /// woods.
    fn tree(self, pick: f32) -> Shape {
        let shares: &[(Shape, f32)] = match self {
            Self::Temperate => &[(Shape::Tree, 0.55), (Shape::Broadleaf, 1.0)],
            Self::Arid => &[(Shape::Shrub, 0.5), (Shape::Broadleaf, 0.78), (Shape::Snag, 1.0)],
            Self::Volcanic => &[(Shape::Tree, 0.6), (Shape::Snag, 1.0)],
            Self::Tropical => &[(Shape::Palm, 0.6), (Shape::Broadleaf, 1.0)],
        };
        shares.iter().find(|(_, upto)| pick < *upto).map_or(shares[shares.len() - 1].0, |(shape, _)| *shape)
    }

    /// The color of this climate's stone, before each rock's own tint.
    fn stone(self) -> [f32; 3] {
        match self {
            Self::Temperate => [0.47, 0.44, 0.40],
            Self::Arid => [0.58, 0.44, 0.32],
            Self::Volcanic => [0.29, 0.27, 0.27],
            Self::Tropical => [0.52, 0.48, 0.42],
        }
    }

    /// The color of rock tops here, as a mix toward it from the stone: moss where it is damp
    /// enough, sun-bleached where it is dry, soot where it is volcanic.
    fn cap(self) -> ([f32; 3], f32) {
        match self {
            Self::Temperate => ([0.26, 0.36, 0.17], 0.45),
            Self::Arid => ([0.72, 0.62, 0.50], 0.4),
            Self::Volcanic => ([0.16, 0.15, 0.15], 0.4),
            Self::Tropical => ([0.22, 0.40, 0.16], 0.5),
        }
    }

    /// The color of a species' leaves here, before each tree's own tint.
    fn leaves(self, shape: Shape) -> [f32; 3] {
        match (shape, self) {
            (Shape::Tree, Self::Volcanic) => [0.10, 0.24, 0.15],
            (Shape::Tree, _) => [0.12, 0.33, 0.16],
            (Shape::Broadleaf, Self::Arid) => [0.36, 0.40, 0.22],
            (Shape::Broadleaf, Self::Tropical) => [0.15, 0.42, 0.14],
            (Shape::Broadleaf, _) => [0.22, 0.40, 0.15],
            (Shape::Palm, _) => [0.26, 0.47, 0.18],
            (Shape::Shrub, _) => [0.37, 0.38, 0.20],
            _ => [0.30, 0.36, 0.20],
        }
    }
}

/// Bark, the bleached wood of dead trees, and a palm's ringed trunk.
const BARK: [f32; 3] = [0.30, 0.22, 0.15];
const DEAD_WOOD: [f32; 3] = [0.44, 0.40, 0.35];
const PALM_TRUNK: [f32; 3] = [0.46, 0.38, 0.27];
const CHARRED: [f32; 3] = [0.17, 0.15, 0.14];
/// Leaves are tinted toward this, a dry yellow-green, by up to `LEAF_TURN` each.
const AUTUMN: [f32; 3] = [0.46, 0.42, 0.18];
const LEAF_TURN: f32 = 0.2;
/// How wide groves are: trees in one cell this wide are mostly of one species.
const GROVE: f64 = 160.0;
/// The share of trees in a grove that are of its own species.
const GROVE_SHARE: f32 = 0.7;
/// How far a rock is tipped at most, in radians, and sunk into the ground, as a share of its
/// height, so that it sits in the ground rather than on it.
const ROCK_TIP: f32 = 0.2;
const ROCK_SINK: f64 = 0.14;
/// How far a dead tree leans at most, in radians, and any other tree.
const SNAG_LEAN: f32 = 0.1;
const TREE_LEAN: f32 = 0.05;

/// A number from 0 to 1 that depends only on `seed`.
pub(super) fn noise(seed: u64) -> f32 {
    let mut value = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    ((value >> 40) as f32) / (1u64 << 24) as f32
}

/// The shape a tree or rock is drawn as.
pub fn species(kind: WreckKind, flora: Flora, id: u32, at: [f64; 2]) -> Shape {
    let seed = u64::from(id);
    match kind {
        WreckKind::Tree => {
            let cell = ((at[0] / GROVE).floor() as i64 as u64).wrapping_mul(0x1_0000_0001) ^ (at[1] / GROVE).floor() as i64 as u64;
            let pick = if noise(seed ^ 0x61) < GROVE_SHARE { noise(cell ^ 0x67) } else { noise(seed ^ 0x6b) };
            flora.tree(pick)
        }
        _ => match noise(seed ^ 0x71) {
            pick if pick < 0.4 => Shape::Rock,
            pick if pick < 0.75 => Shape::Boulder,
            _ => Shape::Slab,
        },
    }
}

/// How wide and how tall a species is drawn, as shares of the scenery's radius.
fn proportions(shape: Shape) -> [f64; 2] {
    match shape {
        Shape::Tree => [2.4, 4.5],
        Shape::Broadleaf => [2.9, 3.9],
        Shape::Palm => [3.0, 5.0],
        Shape::Shrub => [2.5, 1.5],
        Shape::Snag => [2.2, 4.2],
        Shape::Boulder => [2.0, 1.4],
        Shape::Slab => [2.4, 0.9],
        _ => [2.0, 1.1],
    }
}

fn scaled(color: [f32; 3], by: f32) -> [f32; 3] {
    color.map(|channel| (channel * by).min(1.0))
}

fn mixed(from: [f32; 3], to: [f32; 3], share: f32) -> [f32; 3] {
    std::array::from_fn(|channel| from[channel] + (to[channel] - from[channel]) * share)
}

/// A tree or rock, standing on the ground under `center`, which is where wrecks are reported:
/// half their radius up. They keep their true size at every zoom, like the terrain.
pub fn scenery_instance(kind: WreckKind, flora: Flora, id: u32, center: [f64; 3], radius: f64, eye: [f64; 3]) -> (Shape, UnitInstanceRaw) {
    let shape = species(kind, flora, id, [center[0], center[1]]);
    let seed = u64::from(id);
    let ground = center[2] - radius * 0.5;
    let [width_share, height_share] = proportions(shape);
    let is_rock = kind != WreckKind::Tree;
    // Each a little bigger or smaller, and rocks longer one way than the other.
    let size = 0.85 + 0.3 * f64::from(noise(seed ^ 0x3));
    let stretch = if is_rock { 0.8 + 0.4 * f64::from(noise(seed ^ 0x5)) } else { 1.0 };
    let width = radius * width_share * size;
    let height = radius * height_share * size * (0.85 + 0.35 * f64::from(noise(seed ^ 0x7)));
    let sink = if is_rock { height * ROCK_SINK } else { 0.0 };
    let at = [center[0], center[1], ground + height * 0.5 - sink];
    let angle = noise(seed ^ 0x9) * std::f32::consts::TAU;
    let heading = [angle.cos(), angle.sin()];
    let shade = 0.86 + 0.26 * noise(seed ^ 0xb);
    let (trim, hull) = if is_rock {
        let stone = scaled(flora.stone(), shade);
        let (cap, share) = flora.cap();
        (mixed(stone, cap, share * (0.5 + 0.5 * noise(seed ^ 0x19))), stone)
    } else {
        let leaves = scaled(mixed(flora.leaves(shape), AUTUMN, LEAF_TURN * noise(seed ^ 0xd)), shade);
        let wood = match shape {
            Shape::Snag if flora == Flora::Volcanic => CHARRED,
            Shape::Snag => DEAD_WOOD,
            Shape::Palm => PALM_TRUNK,
            _ => BARK,
        };
        (leaves, scaled(wood, 0.9 + 0.2 * noise(seed ^ 0xf)))
    };
    let size = [(width * stretch) as f32, width as f32, height as f32];
    let mut instance = painted(at, size, heading, trim, hull, trim, super::instances::NO_ICON, eye);
    // Rocks lie tipped every which way, dead trees lean, and other trees a little.
    let tip = match shape {
        _ if is_rock => ROCK_TIP,
        Shape::Snag => SNAG_LEAN,
        _ => TREE_LEAN,
    };
    if tip > 0.0 {
        let axis_angle = noise(seed ^ 0x13) * std::f32::consts::TAU;
        let foot = [at[0], at[1], ground];
        Tilt::about(foot, [axis_angle.cos(), axis_angle.sin(), 0.0], tip * noise(seed ^ 0x17)).apply(&mut instance, eye);
    }
    (shape, instance)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every climate's woods hold more than one species, and only trees; rocks are only rocks.
    #[test]
    fn each_climate_grows_its_own_mix() {
        for flora in [Flora::Temperate, Flora::Arid, Flora::Volcanic, Flora::Tropical] {
            let mut trees: Vec<Shape> = (0..400).map(|id| species(WreckKind::Tree, flora, id, [f64::from(id) * 97.0, f64::from(id % 13) * 211.0])).collect();
            trees.sort_by_key(|shape| *shape as usize);
            trees.dedup();
            assert!(trees.len() >= 2, "{flora:?} grows only {trees:?}");
            assert!(trees.iter().all(|shape| matches!(shape, Shape::Tree | Shape::Broadleaf | Shape::Palm | Shape::Shrub | Shape::Snag)), "{flora:?}: {trees:?}");
            let rocks = (0..100).map(|id| species(WreckKind::Rock, flora, id, [0.0, 0.0]));
            assert!(rocks.into_iter().all(|shape| matches!(shape, Shape::Rock | Shape::Boulder | Shape::Slab)));
        }
        assert!(!(0..400).any(|id| species(WreckKind::Tree, Flora::Temperate, id, [f64::from(id) * 37.0, 0.0]) == Shape::Palm), "no palms in temperate woods");
    }

    /// Trees close together are mostly of one kind: groves, not a random mix.
    #[test]
    fn trees_grow_in_groves() {
        let mut same = 0;
        let mut groves = 0;
        for grove in 0..40 {
            let corner = [f64::from(grove) * GROVE * 3.0 + 10.0, 10.0];
            let shapes: Vec<Shape> = (0..20).map(|tree| species(WreckKind::Tree, Flora::Temperate, grove * 100 + tree, [corner[0] + f64::from(tree) * 6.0, corner[1]])).collect();
            let conifers = shapes.iter().filter(|shape| **shape == Shape::Tree).count();
            same += conifers.max(shapes.len() - conifers);
            groves += shapes.len();
        }
        let share = same as f64 / groves as f64;
        assert!(share > 0.75, "only {share:.2} of trees match their grove");
    }

    /// The same tree is drawn the same way every time, and two trees differ.
    #[test]
    fn each_tree_is_its_own_and_always_the_same() {
        let draw = |id| scenery_instance(WreckKind::Tree, Flora::Temperate, id, [100.0, 200.0, 5.0], 4.0, [0.0, 0.0, 300.0]);
        assert_eq!(draw(3).1, draw(3).1);
        assert_ne!(draw(3).1, draw(4).1);
    }

    /// A rock sits a little into the ground; a tree stands on it.
    #[test]
    fn rocks_sit_in_the_ground() {
        let eye = [0.0, 0.0, 0.0];
        for id in 0..20 {
            let (_, tree) = scenery_instance(WreckKind::Tree, Flora::Temperate, id, [0.0, 0.0, 10.0], 4.0, eye);
            let bottom = tree.model_matrix[3][2] - tree.model_matrix[2][2] * 0.5;
            assert!((bottom - 8.0).abs() < 1e-3, "tree {id} stands at {bottom}");
            let (_, rock) = scenery_instance(WreckKind::Rock, Flora::Temperate, id, [0.0, 0.0, 10.0], 4.0, eye);
            assert!(rock.model_matrix[3][2] < 8.0 + rock.model_matrix[2][2].abs() * 0.5, "rock {id} floats");
        }
    }
}

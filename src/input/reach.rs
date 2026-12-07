//! Where each kind of mover can go, for telling at the click whether a unit could ever fire at a
//! target: a destroyer cannot hit what stands deep inland from anywhere on the sea, nor a tank
//! what stands on an island. Worked out once per map from its terrain, in the input layer only,
//! so the simulation, the AI and balance are untouched.
//!
//! Each movement grid (land, deep water, land-or-water) is split into connected regions. A unit
//! can reach a target if some cell of its own region lies within its weapon's reach of it. The
//! check scans the cells around the target nearest first and stops at the first one in the
//! unit's region, so a reachable target costs little and only a refusal scans the whole circle.

use crate::sim::components::MoveClass;
use crate::sim::config::TERRAIN_CELL_UNITS;
use crate::sim::terrain::{Terrain, COST_IMPASSABLE};

/// No region: a cell the mover cannot be in.
const NONE: u32 = 0;

/// How far from where it stands a unit's own region is looked for, in cells, when its cell is
/// closed on the map as it began: one standing on a structure's footprint, or at a wall's edge.
const FIND_OWN_REGION_CELLS: i32 = 4;

/// The connected regions of each movement grid.
pub struct ReachMap {
    cells: usize,
    cell_units: f64,
    land: Vec<u32>,
    naval: Vec<u32>,
    amphibious: Vec<u32>,
}

impl ReachMap {
    pub fn new(terrain: &Terrain) -> Self {
        let cells = terrain.cells_per_side();
        let regions = |class: MoveClass| terrain.cost_grid(class).map_or_else(|| vec![1; cells * cells], |grid| label_regions(grid, cells));
        Self {
            cells,
            cell_units: f64::from(TERRAIN_CELL_UNITS),
            land: regions(MoveClass::Land),
            naval: regions(MoveClass::Naval),
            amphibious: regions(MoveClass::Hover),
        }
    }

    fn grid(&self, class: MoveClass) -> Option<&[u32]> {
        match class {
            MoveClass::Land => Some(&self.land),
            MoveClass::Naval | MoveClass::Submarine => Some(&self.naval),
            MoveClass::Hover | MoveClass::Seabed => Some(&self.amphibious),
            MoveClass::Air => None,
        }
    }

    fn cell(&self, point: [f64; 2]) -> (i32, i32) {
        let max = self.cells as i32 - 1;
        let axis = |value: f64| ((value / self.cell_units).floor() as i32).clamp(0, max);
        (axis(point[0]), axis(point[1]))
    }

    fn region_at(grid: &[u32], cells: usize, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x as usize >= cells || y as usize >= cells {
            return NONE;
        }
        grid[y as usize * cells + x as usize]
    }

    /// Whether a unit that moves as `class`, standing at `from`, could get within `reach` of
    /// `target`. Aircraft go anywhere. When the unit's own region cannot be told, it is given
    /// the benefit of the doubt: a refused order that could have been carried out is worse
    /// than an order carried out as far as it can be.
    pub fn can_reach(&self, class: MoveClass, from: [f64; 2], target: [f64; 2], reach: f64) -> bool {
        self.region_of(class, from).is_none_or(|region| self.region_reaches(class, region, target, reach))
    }

    /// The region a unit that moves as `class` stands in, or the nearest one around it; `None`
    /// for aircraft, which go anywhere, and where none can be told.
    pub fn region_of(&self, class: MoveClass, from: [f64; 2]) -> Option<u32> {
        let grid = self.grid(class)?;
        let (cx, cy) = self.cell(from);
        (0..=FIND_OWN_REGION_CELLS).find_map(|ring| ring_cells(cx, cy, ring).map(|(x, y)| Self::region_at(grid, self.cells, x, y)).find(|&region| region != NONE))
    }

    /// Whether some cell of a region of the `class` grid lies within `reach` of `target`.
    pub fn region_reaches(&self, class: MoveClass, region: u32, target: [f64; 2], reach: f64) -> bool {
        let Some(grid) = self.grid(class) else {
            return true;
        };
        // A unit's centre goes no further than the edge of an open cell, so the cell's far
        // corner counts: half a diagonal of slack.
        let limit = reach + self.cell_units * std::f64::consts::FRAC_1_SQRT_2;
        let (cx, cy) = self.cell(target);
        let radius = (limit / self.cell_units).ceil() as i32 + 1;
        let in_reach = |x: i32, y: i32| {
            let centre = [(f64::from(x) + 0.5) * self.cell_units, (f64::from(y) + 0.5) * self.cell_units];
            (centre[0] - target[0]).hypot(centre[1] - target[1]) <= limit
        };
        // Ring by ring outwards from the target, so a reachable target is found early.
        (0..=radius).any(|ring| ring_cells(cx, cy, ring).any(|(x, y)| Self::region_at(grid, self.cells, x, y) == region && in_reach(x, y)))
    }
}

/// The cells on the square ring `ring` cells out from a centre cell.
fn ring_cells(cx: i32, cy: i32, ring: i32) -> impl Iterator<Item = (i32, i32)> {
    let side = (-ring..=ring).flat_map(move |offset| [(cx + offset, cy - ring), (cx + offset, cy + ring)]);
    let ends = (-ring + 1..ring).flat_map(move |offset| [(cx - ring, cy + offset), (cx + ring, cy + offset)]);
    let centre = (ring == 0).then_some((cx, cy));
    centre.into_iter().chain(side.filter(move |_| ring > 0)).chain(ends)
}

/// Numbers the connected open regions of a cost grid, from 1; closed cells get `NONE`. Cells
/// touching at a corner count as joined, which errs towards letting an order through.
fn label_regions(grid: &[u8], cells: usize) -> Vec<u32> {
    let mut labels = vec![NONE; cells * cells];
    let mut next = 0;
    let mut stack = Vec::new();
    for start in 0..cells * cells {
        if grid[start] == COST_IMPASSABLE || labels[start] != NONE {
            continue;
        }
        next += 1;
        labels[start] = next;
        stack.push(start);
        while let Some(index) = stack.pop() {
            let (x, y) = ((index % cells) as i64, (index / cells) as i64);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= cells as i64 || ny >= cells as i64 {
                        continue;
                    }
                    let neighbour = ny as usize * cells + nx as usize;
                    if grid[neighbour] != COST_IMPASSABLE && labels[neighbour] == NONE {
                        labels[neighbour] = next;
                        stack.push(neighbour);
                    }
                }
            }
        }
    }
    labels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings_cover_each_cell_once() {
        let mut seen: Vec<(i32, i32)> = (0..=3).flat_map(|ring| ring_cells(0, 0, ring)).collect();
        let count = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), count, "no cell twice");
        assert_eq!(count, 49, "a 7 by 7 square");
    }

    #[test]
    fn regions_split_where_the_grid_is_closed() {
        let o = 1;
        let c = COST_IMPASSABLE;
        #[rustfmt::skip]
        let grid = [
            o, o, c, o,
            o, o, c, o,
            c, c, c, o,
            o, c, c, c,
        ];
        let labels = label_regions(&grid, 4);
        assert_eq!(labels[0], labels[5]);
        assert_ne!(labels[0], labels[3]);
        assert_eq!(labels[3], labels[11]);
        assert_ne!(labels[12], labels[0]);
        assert_eq!(labels[2], NONE);
    }
}

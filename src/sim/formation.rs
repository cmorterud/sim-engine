//! Formations: where each unit in a group order ends up, and for a formation move, the
//! moving grid the group keeps on the way there. Integer math only.

use std::hash::Hasher;

use super::components::{MoveClass, SimId};
use crate::math::fp::{mul_toward_zero, wide_mul, Fp, Vec2Fp, FP_FRAC_BITS};

/// The grid for a group order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Formation {
    /// Each unit's spot, in the order the units were given.
    pub slots: Vec<Vec2Fp>,
    /// Distance from the goal at which units leave the shared route for their spot.
    pub approach_radius: Fp,
    /// Where the group starts from, and the way it faces: from there towards the goal.
    pub center: Vec2Fp,
    pub forward: Vec2Fp,
}

/// The number of columns for a grid about twice as wide as it is deep.
fn column_count(units: usize) -> usize {
    let doubled = units as u64 * 2;
    let root = doubled.isqrt();
    (root + u64::from(root * root < doubled)).max(1) as usize
}

/// Lays out a grid centered on `goal` and facing the direction of travel. The units furthest
/// forward take the front rows, and each row is filled from side to side in the order the units
/// already stand, so that paths cross as little as possible. Ties go to the lowest id, and the
/// result does not depend on the order the units were given in.
pub fn plan_formation(units: &[(SimId, Vec2Fp)], goal: Vec2Fp, spacing: Fp) -> Formation {
    plan_formation_facing(units, goal, spacing, None)
}

/// `plan_formation`, but with the grid facing `facing`, a unit vector, where the player chose
/// one by dragging (`SimCommand::Faced`), rather than the way the group travels.
pub fn plan_formation_facing(units: &[(SimId, Vec2Fp)], goal: Vec2Fp, spacing: Fp, facing: Option<Vec2Fp>) -> Formation {
    // Taken about the goal, so that mirror-image groups have mirror-image centers.
    let center = crate::math::fp::mean_about(units.iter().map(|&(_, position)| position), goal);
    let travel = (goal - center).normalized();
    let forward = match facing.filter(|facing| *facing != Vec2Fp::ZERO) {
        Some(facing) => facing,
        None if travel == Vec2Fp::ZERO => Vec2Fp::new(Fp::ZERO, Fp::ONE),
        None => travel,
    };
    let (fx, fy) = (i64::from(forward.x.to_bits()), i64::from(forward.y.to_bits()));
    // To the right of the direction of travel.
    let (rx, ry) = (fy, -fx);
    let along = |position: Vec2Fp, ax: i64, ay: i64| {
        i64::from((position.x - center.x).to_bits()) * ax + i64::from((position.y - center.y).to_bits()) * ay
    };

    let columns = column_count(units.len());
    let rows = units.len().div_ceil(columns);

    // Sort everyone from front to back, then fill rows from left to right.
    let mut order: Vec<usize> = (0..units.len()).collect();
    order.sort_unstable_by_key(|&index| (-along(units[index].1, fx, fy), units[index].0));
    let mut slots = vec![goal; units.len()];
    let spacing_raw = i64::from(spacing.to_bits());
    for (row, row_units) in order.chunks_mut(columns).enumerate() {
        row_units.sort_unstable_by_key(|&index| (along(units[index].1, rx, ry), units[index].0));
        // In half-spacings, so that even counts stay centered without rounding.
        let depth = (rows as i64 - 1) - 2 * row as i64;
        let width = row_units.len() as i64;
        for (column, &index) in row_units.iter().enumerate() {
            let side = 2 * column as i64 - (width - 1);
            // Rounded toward zero, so that a formation facing the other way is its mirror image:
            // shifted down, each offset rounded toward negative infinity, a raw bit further out
            // on one side than the other.
            let offset = |forward_axis: i64, right_axis: i64| {
                (forward_axis * depth + right_axis * side) * spacing_raw / 2 / (1 << FP_FRAC_BITS)
            };
            slots[index] = Vec2Fp::new(
                Fp::from_bits(goal.x.to_bits().saturating_add(offset(fx, rx) as i32)),
                Fp::from_bits(goal.y.to_bits().saturating_add(offset(fy, ry) as i32)),
            );
        }
    }
    let reach = (columns as i64 + rows as i64) * spacing_raw / 2 + 4 * spacing_raw;
    Formation { slots, approach_radius: Fp::from_bits(reach as i32), center, forward }
}

/// The gap between formation spots, in halves of the largest unit's radius.
pub const FORMATION_SPACING_RADII: i32 = 5;
/// The gap between the spots aircraft land on together, in the largest one's radius: a radius
/// clear between two of them, as models are about two radii long.
pub const AIR_FORMATION_SPACING_RADII: i32 = 3;

/// A unit given a move, as `arrival_spots` needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mover {
    pub id: SimId,
    pub position: Vec2Fp,
    pub radius: Fp,
    pub move_class: MoveClass,
    pub is_structure: bool,
}

/// Where each unit of a group move or attack-move to `goal` will stand once there, worked out as
/// the simulation's own group-move planning does (`SimWorld::plan_orders`), so that a preview of
/// it shows where the units really end up: the group split by the way each kind goes and by
/// width, each part in a grid of its own centered on the goal, ground units and aircraft apart.
/// Facing the way each part travels, or `facing`, a unit vector, where the player chose one;
/// then all the ground units stand in one grid, rather than a grid for each part.
/// A unit with no spot of its own, alone or on an attack-move in the air, makes for the goal.
/// `formation` is for a formation move. `has_water` is the map's. Before spots on ground a unit cannot stand on are moved to the
/// nearest it can, which this leaves to the caller, as it knows nothing of the terrain.
pub fn arrival_spots(movers: &[Mover], goal: Vec2Fp, attack: bool, formation: bool, facing: Option<Vec2Fp>, has_water: bool) -> Vec<(SimId, Vec2Fp)> {
    let family = |mover: &Mover| match mover.move_class {
        MoveClass::Naval | MoveClass::Submarine => MoveClass::Naval,
        MoveClass::Hover | MoveClass::Seabed if has_water => MoveClass::Hover,
        MoveClass::Hover | MoveClass::Seabed | MoveClass::Land | MoveClass::Air => MoveClass::Land,
    };
    let clearance = |mover: &Mover| if mover.move_class == MoveClass::Air || mover.is_structure { 0 } else { super::flowfield::clearance_for_radius(mover.radius) };
    let mut spots = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let unique: Vec<Mover> = movers.iter().copied().filter(|mover| seen.insert(mover.id)).collect();
    // Given a facing, all the ground units stand in one grid, whatever routes they take.
    let walking = |mover: &&Mover| mover.move_class != MoveClass::Air && !mover.is_structure;
    let shared: Option<Vec<(SimId, Vec2Fp)>> = facing.and_then(|facing| {
        let walkers: Vec<(SimId, Vec2Fp)> = unique.iter().filter(walking).map(|mover| (mover.id, mover.position)).collect();
        let largest = unique.iter().filter(walking).map(|mover| mover.radius.to_bits()).max()?;
        (walkers.len() >= 2).then(|| {
            let formation = plan_formation_facing(&walkers, goal, Fp::from_bits(largest * FORMATION_SPACING_RADII / 2), Some(facing));
            walkers.iter().map(|walker| walker.0).zip(formation.slots).collect()
        })
    });
    for wanted in [MoveClass::Land, MoveClass::Hover, MoveClass::Naval] {
        let group: Vec<Mover> = unique.iter().copied().filter(|mover| family(mover) == wanted).collect();
        let widths: std::collections::BTreeSet<u8> = group.iter().map(clearance).collect();
        for width in widths {
            let part: Vec<Mover> = group.iter().copied().filter(|mover| clearance(mover) == width).collect();
            let largest = part.iter().map(|mover| mover.radius.to_bits()).max().unwrap_or(0);
            let walkers: Vec<(SimId, Vec2Fp)> = part.iter().filter(|mover| mover.move_class != MoveClass::Air && !mover.is_structure).map(|mover| (mover.id, mover.position)).collect();
            let fliers: Vec<&Mover> = part.iter().filter(|mover| mover.move_class == MoveClass::Air).collect();
            if let Some(shared) = &shared {
                spots.extend(walkers.iter().map(|walker| (walker.0, shared.iter().find(|spot| spot.0 == walker.0).map_or(goal, |spot| spot.1))));
            } else if walkers.len() >= 2 {
                let formation = plan_formation_facing(&walkers, goal, Fp::from_bits(largest * FORMATION_SPACING_RADII / 2), facing);
                spots.extend(walkers.iter().map(|walker| walker.0).zip(formation.slots));
            } else {
                spots.extend(walkers.iter().map(|walker| (walker.0, goal)));
            }
            // On a formation move, aircraft on their own keep a grid, an attack-move's too.
            if (!attack || (formation && walkers.is_empty())) && fliers.len() >= 2 {
                let largest_flier = fliers.iter().map(|mover| mover.radius.to_bits()).max().unwrap_or(0);
                let positions: Vec<(SimId, Vec2Fp)> = fliers.iter().map(|mover| (mover.id, mover.position)).collect();
                let formation = plan_formation_facing(&positions, goal, Fp::from_bits(largest_flier.saturating_mul(AIR_FORMATION_SPACING_RADII)), facing);
                spots.extend(positions.iter().map(|flier| flier.0).zip(formation.slots));
            } else {
                spots.extend(fliers.iter().map(|mover| (mover.id, goal)));
            }
        }
    }
    spots
}

/// A spread attack's plan (`plan_spread`): where each unit swings out to on the way in, and where
/// it strikes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spread {
    /// The lanes, from the left of the direction of travel to the right: each lane's units, as
    /// indices into the units given, and the point the lane swings out to.
    pub lanes: Vec<(Vec<usize>, Vec2Fp)>,
    /// Each unit's own point on its lane's way in, in the order the units were given.
    pub approach: Vec<Vec2Fp>,
    /// Each unit's point over the target, in the order the units were given: spread across it
    /// on the side the unit comes in from, so that the group strikes across a front rather than
    /// one spot.
    pub strike: Vec<Vec2Fp>,
}

/// The most lanes a spread attack fans into. Each lane has its own route, so this bounds the
/// cost of the order.
pub const SPREAD_LANES: usize = 12;

/// Plans a spread attack on `goal`: rather than all making for one point and arriving as the
/// block they set out in, the units fan out into lanes on the way in and come at the target from
/// across an arc, each lane from its own side. Each unit takes the lane on its own side, in the
/// order they stand across the way, so that no unit's way crosses another's on the way out, and
/// within a lane the units are spread across it and staggered in depth, by a fixed hash of
/// their ids, so that they arrive in ragged waves rather than rows. `aloft` is for a group
/// that is all aircraft, which fans out wider. Integer math only, and the
/// result does not depend on the order the units were given in.
pub fn plan_spread(units: &[(SimId, Vec2Fp)], goal: Vec2Fp, spacing: Fp, aloft: bool) -> Spread {
    let count = units.len();
    let center = crate::math::fp::mean_about(units.iter().map(|&(_, position)| position), goal);
    let travel = (goal - center).normalized();
    let forward = if travel == Vec2Fp::ZERO { Vec2Fp::new(Fp::ZERO, Fp::ONE) } else { travel };
    let (fx, fy) = (i64::from(forward.x.to_bits()), i64::from(forward.y.to_bits()));
    let (rx, ry) = (fy, -fx);
    let one = 1_i64 << FP_FRAC_BITS;
    let along = |position: Vec2Fp, ax: i64, ay: i64| (i64::from((position.x - center.x).to_bits()) * ax + i64::from((position.y - center.y).to_bits()) * ay) / one;
    let distance = i64::from(crate::math::fp::sqrt_wide(goal.distance_squared(&center)).to_bits());
    let spacing_raw = i64::from(spacing.to_bits()).max(1);
    // How far out from the target the lanes swing to: half the way there, but never so close
    // that they have no room to fan, nor so far that a short hop goes backwards.
    let reach = (distance / 2).max(spacing_raw * 6);
    // How wide the fan is at that distance. Aircraft, which may overlap in flight and need no
    // ground to stand on, take a spacing each, up to an arc about as wide as it is far out,
    // about 50 degrees either side. A group on the ground fans out about three times as wide
    // as its arrival grid would be, up to half that arc, so that it widens into a front
    // without being thrown out over ground it cannot cross.
    let width = if aloft { spacing_raw * count as i64 } else { spacing_raw * (count as u64).isqrt().max(1) as i64 * 3 }.min(if aloft { reach * 2 } else { reach }).max(spacing_raw);
    let lanes = count.clamp(1, SPREAD_LANES);
    // Left to right across the way, ties by id.
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_unstable_by_key(|&index| (along(units[index].1, rx, ry), units[index].0));
    let point = |dx: i64, dy: i64| Vec2Fp::new(Fp::from_bits(goal.x.to_bits().saturating_add(dx as i32)), Fp::from_bits(goal.y.to_bits().saturating_add(dy as i32)));
    // The point on the arc `side` across from the middle, in raw units, `out` from the goal:
    // straight back along the way in for the middle, and turned toward the side for the rest,
    // so that the outer lanes come in from wider angles.
    let on_arc = |side: i64, out: i64| {
        let (bx, by) = (-fx * reach / one + rx * side / one, -fy * reach / one + ry * side / one);
        let length = ((bx * bx + by * by) as u64).isqrt().max(1) as i64;
        point(bx * out / length, by * out / length)
    };
    let mut approach = vec![goal; count];
    let mut strike = vec![goal; count];
    let mut planned = Vec::with_capacity(lanes);
    let mut start = 0;
    for lane in 0..lanes {
        // As even as can be, the extra units in the middle lanes.
        let size = count / lanes + usize::from(lane < count % lanes);
        let members: Vec<usize> = order[start..start + size].to_vec();
        start += size;
        let lane_side = if lanes == 1 { 0 } else { (2 * lane as i64 - (lanes as i64 - 1)) * width / (2 * (lanes as i64 - 1)) };
        planned.push((members.clone(), on_arc(lane_side, reach)));
        let lane_width = width / lanes as i64;
        for (slot, &index) in members.iter().enumerate() {
            let hash = spread_hash(units[index].0);
            // Across the lane, evenly, then nudged up to a third of a gap either way. Aircraft,
            // which may cross in flight, are nudged as far as a file of the block they set out
            // in is from the next once fanned out, so that the files break up into a cloud
            // rather than carrying on as lines.
            let gap = lane_width / members.len().max(1) as i64;
            let nudge = if aloft { width / (count as u64).isqrt().max(1) as i64 * 3 / 5 } else { gap / 3 };
            let across = lane_side - lane_width / 2 + gap * slot as i64 + gap / 2 + ((hash & 0xFFFF) as i64 - 0x8000) * nudge / 0x8000;
            // Staggered in depth: up to four spacings further out, or ten for aircraft, so that
            // they come in as ragged waves rather than one line.
            let depth = ((hash >> 16) & 0xFF) as i64 * spacing_raw * if aloft { 10 } else { 4 } / 256;
            approach[index] = on_arc(across, reach + depth);
            // Over the target, the fan closes to a quarter of its width, still on its side.
            strike[index] = point(rx * across / 4 / one, ry * across / 4 / one);
        }
    }
    Spread { lanes: planned, approach, strike }
}

/// A fixed hash of an id, the same on every machine.
fn spread_hash(id: SimId) -> u64 {
    let mut value = u64::from(id.0).wrapping_add(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

/// How far a member may be from its spot before the formation waits for it, in spacings.
const LAG_SPACINGS: i64 = 4;
/// Further than this from its spot, a member follows the route on its own to catch up.
const CATCH_UP_SPACINGS: i64 = 12;
/// A plane keeping formation aims this many ticks of the pace ahead of its spot.
const AIM_AHEAD_TICKS: i32 = 8;
/// And makes up the distance it is behind its spot, or ahead of it, over about this many ticks.
const CATCH_UP_TICKS: i32 = 8;
/// The most a formation turns in a tick, in radians: about 6 degrees.
const MAX_TURN_RAW: i32 = 430;

/// A group on a formation move. A leader point walks the group's route at a speed every member
/// can keep, and each member keeps to its own spot in a grid that moves and turns with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Travel {
    pub leader: Vec2Fp,
    /// A unit vector.
    pub heading: Vec2Fp,
    pub speed: Fp,
    /// The most the grid turns in a tick, in radians, so that its outer spots move no faster
    /// than its members can.
    pub max_turn: Fp,
    pub lag_distance: Fp,
    pub catch_up_distance: Fp,
    /// How long the leader has been waiting for members to catch up.
    pub held_ticks: u32,
    /// Each member's spot, ahead of the leader and to its right. Sorted by id.
    pub members: Vec<(SimId, Fp, Fp)>,
    /// A flight of aircraft, whose leader flies straight to the goal rather than along the
    /// ground's route, and whose members steer onto their spots as planes do (`step_aircraft`).
    pub aloft: bool,
}

impl Travel {
    /// Lays the group out as it will stand at the goal, and starts the leader at its center.
    /// `members` are each unit's id, start, and top speed.
    pub fn plan(members: &[(SimId, Vec2Fp, Fp)], formation: &Formation, goal: Vec2Fp, spacing: Fp) -> Self {
        let (forward, right) = (formation.forward, Vec2Fp::new(formation.forward.y, -formation.forward.x));
        let dot = |a: Vec2Fp, b: Vec2Fp| a.x * b.x + a.y * b.y;
        let mut spots: Vec<(SimId, Fp, Fp)> = members
            .iter()
            .zip(&formation.slots)
            .map(|(&(id, _, _), &slot)| (id, dot(slot - goal, forward), dot(slot - goal, right)))
            .collect();
        spots.sort_unstable_by_key(|spot| spot.0);
        // The slowest member sets the pace, with some to spare so that it can catch up after a bend.
        let slowest = members.iter().map(|member| member.2).min().unwrap_or(Fp::ONE);
        let speed = slowest * 9 / 10;
        let reach = spots.iter().map(|&(_, ahead, aside)| ahead.abs().max(aside.abs())).max().unwrap_or(Fp::ZERO);
        // An outer spot moves `reach` times the turn, which should stay within half the pace.
        let max_turn = if reach > Fp::ZERO { (speed / 2 / reach).min(Fp::from_bits(MAX_TURN_RAW)) } else { Fp::from_bits(MAX_TURN_RAW) };
        let spacings = |count: i64| Fp::from_bits((i64::from(spacing.to_bits()) * count) as i32);
        Self {
            leader: formation.center,
            heading: forward,
            speed,
            max_turn: max_turn.max(Fp::from_bits(1)),
            lag_distance: spacings(LAG_SPACINGS),
            catch_up_distance: spacings(CATCH_UP_SPACINGS),
            held_ticks: 0,
            members: spots,
            aloft: false,
        }
    }

    /// The same for a flight of aircraft (see `aloft`). `members` are each plane's id, start, top
    /// speed and slowest speed. The pace is the slowest's, with some to spare as on the ground,
    /// but never below what any member can fly at: a plane cannot hang back as a tank can. One
    /// that cannot fly as slowly as the slowest can fly fast (an attack bomber with a strategic
    /// bomber) flies to its spot on its own, as aircraft did before they kept formation.
    pub fn plan_aloft(members: &[(SimId, Vec2Fp, Fp, Fp)], formation: &Formation, goal: Vec2Fp, spacing: Fp) -> Self {
        let slowest = members.iter().map(|member| member.2).min().unwrap_or(Fp::ONE);
        let floor = members.iter().map(|member| member.3.min(member.2)).filter(|&floor| floor <= slowest).max().unwrap_or(Fp::ZERO);
        let pace = (slowest * 9 / 10).max(floor).min(slowest);
        let walkers: Vec<(SimId, Vec2Fp, Fp)> = members.iter().map(|&(id, start, top, _)| (id, start, top)).collect();
        let mut travel = Self::plan(&walkers, formation, goal, spacing);
        let keeps_up: Vec<SimId> = members.iter().filter(|member| member.3.min(member.2) <= pace).map(|member| member.0).collect();
        travel.members.retain(|member| keeps_up.contains(&member.0));
        travel.speed = pace;
        travel.aloft = true;
        // A plane far off its spot, such as one still lifting off, catches up from further out
        // than a tank would: a few seconds' flight.
        let seconds = |ticks: i32| pace * ticks;
        travel.lag_distance = travel.lag_distance.max(seconds(10));
        travel.catch_up_distance = travel.catch_up_distance.max(seconds(40));
        travel
    }

    /// Where a member of a flight aims for, and how fast it flies, to keep its spot: a point a
    /// little ahead of its spot along the way, so that it flies alongside the others rather than
    /// chasing a point, and the pace, sped up while it is behind its spot and eased off while
    /// it is ahead, within what it can fly.
    pub fn aloft_steer(&self, id: SimId, here: Vec2Fp, floor: Fp, top: Fp) -> Option<(Vec2Fp, Fp)> {
        let spot = self.spot(id)?;
        let lead = self.speed * AIM_AHEAD_TICKS;
        let offset = spot - here;
        let behind = mul_toward_zero(offset.x, self.heading.x) + mul_toward_zero(offset.y, self.heading.y);
        let speed = (self.speed + behind / CATCH_UP_TICKS).clamp(floor.min(top), top);
        Some((spot + self.heading.scaled(lead), speed))
    }

    /// A member's spot right now, if it is a member.
    pub fn spot(&self, id: SimId) -> Option<Vec2Fp> {
        let index = self.members.binary_search_by_key(&id, |member| member.0).ok()?;
        let (_, ahead, aside) = self.members[index];
        let right = Vec2Fp::new(self.heading.y, -self.heading.x);
        Some(self.leader + self.heading.scaled(ahead) + right.scaled(aside))
    }

    pub fn hash_state(&self, hasher: &mut impl Hasher) {
        for value in [self.leader.x, self.leader.y, self.heading.x, self.heading.y, self.speed, self.max_turn, self.lag_distance, self.catch_up_distance] {
            hasher.write(&value.to_bits().to_le_bytes());
        }
        hasher.write(&self.held_ticks.to_le_bytes());
        hasher.write(&[u8::from(self.aloft)]);
        hasher.write(&(self.members.len() as u64).to_le_bytes());
        for &(id, ahead, aside) in &self.members {
            hasher.write(&id.0.to_le_bytes());
            hasher.write(&ahead.to_bits().to_le_bytes());
            hasher.write(&aside.to_bits().to_le_bytes());
        }
    }
}

/// Whether a point is within `distance` of another.
pub fn within(a: Vec2Fp, b: Vec2Fp, distance: Fp) -> bool {
    a.distance_squared(&b) <= wide_mul(distance, distance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::fp::{fp_int, sqrt_wide};

    fn point(x: i32, y: i32) -> Vec2Fp {
        Vec2Fp::new(fp_int(x), fp_int(y))
    }

    fn line_of_units(count: u32) -> Vec<(SimId, Vec2Fp)> {
        (0..count).map(|id| (SimId(id), point(id as i32 * 10, 0))).collect()
    }

    /// A block of `columns` across (along y) and as many rows as it takes back along x, as a
    /// group moving east would stand.
    fn block(count: u32, columns: u32) -> Vec<(SimId, Vec2Fp)> {
        (0..count).map(|id| (SimId(id), point(1000 - (id / columns) as i32 * 40, 5000 + (id % columns) as i32 * 40))).collect()
    }

    #[test]
    fn a_spread_attack_puts_every_unit_in_one_lane_and_does_not_depend_on_their_order() {
        let units = block(420, 30);
        let goal = point(5000, 5000);
        let spread = plan_spread(&units, goal, fp_int(40), true);
        assert_eq!(spread.lanes.len(), SPREAD_LANES);
        let mut seen: Vec<usize> = spread.lanes.iter().flat_map(|(members, _)| members.clone()).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..units.len()).collect::<Vec<_>>());
        let mut reversed = units.clone();
        reversed.reverse();
        let again = plan_spread(&reversed, goal, fp_int(40), true);
        for (index, &(id, _)) in units.iter().enumerate() {
            let other = reversed.iter().position(|&(other, _)| other == id).expect("same units");
            assert_eq!(spread.approach[index], again.approach[other]);
            assert_eq!(spread.strike[index], again.strike[other]);
        }
    }

    #[test]
    fn a_spread_attack_fans_out_wide_and_breaks_up_the_block_it_set_out_in() {
        let units = block(420, 30);
        let goal = point(5000, 5000);
        let spread = plan_spread(&units, goal, fp_int(40), true);
        let ys: Vec<i32> = spread.approach.iter().map(|point| point.y.to_num::<i32>()).collect();
        let span = ys.iter().max().unwrap() - ys.iter().min().unwrap();
        assert!(span > 2500, "aircraft fan across an arc about as wide as it is far out: {span}");
        // The units of one file of the block (one column) end up spread across far more than
        // the block's own gap between files, and at different depths.
        let file: Vec<Vec2Fp> = (0..14).map(|row| spread.approach[row * 30 + 7]).collect();
        let (low, high) = file.iter().fold((i32::MAX, i32::MIN), |(low, high), point| (low.min(point.y.to_num()), high.max(point.y.to_num())));
        assert!(high - low > 120, "a file breaks up: {low}..{high}");
        let xs: Vec<i32> = file.iter().map(|point| point.x.to_num()).collect();
        assert!(xs.iter().max().unwrap() - xs.iter().min().unwrap() > 100, "and comes in ragged: {xs:?}");
        // On the ground, the same group spreads less wide, about three of its grids across.
        let ground = plan_spread(&units, goal, fp_int(40), false);
        let ground_span = ground.approach.iter().map(|point| point.y.to_num::<i32>()).max().unwrap() - ground.approach.iter().map(|point| point.y.to_num::<i32>()).min().unwrap();
        assert!(ground_span < span && ground_span > 30 * 40, "{ground_span}");
        // Every strike point is near the target, on the side the unit came from.
        for (index, strike) in spread.strike.iter().enumerate() {
            assert!(sqrt_wide(strike.distance_squared(&goal)) < fp_int(1000));
            let came_from = spread.approach[index].y - goal.y;
            assert!((strike.y - goal.y).signum() == came_from.signum() || (strike.y - goal.y).abs() < fp_int(200), "{index}: strikes at {} from {}", strike.y - goal.y, came_from);
        }
    }

    #[test]
    fn the_grid_is_wider_than_it_is_deep() {
        assert_eq!(column_count(1), 2);
        assert_eq!(column_count(2), 2);
        assert_eq!(column_count(8), 4);
        assert_eq!(column_count(50), 10);
        assert_eq!(column_count(5_000), 100);
    }

    #[test]
    fn slots_are_centered_on_the_goal_and_evenly_spaced() {
        let units = line_of_units(16);
        let goal = point(1_000, 1_000);
        let spacing = fp_int(20);
        let formation = plan_formation(&units, goal, spacing);
        assert_eq!(formation.slots.len(), 16);
        let count = formation.slots.len() as i32;
        let mean = |value: fn(&Vec2Fp) -> Fp| formation.slots.iter().map(|slot| value(slot).to_num::<i32>()).sum::<i32>() / count;
        assert!((mean(|slot| slot.x) - 1_000).abs() <= 1, "off center in x");
        assert!((mean(|slot| slot.y) - 1_000).abs() <= 1, "off center in y");
        for (index, slot) in formation.slots.iter().enumerate() {
            for other in &formation.slots[index + 1..] {
                let distance = sqrt_wide(slot.distance_squared(other));
                assert!(distance >= fp_int(19), "two slots are only {distance} apart");
            }
        }
    }

    #[test]
    fn the_formation_lines_up_across_the_direction_of_travel() {
        // Moving along +Y, from a block far below the goal.
        let units: Vec<_> = (0..8).map(|id| (SimId(id), point(id as i32 * 10, id as i32 % 2 * 10))).collect();
        let goal = point(35, 2_000);
        let formation = plan_formation(&units, goal, fp_int(20));
        let span = |value: fn(&Vec2Fp) -> Fp| {
            let values: Vec<i32> = formation.slots.iter().map(|slot| value(slot).to_num()).collect();
            values.iter().max().unwrap() - values.iter().min().unwrap()
        };
        assert!(span(|slot| slot.x) > span(|slot| slot.y), "the wide side should face the direction of travel");
    }

    #[test]
    fn units_keep_their_side_so_that_paths_do_not_cross() {
        // Few enough to fit one row, heading straight up.
        let units: Vec<_> = (0..3).map(|id| (SimId(id), point(id as i32 * 30, 0))).collect();
        let formation = plan_formation(&units, point(30, 3_000), fp_int(10));
        let xs: Vec<Fp> = formation.slots.iter().map(|slot| slot.x).collect();
        assert!(xs.windows(2).all(|pair| pair[0] < pair[1]), "left to right should stay left to right: {xs:?}");
    }

    #[test]
    fn the_unit_furthest_forward_takes_the_front() {
        let units = [(SimId(1), point(0, 500)), (SimId(2), point(0, 0)), (SimId(3), point(10, 250)), (SimId(4), point(10, 0)), (SimId(5), point(0, 300))];
        let formation = plan_formation(&units, point(0, 2_000), fp_int(10));
        let lead = formation.slots[0];
        let last = formation.slots[1];
        assert!(lead.y > last.y, "the leader should end up ahead: {lead:?} {last:?}");
    }

    #[test]
    fn the_result_does_not_depend_on_input_order() {
        let units = line_of_units(12);
        let mut reversed = units.clone();
        reversed.reverse();
        let goal = point(500, 900);
        let forward = plan_formation(&units, goal, fp_int(15));
        let backward = plan_formation(&reversed, goal, fp_int(15));
        for (index, &(id, _)) in units.iter().enumerate() {
            let other = reversed.iter().position(|(candidate, _)| *candidate == id).unwrap();
            assert_eq!(forward.slots[index], backward.slots[other]);
        }
    }

    fn travel_for(units: &[(SimId, Vec2Fp)], goal: Vec2Fp) -> (Formation, Travel) {
        let members: Vec<(SimId, Vec2Fp, Fp)> = units.iter().map(|&(id, at)| (id, at, fp_int(4))).collect();
        let formation = plan_formation(units, goal, fp_int(10));
        let travel = Travel::plan(&members, &formation, goal, fp_int(10));
        (formation, travel)
    }

    #[test]
    fn the_moving_grid_starts_as_the_arrival_grid_moved_to_the_group() {
        let units = line_of_units(9);
        let goal = point(40, 2_000);
        let (formation, travel) = travel_for(&units, goal);
        assert_eq!(travel.leader, formation.center);
        for (&(id, _), &slot) in units.iter().zip(&formation.slots) {
            let spot = travel.spot(id).unwrap();
            let expected = slot - goal + formation.center;
            let close = |a: Fp, b: Fp| (a - b).abs() <= Fp::from_bits(8);
            assert!(close(spot.x, expected.x) && close(spot.y, expected.y), "{id:?}: {spot:?} against {expected:?}");
        }
        assert_eq!(travel.spot(SimId(99)), None, "not a member");
    }

    #[test]
    fn the_grid_turns_with_its_heading() {
        let units = line_of_units(4);
        let (_, mut travel) = travel_for(&units, point(15, 2_000));
        let before: Vec<Vec2Fp> = units.iter().map(|&(id, _)| travel.spot(id).unwrap() - travel.leader).collect();
        // A quarter turn to the right: forward becomes what was the right.
        travel.heading = Vec2Fp::new(travel.heading.y, -travel.heading.x);
        for (&(id, _), was) in units.iter().zip(&before) {
            let now = travel.spot(id).unwrap() - travel.leader;
            let turned = Vec2Fp::new(was.y, -was.x);
            assert!((now.x - turned.x).abs() <= Fp::from_bits(8) && (now.y - turned.y).abs() <= Fp::from_bits(8), "{now:?} against {turned:?}");
        }
    }

    #[test]
    fn the_slowest_sets_the_pace_and_wide_grids_turn_slowly() {
        let units = line_of_units(40);
        let mut members: Vec<(SimId, Vec2Fp, Fp)> = units.iter().map(|&(id, at)| (id, at, fp_int(5))).collect();
        members[7].2 = fp_int(2);
        let formation = plan_formation(&units, point(200, 3_000), fp_int(10));
        let wide = Travel::plan(&members, &formation, point(200, 3_000), fp_int(10));
        assert_eq!(wide.speed, fp_int(2) * 9 / 10);
        let narrow = Travel::plan(&members[..2], &plan_formation(&units[..2], point(200, 3_000), fp_int(10)), point(200, 3_000), fp_int(10));
        assert!(wide.max_turn < narrow.max_turn, "{} against {}", wide.max_turn, narrow.max_turn);
    }

    #[test]
    fn stacked_units_and_a_goal_at_the_center_are_still_valid() {
        let units = [(SimId(1), point(100, 100)), (SimId(2), point(100, 100))];
        let formation = plan_formation(&units, point(100, 100), fp_int(10));
        assert_ne!(formation.slots[0], formation.slots[1]);
    }
}

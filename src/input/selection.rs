//! Drag-box selection (screen to world).

use crate::math::fp::{Fp, Vec2Fp};
use crate::render::camera::Camera;
use crate::sim::commands::SimCommand;
use crate::sim::components::{SimId, Team};
use crate::sim::world::UnitView;

/// Drags shorter than this, in pixels, count as a click.
pub const CLICK_THRESHOLD_PX: f64 = 4.0;
/// Two clicks on a unit within this many seconds make a double click.
const DOUBLE_CLICK_SECONDS: f64 = 0.4;
/// How far from a unit's center a click can land and still select it.
const CLICK_RADIUS_PX: f64 = 12.0;
/// How far from an enemy a right-click can land and still be an order at it: twice a far-off
/// unit's symbol, which is all there is to click when zoomed out.
pub const TARGET_CLICK_RADIUS_PX: f64 = 22.0;

/// Tracks the left-button drag and the current selection (sorted by `SimId`).
#[derive(Default)]
pub struct Selection {
    drag_start: Option<[f64; 2]>,
    cursor: [f64; 2],
    selected: Vec<SimId>,
    /// The time, from `set_clock`, so that double clicks can be timed.
    clock: f64,
    last_click: Option<(SimId, f64)>,
    /// Whether the player has picked units since this was last checked, for the sound.
    picked: bool,
    /// Which blueprints, by index, can attack. Empty treats every unit as armed.
    armed: Vec<bool>,
    /// Which blueprints, by index, are commanders (`commander_table`). Empty means none are.
    commanders: Vec<bool>,
}

/// Which blueprints, by index, belong with an army when a group is picked (`prefer_fighters`):
/// those with a weapon, a shield, or a missile or torpedo defense, such as mobile shields and
/// escort corvettes, and the air scouts, which go with an army to find its targets; but not those
/// that build structures, engineers, apart from the commander, nor transports.
/// A missile submarine, which builds its own missiles, belongs; counting anything with build
/// power as an engineer left it out, and the corvettes, which have no gun.
pub fn army_table(blueprints: &crate::sim::blueprints::BlueprintDb) -> Vec<bool> {
    blueprints
        .iter()
        .map(|def| {
            let scout = def.is_air() && def.transport.is_none() && def.builds.is_empty();
            let fights = scout || def.weapon.is_some() || !def.extra_weapons.is_empty() || def.shield.is_some() || def.missile_defense.is_some() || def.torpedo_defense.is_some();
            let engineer = def.builds.iter().any(|&built| blueprints.get(built).is_structure()) && !def.is_commander();
            !def.is_structure() && fights && !engineer
        })
        .collect()
}

/// Which blueprints, by index, are commanders.
pub fn commander_table(blueprints: &crate::sim::blueprints::BlueprintDb) -> Vec<bool> {
    blueprints.iter().map(|def| def.is_commander()).collect()
}

/// Of a group picked together, the units that can fight, if there are any: a box over an army
/// and its engineers means the army. Otherwise mobile units, if any, over structures: a box over
/// a base and an army means the army. The commander can fight, but a box over it and the army
/// means the army: it is picked with a click, or a box over it without other fighters.
pub fn prefer_fighters(found: Vec<SimId>, units: &[UnitView], armed: &[bool], commanders: &[bool]) -> Vec<SimId> {
    let unit = |id: &SimId| units.binary_search_by_key(id, |unit| unit.id).ok().map(|index| &units[index]);
    let is_mobile = |id: &SimId| unit(id).is_some_and(|unit| !unit.is_structure);
    let is_fighter = |id: &SimId| is_mobile(id) && unit(id).is_some_and(|unit| armed.is_empty() || armed.get(usize::from(unit.blueprint)).copied().unwrap_or(false));
    let is_commander = |id: &SimId| unit(id).is_some_and(|unit| commanders.get(usize::from(unit.blueprint)).copied().unwrap_or(false));
    if found.iter().any(|id| is_fighter(id) && !is_commander(id)) {
        found.into_iter().filter(|id| is_fighter(id) && !is_commander(id)).collect()
    } else if found.iter().any(is_fighter) {
        found.into_iter().filter(is_fighter).collect()
    } else if found.iter().any(is_mobile) {
        found.into_iter().filter(is_mobile).collect()
    } else {
        found
    }
}

impl Selection {
    /// Tells the selection which blueprints, by index, can attack.
    pub fn set_armed(&mut self, armed: Vec<bool>) {
        self.armed = armed;
    }

    /// Tells the selection which blueprints, by index, are commanders.
    pub fn set_commanders(&mut self, commanders: Vec<bool>) {
        self.commanders = commanders;
    }

    /// Selects every unit of the team, those that can fight if there are any (`prefer_fighters`).
    pub fn select_all(&mut self, units: &[UnitView], team: Team) {
        let all = units.iter().filter(|unit| own(unit, team)).map(|unit| unit.id).collect();
        let found = prefer_fighters(all, units, &self.armed, &self.commanders);
        self.select(found);
    }

    pub fn selected(&self) -> &[SimId] {
        &self.selected
    }

    pub fn clear(&mut self) {
        self.selected.clear();
    }

    /// Whether units have been picked since the last call. Picking units that were already
    /// selected counts. Removing units, clicking empty ground, and units dying do not.
    pub fn take_picked(&mut self) -> bool {
        std::mem::take(&mut self.picked)
    }

    pub fn move_cursor(&mut self, cursor: [f64; 2]) {
        self.cursor = cursor;
    }

    pub const fn cursor(&self) -> [f64; 2] {
        self.cursor
    }

    pub fn begin_drag(&mut self) {
        self.drag_start = Some(self.cursor);
    }

    /// The current box as `(min, max)` in pixels, once the drag is long enough to be a box.
    pub fn drag_box(&self) -> Option<([f64; 2], [f64; 2])> {
        let start = self.drag_start?;
        let min = [start[0].min(self.cursor[0]), start[1].min(self.cursor[1])];
        let max = [start[0].max(self.cursor[0]), start[1].max(self.cursor[1])];
        (max[0] - min[0] >= CLICK_THRESHOLD_PX || max[1] - min[1] >= CLICK_THRESHOLD_PX).then_some((min, max))
    }

    /// Ends the drag, replacing the selection with the player's units in the box,
    /// or the nearest one if it was a click.
    pub fn end_drag(&mut self, units: &[UnitView], camera: &Camera, team: Team) {
        self.finish_drag(units, camera, team, false);
    }

    /// Ends the drag. When adding, a box adds to the selection, a click on a unit adds or
    /// removes it, and a click on empty ground leaves the selection alone.
    pub fn finish_drag(&mut self, units: &[UnitView], camera: &Camera, team: Team, adding: bool) {
        let dragged = self.drag_box();
        let Some(start) = self.drag_start.take() else {
            return;
        };
        if dragged.is_none() {
            let clicked = nearest_unit(units, camera, team, start);
            let previous = self.last_click.take();
            if let Some(clicked) = clicked {
                let is_double = previous.is_some_and(|(unit, time)| unit == clicked && self.clock - time <= DOUBLE_CLICK_SECONDS);
                if is_double {
                    self.select_type_on_screen(clicked, units, camera, team, adding);
                    return;
                }
                self.last_click = Some((clicked, self.clock));
            }
        } else {
            self.last_click = None;
        }
        if adding && dragged.is_none() {
            if let Some(clicked) = nearest_unit(units, camera, team, start) {
                match self.selected.binary_search(&clicked) {
                    Ok(index) => {
                        self.selected.remove(index);
                    }
                    Err(index) => {
                        self.selected.insert(index, clicked);
                        self.picked = true;
                    }
                }
            }
            return;
        }
        let previous = if adding { std::mem::take(&mut self.selected) } else { Vec::new() };
        let found = match dragged {
            Some((min, max)) => prefer_fighters(units_in_box(units, camera, team, min, max), units, &self.armed, &self.commanders),
            None => nearest_unit(units, camera, team, start).into_iter().collect::<Vec<_>>(),
        };
        self.picked |= !found.is_empty();
        self.selected = found;
        if adding {
            self.selected.extend(previous);
            self.selected.sort_unstable();
            self.selected.dedup();
        }
    }

    /// Selects every unit of the same type as `clicked` that the player can see on screen.
    fn select_type_on_screen(&mut self, clicked: SimId, units: &[UnitView], camera: &Camera, team: Team, adding: bool) {
        let Ok(index) = units.binary_search_by_key(&clicked, |unit| unit.id) else {
            return;
        };
        let blueprint = units[index].blueprint;
        let viewport = camera.viewport();
        let same_type = units.iter().filter(|unit| own(unit, team) && unit.blueprint == blueprint).filter(|unit| {
            screen_position(unit, camera).is_some_and(|p| p[0] >= 0.0 && p[0] <= viewport[0] && p[1] >= 0.0 && p[1] <= viewport[1])
        });
        let found = prefer_fighters(same_type.map(|unit| unit.id).collect(), units, &self.armed, &self.commanders);
        if !adding {
            self.selected.clear();
        }
        self.selected.extend(found);
        self.picked = true;
        self.selected.sort_unstable();
        self.selected.dedup();
    }

    /// Replaces the selection directly, for hotkeys and scripted runs. Ids must be sorted.
    pub fn set_clock(&mut self, seconds: f64) {
        self.clock = seconds;
    }

    pub fn select(&mut self, ids: Vec<SimId>) {
        self.picked |= !ids.is_empty();
        self.selected = ids;
        self.selected.sort_unstable();
        self.selected.dedup();
    }

    /// Adds to the selection, keeping what is already there.
    pub fn add(&mut self, ids: &[SimId]) {
        self.picked |= !ids.is_empty();
        self.selected.extend_from_slice(ids);
        self.selected.sort_unstable();
        self.selected.dedup();
    }

    /// Removes units that have died, given the current units sorted by `SimId`.
    pub fn retain_alive(&mut self, units: &[UnitView]) {
        self.selected.retain(|id| units.binary_search_by_key(id, |unit| unit.id).is_ok());
    }
}

fn screen_position(unit: &UnitView, camera: &Camera) -> Option<[f64; 2]> {
    camera.world_to_screen([raw_to_world(unit.x), raw_to_world(unit.y), raw_to_world(unit.z)])
}

fn raw_to_world(raw: i32) -> f64 {
    f64::from(raw) / 4096.0
}

/// The team's units whose centers are inside a screen box, sorted by `SimId`.
/// Saved selections, on the number keys. Group 1 is the key 1, and group 0 is the key 0.
#[derive(Clone, Debug, Default)]
pub struct ControlGroups {
    groups: [Vec<SimId>; 10],
    /// The last group recalled, and when, to spot a second press of its key.
    last_recall: Option<(usize, f64)>,
}

impl ControlGroups {
    /// Notes that a group was recalled at `now`, in seconds, and says whether this was the
    /// second press of its key in quick succession, which jumps the camera to it.
    pub fn recalled_twice(&mut self, group: usize, now: f64) -> bool {
        let twice = self.last_recall.is_some_and(|(last, at)| last == group && now - at <= DOUBLE_CLICK_SECONDS);
        // A third press starts a new pair rather than jumping again.
        self.last_recall = if twice { None } else { Some((group, now)) };
        twice
    }

    /// Replaces a group with these units. Group numbers run from 0 to 9.
    pub fn store(&mut self, group: usize, units: &[SimId]) {
        self.groups[group] = units.to_vec();
    }

    /// Forgets a group. Returns whether there was anything in it.
    pub fn clear(&mut self, group: usize) -> bool {
        let had_units = !self.groups[group].is_empty();
        self.groups[group].clear();
        had_units
    }

    /// The groups with living units, in keyboard order, with 0 last.
    pub fn in_use(&self, units: &[UnitView]) -> Vec<(usize, Vec<SimId>)> {
        (1..10)
            .chain(std::iter::once(0))
            .filter_map(|group| {
                let alive: Vec<SimId> = self.groups[group].iter().copied().filter(|id| units.binary_search_by_key(id, |unit| unit.id).is_ok()).collect();
                (!alive.is_empty()).then_some((group, alive))
            })
            .collect()
    }

    /// The group's units that are still alive, given the current units sorted by `SimId`.
    pub fn recall(&mut self, group: usize, units: &[UnitView]) -> &[SimId] {
        let members = &mut self.groups[group];
        members.retain(|id| units.binary_search_by_key(id, |unit| unit.id).is_ok());
        members
    }
}

/// The middle of a group's units, in world units, if any of them are on the map.
pub fn group_center(members: &[SimId], units: &[UnitView]) -> Option<[f64; 2]> {
    let positions: Vec<[f64; 2]> = members
        .iter()
        .filter_map(|id| units.binary_search_by_key(id, |unit| unit.id).ok().map(|index| &units[index]))
        .map(|unit| [f64::from(unit.x) / 4096.0, f64::from(unit.y) / 4096.0])
        .collect();
    if positions.is_empty() {
        return None;
    }
    let count = positions.len() as f64;
    Some([positions.iter().map(|p| p[0]).sum::<f64>() / count, positions.iter().map(|p| p[1]).sum::<f64>() / count])
}

/// Whether a unit is the person's own, to select and command: on their team, and not an ally's.
pub fn own(unit: &UnitView, team: Team) -> bool {
    unit.team == team && !unit.ally
}

pub fn units_in_box(units: &[UnitView], camera: &Camera, team: Team, min: [f64; 2], max: [f64; 2]) -> Vec<SimId> {
    units
        .iter()
        .filter(|unit| own(unit, team))
        .filter(|unit| {
            screen_position(unit, camera)
                .is_some_and(|p| p[0] >= min[0] && p[0] <= max[0] && p[1] >= min[1] && p[1] <= max[1])
        })
        .map(|unit| unit.id)
        .collect()
}

/// The person's own unit closest to a screen point, if any is close enough: not an ally's, which
/// is theirs to command.
pub fn nearest_unit(units: &[UnitView], camera: &Camera, team: Team, point: [f64; 2]) -> Option<SimId> {
    nearest_matching(units, camera, point, CLICK_RADIUS_PX, |unit| own(unit, team))
}

/// The team's unit closest to a screen point, within `reach_px` of it or anywhere on it as it is
/// drawn, if bigger.
pub fn nearest_unit_within(units: &[UnitView], camera: &Camera, team: Team, point: [f64; 2], reach_px: f64) -> Option<SimId> {
    nearest_matching(units, camera, point, reach_px, |unit| unit.team == team)
}

/// The unit `keep` accepts closest to a screen point, within `reach_px` of it or anywhere on it
/// as it is drawn, if bigger.
fn nearest_matching(units: &[UnitView], camera: &Camera, point: [f64; 2], reach_px: f64, keep: impl Fn(&UnitView) -> bool) -> Option<SimId> {
    let mut best: Option<(f64, SimId)> = None;
    // Zoomed out, where units show as icons, a click anywhere on an icon picks its unit, its
    // edges and tech dots too.
    let icons = camera.altitude() >= crate::icons::ICON_ALTITUDE;
    let scale = camera.pixels_per_point();
    let (half_width, above, below) = (crate::icons::HIT_HALF_WIDTH_PT * scale, crate::icons::HIT_ABOVE_PT * scale, crate::icons::HIT_BELOW_PT * scale);
    for unit in units.iter().filter(|unit| keep(unit)) {
        if let Some(p) = screen_position(unit, camera) {
            let distance = (p[0] - point[0]).powi(2) + (p[1] - point[1]).powi(2);
            // Large units can be clicked anywhere on them, as they appear on screen.
            let radius = raw_to_world(unit.radius);
            let edge = camera.world_to_screen([raw_to_world(unit.x) + radius, raw_to_world(unit.y), raw_to_world(unit.z)]);
            let apparent = edge.map_or(0.0, |edge| (edge[0] - p[0]).hypot(edge[1] - p[1]));
            let reach = reach_px.max(apparent);
            let on_icon = icons && (point[0] - p[0]).abs() <= half_width && (-above..=below).contains(&(point[1] - p[1]));
            // A structure's ground is square, out to its corners, which a circle of its radius
            // misses: zoomed in, a factory's corners were not clickable.
            let on_footprint = unit.is_structure && inside_footprint(unit, camera, point);
            if (on_icon || on_footprint || distance <= reach * reach) && best.is_none_or(|(closest, _)| distance < closest) {
                best = Some((distance, unit.id));
            }
        }
    }
    best.map(|(_, id)| id)
}

/// Whether a screen point is on a structure's square footprint, as the camera shows it: its
/// four corners at its foot, projected, with the point inside them.
fn inside_footprint(unit: &UnitView, camera: &Camera, point: [f64; 2]) -> bool {
    let (x, y, radius) = (raw_to_world(unit.x), raw_to_world(unit.y), raw_to_world(unit.radius));
    // Structures stand with their middle a radius above the ground.
    let ground = raw_to_world(unit.z) - radius;
    let corners: Option<Vec<[f64; 2]>> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .iter()
        .map(|&(dx, dy)| camera.world_to_screen([x + dx * radius, y + dy * radius, ground]))
        .collect();
    let Some(corners) = corners else {
        return false;
    };
    // Inside a convex outline: on the same side of every edge.
    let sides: Vec<f64> = (0..4)
        .map(|index| {
            let (a, b) = (corners[index], corners[(index + 1) % 4]);
            (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0])
        })
        .collect();
    sides.iter().all(|&side| side >= 0.0) || sides.iter().all(|&side| side <= 0.0)
}

/// Builds the order for a right-click. This is the one place a float becomes simulation
/// input. Every instance receives the resulting fixed-point command, so it stays deterministic.
pub fn order_command(units: &[SimId], ground: [f64; 2], attack_move: bool) -> SimCommand {
    let goal = Vec2Fp::new(Fp::from_num(ground[0]), Fp::from_num(ground[1]));
    let units = units.to_vec();
    if attack_move {
        SimCommand::AttackMove { units, goal }
    } else {
        SimCommand::Move { units, goal }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> Camera {
        let mut camera = Camera::new(81_920.0, [1000.0, 800.0]);
        camera.look_at(40_000.0, 40_000.0, 0.0);
        camera
    }

    fn unit(id: u32, team: Team, x: f64, y: f64) -> UnitView {
        let raw = |value: f64| (value * 4096.0) as i32;
        UnitView {
            id: SimId(id),
            team,
            x: raw(x),
            y: raw(y),
            z: raw(1.0),
            radius: raw(1.0),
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


    fn plain_unit(id: u32) -> UnitView {
        UnitView { id: SimId(id), team: Team::Blue, x: 0, y: 0, z: 0, radius: 4096, blueprint: u16::MAX, faction: Default::default(), health_permille: 1000, built_permille: 1000, is_structure: false, facing: [0, 0], aim: [0, 0], extra_aims: [[0; 2]; 3], pitches: [0; 4], working: false, assembling: None, upgrade: None, remembered: false, ally: false, owner: None }
    }

    #[test]
    fn control_groups_keep_any_mix_of_units_apart_from_each_other() {
        let units: Vec<UnitView> = (1..=5).map(plain_unit).collect();
        let mut groups = ControlGroups::default();
        groups.store(1, &[SimId(1), SimId(4)]);
        groups.store(0, &[SimId(5)]);
        assert_eq!(groups.recall(1, &units), [SimId(1), SimId(4)]);
        assert_eq!(groups.recall(0, &units), [SimId(5)]);
        assert!(groups.recall(2, &units).is_empty());
        groups.store(1, &[SimId(2)]);
        assert_eq!(groups.recall(1, &units), [SimId(2)], "storing again replaces the group");
    }

    #[test]
    fn clearing_a_group_forgets_its_units_and_only_that_group() {
        let units: Vec<UnitView> = (1..=3).map(plain_unit).collect();
        let mut groups = ControlGroups::default();
        groups.store(1, &[SimId(1)]);
        groups.store(2, &[SimId(2)]);
        assert!(groups.clear(1));
        assert!(groups.recall(1, &units).is_empty());
        assert_eq!(groups.recall(2, &units), [SimId(2)]);
        assert!(!groups.clear(1), "there was nothing left to clear");
    }

    #[test]
    fn the_sidebar_lists_groups_in_keyboard_order_without_empty_or_dead_ones() {
        let units: Vec<UnitView> = (1..=3).map(plain_unit).collect();
        let mut groups = ControlGroups::default();
        assert!(groups.in_use(&units).is_empty());
        groups.store(0, &[SimId(3)]);
        groups.store(4, &[SimId(9)]);
        groups.store(2, &[SimId(1), SimId(9)]);
        assert_eq!(groups.in_use(&units), [(2, vec![SimId(1)]), (0, vec![SimId(3)])], "0 comes last, as on the keyboard");
    }

    #[test]
    fn dead_units_drop_out_of_control_groups() {
        let mut groups = ControlGroups::default();
        groups.store(3, &[SimId(1), SimId(2), SimId(3)]);
        let survivors = [plain_unit(1), plain_unit(3)];
        assert_eq!(groups.recall(3, &survivors), [SimId(1), SimId(3)]);
        assert!(groups.recall(3, &[]).is_empty());
    }

    #[test]
    fn a_quick_second_press_of_a_group_key_jumps_to_it_and_a_third_does_not() {
        let mut groups = ControlGroups::default();
        assert!(!groups.recalled_twice(1, 10.0), "the first press only selects");
        assert!(groups.recalled_twice(1, 10.3), "a second within 0.4 seconds jumps");
        assert!(!groups.recalled_twice(1, 10.5), "a third starts over");
        assert!(!groups.recalled_twice(1, 11.0), "too slow");
        assert!(!groups.recalled_twice(2, 11.1), "another group's key is not a second press");
        assert!(groups.recalled_twice(2, 11.2));
    }

    #[test]
    fn a_groups_center_is_the_middle_of_its_units_on_the_map() {
        let unit = |id: u32, x: i32, y: i32| UnitView { x: x * 4096, y: y * 4096, ..plain_unit(id) };
        let units = [unit(1, 100, 200), unit(2, 300, 400), unit(5, 900, 900)];
        assert_eq!(group_center(&[SimId(1), SimId(2)], &units), Some([200.0, 300.0]));
        assert_eq!(group_center(&[SimId(1), SimId(7)], &units), Some([100.0, 200.0]), "units no longer on the map are left out");
        assert_eq!(group_center(&[SimId(7)], &units), None);
    }

    #[test]
    fn recalling_a_group_can_add_to_a_selection_without_duplicates_and_stays_sorted() {
        let mut selection = Selection::default();
        selection.select(vec![SimId(3), SimId(1), SimId(3)]);
        assert_eq!(selection.selected(), [SimId(1), SimId(3)], "drawing relies on this being sorted");
        selection.add(&[SimId(2), SimId(3)]);
        assert_eq!(selection.selected(), [SimId(1), SimId(2), SimId(3)]);
    }

    #[test]
    fn box_selects_only_visible_units_on_the_team() {
        let camera = camera();
        let center = camera.world_to_screen([40_000.0, 40_000.0, 1.0]).unwrap();
        let units = [
            unit(1, Team::Blue, 40_000.0, 40_000.0),
            unit(2, Team::Red, 40_000.0, 40_000.0),
            unit(3, Team::Blue, 79_000.0, 79_000.0),
        ];
        let min = [center[0] - 20.0, center[1] - 20.0];
        let max = [center[0] + 20.0, center[1] + 20.0];
        assert_eq!(units_in_box(&units, &camera, Team::Blue, min, max), [SimId(1)]);
    }

    /// Blue units at the middle of the screen: an armed tank (blueprint 0), an unarmed engineer
    /// (1), and an armed turret (0, a structure).
    fn army_and_engineer() -> (Vec<UnitView>, Vec<bool>) {
        let mut units = vec![unit(1, Team::Blue, 40_000.0, 40_000.0), unit(2, Team::Blue, 40_002.0, 40_000.0), unit(3, Team::Blue, 40_004.0, 40_000.0)];
        units[0].blueprint = 0;
        units[1].blueprint = 1;
        units[2].blueprint = 0;
        units[2].is_structure = true;
        (units, vec![true, false])
    }

    #[test]
    fn a_box_over_fighters_and_engineers_selects_only_the_fighters() {
        let camera = camera();
        let (units, armed) = army_and_engineer();
        let mut selection = Selection::default();
        selection.set_armed(armed.clone());
        let center = camera.world_to_screen([40_002.0, 40_000.0, 1.0]).unwrap();
        selection.move_cursor([center[0] - 40.0, center[1] - 40.0]);
        selection.begin_drag();
        selection.move_cursor([center[0] + 40.0, center[1] + 40.0]);
        selection.end_drag(&units, &camera, Team::Blue);
        assert_eq!(selection.selected(), [SimId(1)], "the tank, not the engineer or the turret");
        // Without a fighter, the engineer; without units, the structures.
        assert_eq!(prefer_fighters(vec![SimId(2), SimId(3)], &units, &armed, &[]), [SimId(2)]);
        assert_eq!(prefer_fighters(vec![SimId(3)], &units, &armed, &[]), [SimId(3)]);
    }

    #[test]
    fn a_box_over_the_commander_and_fighters_selects_only_the_fighters() {
        // Blueprint 0 is a tank, 1 an engineer, 2 the commander.
        let mut units = vec![unit(1, Team::Blue, 40_000.0, 40_000.0), unit(2, Team::Blue, 40_002.0, 40_000.0), unit(3, Team::Blue, 40_004.0, 40_000.0)];
        units[0].blueprint = 2;
        units[1].blueprint = 0;
        units[2].blueprint = 1;
        let armed = [true, false, true];
        let commanders = [false, false, true];
        let pick = |found: Vec<SimId>| prefer_fighters(found, &units, &armed, &commanders);
        assert_eq!(pick(vec![SimId(1), SimId(2), SimId(3)]), [SimId(2)], "the tank, not the commander or the engineer");
        assert_eq!(pick(vec![SimId(1), SimId(3)]), [SimId(1)], "the commander over an engineer, as before");
        assert_eq!(pick(vec![SimId(1)]), [SimId(1)], "the commander boxed alone");
        let camera = camera();
        let mut selection = Selection::default();
        selection.set_armed(armed.to_vec());
        selection.set_commanders(commanders.to_vec());
        let center = camera.world_to_screen([40_002.0, 40_000.0, 1.0]).unwrap();
        selection.move_cursor([center[0] - 40.0, center[1] - 40.0]);
        selection.begin_drag();
        selection.move_cursor([center[0] + 40.0, center[1] + 40.0]);
        selection.end_drag(&units, &camera, Team::Blue);
        assert_eq!(selection.selected(), [SimId(2)]);
    }

    /// The whole fleet, missile submarines and escort corvettes too, belongs with an army, and so
    /// do mobile shields and the commander; engineers do not.
    #[test]
    fn the_army_includes_support_ships_and_missile_submarines_but_not_engineers() {
        let db = crate::sim::blueprints::BlueprintDb::standard();
        let table = army_table(&db);
        let army = |key: &str| table[usize::from(db.id(key).0)];
        for key in ["t3_missile_sub", "t2_escort_corvette", "t2_mobile_shield", "t3_battleship", "t1_attack_sub", "command_rig", "t1_medium_tank", "t1_air_scout", "t3_spy_plane"] {
            assert!(army(key), "{key} belongs with the army");
        }
        for key in ["t1_engineer", "t2_engineer", "t3_engineer", "t2_combat_engineer", "field_rig", "land_factory_t1", "t1_light_transport"] {
            assert!(!army(key), "{key} does not");
        }
    }

    #[test]
    fn select_all_selects_the_army_or_everything_without_one() {
        let (mut units, armed) = army_and_engineer();
        units.push(unit(4, Team::Red, 0.0, 0.0));
        units[3].blueprint = 0;
        let mut selection = Selection::default();
        selection.set_armed(armed);
        selection.select_all(&units, Team::Blue);
        assert_eq!(selection.selected(), [SimId(1)], "only Blue's fighting units");
        units.remove(0);
        selection.select_all(&units, Team::Blue);
        assert_eq!(selection.selected(), [SimId(2)], "with no fighters, the units that do not fight");
    }

    #[test]
    fn short_drag_is_a_click_on_the_nearest_unit() {
        let camera = camera();
        let units = [unit(1, Team::Blue, 40_000.0, 40_000.0), unit(2, Team::Blue, 40_050.0, 40_000.0)];
        let at = camera.world_to_screen([40_000.0, 40_000.0, 1.0]).unwrap();
        let mut selection = Selection::default();
        selection.move_cursor(at);
        selection.begin_drag();
        selection.move_cursor([at[0] + 1.0, at[1]]);
        assert!(selection.drag_box().is_none());
        selection.end_drag(&units, &camera, Team::Blue);
        assert_eq!(selection.selected(), [SimId(1)]);
    }

    /// Zoomed out to icons, a click anywhere on a unit's icon picks it, out to its edges and its
    /// tech tab beneath, on a screen of any scale; beyond the icon it does not.
    #[test]
    fn a_click_anywhere_on_an_icon_picks_its_unit() {
        for scale in [1.0, 2.0] {
            let mut camera = Camera::new(81_920.0, [1000.0 * scale, 800.0 * scale]);
            camera.look_at(40_000.0, 40_000.0, crate::icons::ICON_ALTITUDE * 3.0);
            camera.set_pixels_per_point(scale);
            let units = [unit(1, Team::Blue, 40_000.0, 40_000.0)];
            let at = camera.world_to_screen([40_000.0, 40_000.0, 1.0]).unwrap();
            let pick = |dx: f64, dy: f64| nearest_unit(&units, &camera, Team::Blue, [at[0] + dx * scale, at[1] + dy * scale]);
            // A vehicle's frame reaches 13.5 points to either side at its base; its T3 tab, 18.5 below.
            for (dx, dy) in [(13.0, 0.0), (-13.0, 6.0), (12.0, -6.0), (0.0, 18.0), (5.0, 17.0)] {
                assert_eq!(pick(dx, dy), Some(SimId(1)), "at ({dx}, {dy}) points, scale {scale}");
            }
            for (dx, dy) in [(24.0, 0.0), (0.0, -24.0), (0.0, 28.0)] {
                assert_eq!(pick(dx, dy), None, "at ({dx}, {dy}) points, scale {scale}");
            }
        }
    }

    /// A structure is clickable out to the corners of its square footprint, which lie outside
    /// a circle of its radius, zoomed in close.
    #[test]
    fn a_structure_is_clickable_at_its_corners() {
        let mut camera = Camera::new(81_920.0, [1000.0, 800.0]);
        camera.look_at(40_000.0, 40_000.0, 0.0);
        camera.set_altitude(200.0);
        let raw = |value: f64| (value * 4096.0) as i32;
        let factory = UnitView { radius: raw(40.0), z: raw(40.0), is_structure: true, ..unit(1, Team::Blue, 40_000.0, 40_000.0) };
        // Its corners, some of them past the circle the picking would otherwise use: its radius
        // as drawn around its middle, which stands a radius up.
        let middle = camera.world_to_screen([40_000.0, 40_000.0, 40.0]).expect("on screen");
        let edge = camera.world_to_screen([40_000.0 + 40.0, 40_000.0, 40.0]).expect("on screen");
        let circle = (edge[0] - middle[0]).hypot(edge[1] - middle[1]).max(CLICK_RADIUS_PX);
        let corners: Vec<[f64; 2]> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .map(|&(dx, dy)| camera.world_to_screen([40_000.0 + 38.0 * dx, 40_000.0 + 38.0 * dy, 0.0]).expect("on screen"))
            .collect();
        assert!(corners.iter().any(|corner| (corner[0] - middle[0]).hypot(corner[1] - middle[1]) > circle), "some corner is outside the circle");
        for corner in corners {
            assert_eq!(nearest_unit(&[factory], &camera, Team::Blue, corner), Some(SimId(1)), "a click at {corner:?}");
        }
        // But not past its corner.
        let outside = camera.world_to_screen([40_000.0 + 60.0, 40_000.0 + 60.0, 0.0]).expect("on screen");
        assert_eq!(nearest_unit(&[factory], &camera, Team::Blue, outside), None);
    }

    /// An ally's units, on the person's team but another player's, cannot be selected: by click,
    /// by box, or all at once. They can still be told apart from enemies, who stay targets.
    #[test]
    fn an_allys_units_cannot_be_selected() {
        let camera = camera();
        let mine = unit(1, Team::Blue, 40_000.0, 40_000.0);
        let allys = UnitView { ally: true, ..unit(2, Team::Blue, 40_100.0, 40_000.0) };
        let units = [mine, allys];
        let at = |x: f64| camera.world_to_screen([x, 40_000.0, 1.0]).expect("on screen");
        assert_eq!(nearest_unit(&units, &camera, Team::Blue, at(40_000.0)), Some(SimId(1)));
        assert_eq!(nearest_unit(&units, &camera, Team::Blue, at(40_100.0)), None, "an ally's unit is not picked");
        let (min, max) = ([0.0, 0.0], [10_000.0, 10_000.0]);
        assert_eq!(units_in_box(&units, &camera, Team::Blue, min, max), vec![SimId(1)]);
        let mut selection = Selection::default();
        selection.select_all(&units, Team::Blue);
        assert_eq!(selection.selected(), &[SimId(1)]);
        let enemy = UnitView { ally: true, ..unit(3, Team::Red, 40_200.0, 40_000.0) };
        assert_eq!(nearest_unit_within(&[enemy], &camera, Team::Red, at(40_200.0), 20.0), Some(SimId(3)), "an enemy's second player's units are still targets");
    }

    #[test]
    fn clicking_empty_ground_clears_the_selection() {
        let camera = camera();
        let units = [unit(1, Team::Blue, 40_000.0, 40_000.0)];
        let at = camera.world_to_screen([40_000.0, 40_000.0, 1.0]).unwrap();
        let mut selection = Selection::default();
        selection.move_cursor(at);
        selection.begin_drag();
        selection.end_drag(&units, &camera, Team::Blue);
        assert_eq!(selection.selected().len(), 1);
        selection.move_cursor([at[0] + 300.0, at[1]]);
        selection.begin_drag();
        selection.end_drag(&units, &camera, Team::Blue);
        assert!(selection.selected().is_empty());
    }

    fn click(selection: &mut Selection, units: &[UnitView], camera: &Camera, at: [f64; 2], adding: bool) {
        selection.move_cursor(at);
        selection.begin_drag();
        selection.finish_drag(units, camera, Team::Blue, adding);
    }

    #[test]
    fn shift_click_adds_and_removes_units_one_at_a_time() {
        let camera = camera();
        let units = [unit(1, Team::Blue, 40_000.0, 40_000.0), unit(2, Team::Blue, 40_050.0, 40_000.0)];
        let first = camera.world_to_screen([40_000.0, 40_000.0, 1.0]).unwrap();
        let second = camera.world_to_screen([40_050.0, 40_000.0, 1.0]).unwrap();
        let mut selection = Selection::default();
        click(&mut selection, &units, &camera, second, true);
        click(&mut selection, &units, &camera, first, true);
        assert_eq!(selection.selected(), [SimId(1), SimId(2)], "the selection must stay sorted");
        click(&mut selection, &units, &camera, second, true);
        assert_eq!(selection.selected(), [SimId(1)], "a second click removes it");
        click(&mut selection, &units, &camera, [first[0] + 300.0, first[1]], true);
        assert_eq!(selection.selected(), [SimId(1)], "missing keeps what is selected");
    }

    #[test]
    fn picking_units_any_way_is_reported_once() {
        let camera = camera();
        let units = [unit(1, Team::Blue, 40_000.0, 40_000.0), unit(2, Team::Blue, 40_050.0, 40_000.0)];
        let (first, second) = (camera.world_to_screen([40_000.0, 40_000.0, 1.0]).unwrap(), camera.world_to_screen([40_050.0, 40_000.0, 1.0]).unwrap());
        let mut selection = Selection::default();
        assert!(!selection.take_picked());

        click(&mut selection, &units, &camera, first, false);
        assert!(selection.take_picked(), "a click on a unit");
        assert!(!selection.take_picked(), "it should only be reported once");

        selection.move_cursor([first[0] - 10.0, first[1] - 10.0]);
        selection.begin_drag();
        selection.move_cursor([second[0] + 10.0, second[1] + 10.0]);
        selection.end_drag(&units, &camera, Team::Blue);
        assert!(selection.take_picked(), "a box");

        selection.select(vec![SimId(1)]);
        assert!(selection.take_picked(), "a hotkey or the quick select bar");
        selection.select(vec![SimId(1)]);
        assert!(selection.take_picked(), "pressing a group's key again, with the same units");
        selection.add(&[SimId(2)]);
        assert!(selection.take_picked(), "Shift on a bar");

        click(&mut selection, &units, &camera, first, false);
        selection.take_picked();
        click(&mut selection, &units, &camera, second, true);
        assert!(selection.take_picked(), "Shift-clicking a unit in");
    }

    #[test]
    fn a_double_click_is_reported() {
        let camera = camera();
        let units = [unit(1, Team::Blue, 40_000.0, 40_000.0)];
        let at = camera.world_to_screen([40_000.0, 40_000.0, 1.0]).unwrap();
        let mut selection = Selection::default();
        click(&mut selection, &units, &camera, at, false);
        selection.take_picked();
        click(&mut selection, &units, &camera, at, false);
        assert!(selection.take_picked());
    }

    #[test]
    fn nothing_is_reported_without_picking_units() {
        let camera = camera();
        let units = [unit(1, Team::Blue, 40_000.0, 40_000.0)];
        let at = camera.world_to_screen([40_000.0, 40_000.0, 1.0]).unwrap();
        let mut selection = Selection::default();

        let empty = [at[0] + 300.0, at[1]];
        click(&mut selection, &units, &camera, empty, false);
        assert!(!selection.take_picked(), "a click on empty ground");
        click(&mut selection, &units, &camera, empty, true);
        assert!(!selection.take_picked(), "a Shift-click on empty ground");
        selection.select(vec![]);
        assert!(!selection.take_picked(), "selecting nothing");
        selection.add(&[]);
        assert!(!selection.take_picked(), "adding nothing");

        click(&mut selection, &units, &camera, at, false);
        selection.take_picked();
        selection.set_clock(10.0);
        click(&mut selection, &units, &camera, at, true);
        assert!(selection.selected().is_empty(), "the test needs the unit removed");
        assert!(!selection.take_picked(), "a Shift-click removing a unit");

        click(&mut selection, &units, &camera, at, false);
        selection.take_picked();
        selection.retain_alive(&[]);
        assert!(!selection.take_picked(), "a selected unit dying");
        selection.clear();
        assert!(!selection.take_picked(), "clearing the selection");
    }

    #[test]
    fn shift_drag_adds_a_box_to_the_selection() {
        let camera = camera();
        let units = [unit(1, Team::Blue, 40_000.0, 40_000.0), unit(2, Team::Blue, 40_050.0, 40_000.0)];
        let first = camera.world_to_screen([40_000.0, 40_000.0, 1.0]).unwrap();
        let second = camera.world_to_screen([40_050.0, 40_000.0, 1.0]).unwrap();
        let mut selection = Selection::default();
        click(&mut selection, &units, &camera, first, false);
        selection.move_cursor([second[0] - 10.0, second[1] - 10.0]);
        selection.begin_drag();
        selection.move_cursor([second[0] + 10.0, second[1] + 10.0]);
        selection.finish_drag(&units, &camera, Team::Blue, true);
        assert_eq!(selection.selected(), [SimId(1), SimId(2)]);
    }

    /// Blue bots at 1 and 2, a Blue tank at 3, a Red bot at 4, and a Blue bot far off screen at 5.
    fn mixed_units() -> [UnitView; 5] {
        let typed = |id: u32, team: Team, blueprint: u16, x: f64| {
            let mut view = unit(id, team, x, 40_000.0);
            view.blueprint = blueprint;
            view
        };
        [
            typed(1, Team::Blue, 7, 40_000.0),
            typed(2, Team::Blue, 7, 40_050.0),
            typed(3, Team::Blue, 9, 40_100.0),
            typed(4, Team::Red, 7, 40_150.0),
            typed(5, Team::Blue, 7, 79_000.0),
        ]
    }

    #[test]
    fn double_click_selects_that_type_on_screen_only() {
        let camera = camera();
        let units = mixed_units();
        let at = camera.world_to_screen([40_000.0, 40_000.0, 1.0]).unwrap();
        let mut selection = Selection::default();
        selection.set_clock(10.0);
        click(&mut selection, &units, &camera, at, false);
        assert_eq!(selection.selected(), [SimId(1)], "one click selects one unit");
        selection.set_clock(10.2);
        click(&mut selection, &units, &camera, at, false);
        assert_eq!(selection.selected(), [SimId(1), SimId(2)], "not the tank, the enemy, or the unit off screen");
    }

    #[test]
    fn slow_clicks_and_clicks_on_different_units_are_not_a_double_click() {
        let camera = camera();
        let units = mixed_units();
        let first = camera.world_to_screen([40_000.0, 40_000.0, 1.0]).unwrap();
        let second = camera.world_to_screen([40_050.0, 40_000.0, 1.0]).unwrap();
        let mut selection = Selection::default();
        selection.set_clock(10.0);
        click(&mut selection, &units, &camera, first, false);
        selection.set_clock(11.0);
        click(&mut selection, &units, &camera, first, false);
        assert_eq!(selection.selected(), [SimId(1)], "too slow");
        selection.set_clock(11.1);
        click(&mut selection, &units, &camera, second, false);
        assert_eq!(selection.selected(), [SimId(2)], "a different unit");
    }

    #[test]
    fn shift_double_click_adds_the_type_to_the_selection() {
        let camera = camera();
        let units = mixed_units();
        let tank = camera.world_to_screen([40_100.0, 40_000.0, 1.0]).unwrap();
        let bot = camera.world_to_screen([40_000.0, 40_000.0, 1.0]).unwrap();
        let mut selection = Selection::default();
        selection.set_clock(10.0);
        click(&mut selection, &units, &camera, tank, false);
        selection.set_clock(11.0);
        click(&mut selection, &units, &camera, bot, true);
        selection.set_clock(11.2);
        click(&mut selection, &units, &camera, bot, true);
        assert_eq!(selection.selected(), [SimId(1), SimId(2), SimId(3)]);
    }

    #[test]
    fn dead_units_leave_the_selection() {
        let camera = camera();
        let units = [unit(1, Team::Blue, 40_000.0, 40_000.0)];
        let at = camera.world_to_screen([40_000.0, 40_000.0, 1.0]).unwrap();
        let mut selection = Selection::default();
        selection.move_cursor(at);
        selection.begin_drag();
        selection.end_drag(&units, &camera, Team::Blue);
        selection.retain_alive(&[]);
        assert!(selection.selected().is_empty());
    }
}

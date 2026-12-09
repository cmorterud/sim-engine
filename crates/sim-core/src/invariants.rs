//! Rules that hold in every match, checked from outside the simulation after each tick
//! (2026-12-09, the design owner's ask for systematic testing). The bugs that reached play so far
//! were each a rule broken in a way no unit test looked for: a dock turned into the submarine it
//! launched, bombers stuck past the map's edge, guns holding fire with an enemy in reach. Written
//! down here, every soak, fuzz run and test that cares can check them all, every tick, and report
//! the seed and tick a rule first broke at, which with the match's commands replays it exactly.
//!
//! Nothing here changes the world: `Invariants::check` reads a `&SimWorld`, and keeps its own
//! notes between ticks, so a match plays the same with the checks as without them.

use std::collections::BTreeMap;

use crate::math::fp::{Fp, Vec3Fp};
use crate::sim::blueprints::{BlueprintId, Res, Targets, WeaponKind};
use crate::sim::components::{
    Artillery, BeingCaptured, Blueprinted, Combat, Construction, DischargeOrder, ExtraWeapons, Flight, Health, Intel, MoveClass, PlayerId, Position, SimId, Team, Torpedo, UnitStats, Upgrading,
};
use crate::sim::world::SimWorld;

/// Ticks an aircraft may stay off the map before that counts as stuck there: 60 seconds. A
/// Strategic Bomber's pass carries it some 2,000 units past the edge, which it covers in well
/// under that, and an idle aircraft off the map lands just inside it.
pub const OFF_MAP_TICKS: u32 = 600;

/// Ticks a weapon may sit loaded, with an enemy it can certainly hit well inside its reach the
/// whole time, before that counts as holding fire: 20 seconds. Far longer than any reload, turret
/// slew, or target switch takes, so only a weapon that has stopped looking is caught.
pub const IDLE_WEAPON_TICKS: u32 = 200;

/// How often, in ticks, the weapons check looks for enemies in reach. Whether a weapon is loaded
/// is noted every tick, which is cheap; the search for targets is not.
pub const WEAPON_LOOK_EVERY: u32 = 10;

/// Which rule broke.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    /// `SimWorld::units` is sorted by id with no repeats, and every entry is a live unit.
    UnitList,
    /// The lists of factories, structures and silos are sorted, and hold only units.
    IndexLists,
    /// A unit's id is new: higher than any seen before, and below `next_sim_id`.
    FreshIds,
    /// A live unit has health above zero and no more than its most.
    Health,
    /// Each player's mass and energy are between zero and what they can store.
    Economy,
    /// Construction, upgrade and factory progress stay between zero and one.
    Progress,
    /// Every unit is within the outer margin, and everything but aircraft is on the map.
    InPlay,
    /// No aircraft stays off the map longer than `OFF_MAP_TICKS`.
    AircraftOffMap,
    /// A unit only becomes what its blueprint upgrades to, and never turns from a structure into
    /// a unit or back. The Strategic Missile Submarine once replaced the dock that built it.
    BlueprintChange,
    /// A unit changes hands only by being captured, and its team is its owner's.
    Ownership,
    /// A player's commander, while they are in the match, is a live commander of theirs.
    Commanders,
    /// A weapon does not sit loaded for `IDLE_WEAPON_TICKS` with an enemy it can hit in reach
    /// (the design owner's rule, 2026-11-28: weapons never idle).
    WeaponIdle,
    /// A match's result, once decided, does not change.
    MatchResult,
}

impl Rule {
    pub const fn name(self) -> &'static str {
        match self {
            Self::UnitList => "unit-list",
            Self::IndexLists => "index-lists",
            Self::FreshIds => "fresh-ids",
            Self::Health => "health",
            Self::Economy => "economy",
            Self::Progress => "progress",
            Self::InPlay => "in-play",
            Self::AircraftOffMap => "aircraft-off-map",
            Self::BlueprintChange => "blueprint-change",
            Self::Ownership => "ownership",
            Self::Commanders => "commanders",
            Self::WeaponIdle => "weapon-idle",
            Self::MatchResult => "match-result",
        }
    }

    pub const ALL: [Self; 13] = [
        Self::UnitList,
        Self::IndexLists,
        Self::FreshIds,
        Self::Health,
        Self::Economy,
        Self::Progress,
        Self::InPlay,
        Self::AircraftOffMap,
        Self::BlueprintChange,
        Self::Ownership,
        Self::Commanders,
        Self::WeaponIdle,
        Self::MatchResult,
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|rule| rule.name() == name)
    }
}

/// A rule broken, where and when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    pub tick: u32,
    pub rule: Rule,
    pub unit: Option<SimId>,
    pub detail: String,
}

impl std::fmt::Display for Violation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "tick {} ({}): {}", self.tick, format_time(self.tick), self.rule.name())?;
        if let Some(unit) = self.unit {
            write!(f, " unit {}", unit.0)?;
        }
        write!(f, ": {}", self.detail)
    }
}

fn format_time(tick: u32) -> String {
    let seconds = tick / 10;
    format!("{}:{:02}.{}", seconds / 60, seconds % 60, tick % 10)
}

/// What the checks remember of a unit from one tick to the next.
#[derive(Copy, Clone, Debug)]
struct Memory {
    blueprint: BlueprintId,
    owner: PlayerId,
    structure: bool,
    being_captured: bool,
}

/// A weapon's place: the unit, and 0 for its main weapon or 1 + the index of an extra one.
type WeaponKey = (u32, u16);

/// The checks' notes between ticks. One for each match, fed every tick in order.
#[derive(Default)]
pub struct Invariants {
    units: BTreeMap<u32, Memory>,
    highest_id: Option<u32>,
    off_map_since: BTreeMap<u32, u32>,
    /// The last tick each weapon was seen unloaded: firing, or reloading.
    last_unloaded: BTreeMap<WeaponKey, u32>,
    /// Since when each weapon has had a sure target in reach at every look.
    target_since: BTreeMap<WeaponKey, u32>,
    result: Option<crate::sim::world::MatchResult>,
    /// Rules switched off, for a test that breaks one on purpose.
    skip: Vec<Rule>,
    /// `IDLE_WEAPON_TICKS` and `OFF_MAP_TICKS`, unless a test tightens them.
    limits: Option<(u32, u32)>,
    /// Each (rule, unit) is reported once, so a rule broken for a minute is one line, not 600.
    reported: std::collections::BTreeSet<(Rule, u32)>,
    pub violations: Vec<Violation>,
}

impl Invariants {
    pub fn new() -> Self {
        Self::default()
    }

    /// Without these rules.
    #[must_use]
    pub fn without(mut self, rules: &[Rule]) -> Self {
        self.skip.extend_from_slice(rules);
        self
    }

    /// With other limits than `IDLE_WEAPON_TICKS` and `OFF_MAP_TICKS`, to see the checks at work.
    #[must_use]
    pub fn with_limits(mut self, idle_weapon_ticks: u32, off_map_ticks: u32) -> Self {
        self.limits = Some((idle_weapon_ticks, off_map_ticks));
        self
    }

    fn idle_limit(&self) -> u32 {
        self.limits.map_or(IDLE_WEAPON_TICKS, |limits| limits.0)
    }

    fn off_map_limit(&self) -> u32 {
        self.limits.map_or(OFF_MAP_TICKS, |limits| limits.1)
    }

    /// The first rule broken, if any has been.
    pub fn first(&self) -> Option<&Violation> {
        self.violations.first()
    }

    /// Checks every rule against `world` after a tick, and returns how many new violations it
    /// found (they are added to `violations`).
    pub fn check(&mut self, world: &SimWorld) -> usize {
        let before = self.violations.len();
        let tick = world.current_tick;
        let mut found: Vec<(Rule, Option<SimId>, String)> = Vec::new();
        self.check_lists(world, &mut found);
        self.check_units(world, &mut found);
        check_economy(world, &mut found);
        check_commanders(world, &mut found);
        self.check_weapons(world, &mut found);
        match (self.result, world.match_result) {
            (Some(was), now) if now != Some(was) => found.push((Rule::MatchResult, None, format!("the result was {was:?} and is now {now:?}"))),
            _ => self.result = world.match_result,
        }
        for (rule, unit, detail) in found {
            if self.skip.contains(&rule) || !self.reported.insert((rule, unit.map_or(u32::MAX, |unit| unit.0))) {
                continue;
            }
            self.violations.push(Violation { tick, rule, unit, detail });
        }
        self.violations.len() - before
    }

    fn check_lists(&mut self, world: &SimWorld, found: &mut Vec<(Rule, Option<SimId>, String)>) {
        if let Some(pair) = world.units.windows(2).find(|pair| pair[0].0 >= pair[1].0) {
            found.push((Rule::UnitList, Some(pair[1].0), format!("unit {} follows unit {} in the unit list", pair[1].0 .0, pair[0].0 .0)));
        }
        for &(id, entity) in &world.units {
            if world.ecs.get::<&UnitStats>(entity).is_err() || world.ecs.get::<&Position>(entity).is_err() || world.ecs.get::<&Blueprinted>(entity).is_err() {
                found.push((Rule::UnitList, Some(id), "in the unit list without the parts every unit has".to_string()));
            }
        }
        let in_units = |id: SimId| world.units.binary_search_by_key(&id, |unit| unit.0).is_ok();
        for (name, list) in [("factories", &world.factories), ("structures", &world.structures), ("silos", &world.silos)] {
            if let Some(pair) = list.windows(2).find(|pair| pair[0].0 >= pair[1].0) {
                found.push((Rule::IndexLists, Some(pair[1].0), format!("out of order in the {name} list")));
            }
            for &(id, _) in list.iter() {
                if !in_units(id) {
                    found.push((Rule::IndexLists, Some(id), format!("in the {name} list but not a unit")));
                }
            }
        }
        // Ids are never used twice: a unit new since the last tick has an id above every one seen.
        let highest_before = self.highest_id;
        for &(id, _) in &world.units {
            if id.0 >= world.next_sim_id {
                found.push((Rule::FreshIds, Some(id), format!("id {} is not below the next id {}", id.0, world.next_sim_id)));
            }
            // A unit set down from a transport comes back with its own id, but it was remembered
            // while it was carried (`check_units`), so it is not new.
            if !self.units.contains_key(&id.0) && highest_before.is_some_and(|highest| id.0 <= highest) {
                found.push((Rule::FreshIds, Some(id), format!("new unit {} has an id no higher than one seen before ({})", id.0, highest_before.unwrap_or(0))));
            }
            self.highest_id = Some(self.highest_id.map_or(id.0, |highest| highest.max(id.0)));
        }
    }

    fn check_units(&mut self, world: &SimWorld, found: &mut Vec<(Rule, Option<SimId>, String)>) {
        let terrain = &world.terrain;
        let tick = world.current_tick;
        let mut seen: BTreeMap<u32, Memory> = BTreeMap::new();
        for &(id, entity) in &world.units {
            let (Ok(stats), Ok(unit), Ok(position)) = (world.ecs.get::<&UnitStats>(entity), world.ecs.get::<&Blueprinted>(entity), world.ecs.get::<&Position>(entity)) else { continue };
            let blueprint = world.blueprints.get(unit.0);
            let name = &blueprint.key;
            if let Ok(health) = world.ecs.get::<&Health>(entity) {
                if health.current <= Fp::ZERO || health.current > health.max {
                    found.push((Rule::Health, Some(id), format!("{name} has health {} of {}", health.current, health.max)));
                }
            }
            if let Ok(construction) = world.ecs.get::<&Construction>(entity) {
                if construction.progress < Res::ZERO || construction.progress > Res::ONE {
                    found.push((Rule::Progress, Some(id), format!("{name} is {} built", construction.progress)));
                }
            }
            if let Ok(upgrading) = world.ecs.get::<&Upgrading>(entity) {
                if upgrading.progress < Res::ZERO || upgrading.progress > Res::ONE {
                    found.push((Rule::Progress, Some(id), format!("{name}'s upgrade is {} done", upgrading.progress)));
                }
            }
            let at = position.0.xy();
            let air = blueprint.is_air();
            if !terrain.in_play(at) {
                found.push((Rule::InPlay, Some(id), format!("{name} is at {} {}, past the outer margin", at.x, at.y)));
            } else if !air && !terrain.in_bounds(at) {
                found.push((Rule::InPlay, Some(id), format!("{name} is at {} {}, off the map", at.x, at.y)));
            }
            if air {
                if terrain.in_bounds(at) {
                    self.off_map_since.remove(&id.0);
                } else {
                    let since = *self.off_map_since.entry(id.0).or_insert(tick);
                    if tick - since >= self.off_map_limit() {
                        found.push((Rule::AircraftOffMap, Some(id), format!("{name} has been off the map since tick {since}, now at {} {}", at.x, at.y)));
                    }
                }
            }
            if world.players.get(usize::from(stats.owner.0)) != Some(&stats.team) {
                found.push((Rule::Ownership, Some(id), format!("{name} is on {:?} but its owner, player {}, is not", stats.team, stats.owner.0)));
            }
            let memory = Memory { blueprint: unit.0, owner: stats.owner, structure: blueprint.is_structure(), being_captured: world.ecs.get::<&BeingCaptured>(entity).is_ok() };
            if let Some(was) = self.units.get(&id.0) {
                if was.blueprint != memory.blueprint {
                    let before = world.blueprints.get(was.blueprint);
                    if before.upgrades_to != Some(memory.blueprint) {
                        found.push((Rule::BlueprintChange, Some(id), format!("{} turned into {name}, which it does not upgrade to", before.key)));
                    } else if was.structure != memory.structure {
                        found.push((Rule::BlueprintChange, Some(id), format!("{} turned into {name}, from a {} into a {}", before.key, kind(was.structure), kind(memory.structure))));
                    }
                }
                if was.owner != memory.owner && !was.being_captured && !memory.being_captured {
                    found.push((Rule::Ownership, Some(id), format!("{name} went from player {} to player {} without being captured", was.owner.0, memory.owner.0)));
                }
            }
            seen.insert(id.0, memory);
        }
        // Units inside transports are out of the unit list until they are set down: keep what
        // was known of them, so that they are not new when they come back.
        for &(id, _) in &world.carried {
            if let Some(&memory) = self.units.get(&id.0) {
                seen.insert(id.0, memory);
            }
        }
        self.off_map_since.retain(|id, _| seen.contains_key(id));
        self.units = seen;
    }

    fn check_weapons(&mut self, world: &SimWorld, found: &mut Vec<(Rule, Option<SimId>, String)>) {
        let tick = world.current_tick;
        // Every tick: which weapons are unloaded, which is all a firing weapon ever is after a
        // tick (it reloads on the tick it fires).
        for &(id, entity) in &world.units {
            if let Ok(combat) = world.ecs.get::<&Combat>(entity) {
                if combat.ticks_until_ready > 0 || !combat.enabled {
                    self.last_unloaded.insert((id.0, 0), tick);
                }
            }
            if let Ok(extras) = world.ecs.get::<&ExtraWeapons>(entity) {
                for (index, weapon) in extras.0.iter().enumerate() {
                    if weapon.ticks_until_ready > 0 {
                        self.last_unloaded.insert((id.0, index as u16 + 1), tick);
                    }
                }
            }
        }
        if !tick.is_multiple_of(WEAPON_LOOK_EVERY) {
            return;
        }
        let targets = sure_targets(world);
        let mut alive: Vec<WeaponKey> = Vec::new();
        for &(id, entity) in &world.units {
            for (key, weapon) in shooter_weapons(world, id, entity) {
                alive.push(key);
                let first_loaded = self.last_unloaded.get(&key).map_or(0, |&last| last + 1);
                // A weapon reloading is firing: no need to look for its targets, the costly part
                // with the ground's say over each shot. What it was seeing is kept, and counts
                // only from when it is loaded again.
                if first_loaded > tick {
                    continue;
                }
                let target = nearest_sure_target(&world.terrain, &targets[weapon.enemy.index()], &weapon);
                let Some((target_id, target_key)) = target else {
                    self.target_since.remove(&key);
                    continue;
                };
                let since = *self.target_since.entry(key).or_insert(tick);
                let held = tick.saturating_sub(since.max(first_loaded));
                if held >= self.idle_limit() {
                    let blueprint = world.blueprints.get(weapon.blueprint);
                    let which = if key.1 == 0 { "main weapon".to_string() } else { format!("extra weapon {}", key.1 - 1) };
                    found.push((
                        Rule::WeaponIdle,
                        Some(id),
                        format!("{}'s {which} has been loaded for {} s with enemy {} {} in reach", blueprint.key, held / 10, target_id.0, world.blueprints.get(target_key).key),
                    ));
                }
            }
        }
        alive.sort_unstable();
        self.target_since.retain(|key, _| alive.binary_search(key).is_ok());
        self.last_unloaded.retain(|key, _| alive.binary_search(key).is_ok() || key.1 > 0 || world.units.binary_search_by_key(&SimId(key.0), |unit| unit.0).is_ok());
    }
}

const fn kind(structure: bool) -> &'static str {
    if structure { "structure" } else { "unit" }
}

fn check_economy(world: &SimWorld, found: &mut Vec<(Rule, Option<SimId>, String)>) {
    for (player, economy) in world.economies.iter().enumerate() {
        for (what, amount, capacity) in [("mass", economy.mass, economy.mass_capacity), ("energy", economy.energy, economy.energy_capacity)] {
            if amount < Res::ZERO || amount > capacity {
                found.push((Rule::Economy, None, format!("player {player} has {amount} {what} of {capacity} storage")));
            }
        }
        if economy.satisfaction < Res::ZERO || economy.satisfaction > Res::ONE {
            found.push((Rule::Economy, None, format!("player {player}'s demand is met {}", economy.satisfaction)));
        }
    }
}

fn check_commanders(world: &SimWorld, found: &mut Vec<(Rule, Option<SimId>, String)>) {
    for (player, commander) in world.commanders.iter().enumerate() {
        let out = world.eliminated.get(player).copied().unwrap_or(false);
        let Some(id) = *commander else { continue };
        if out {
            continue;
        }
        let entity = world.unit_entity(id).or_else(|| world.carried.iter().find(|carried| carried.0 == id).map(|carried| carried.1));
        let Some(entity) = entity else {
            found.push((Rule::Commanders, Some(id), format!("player {player} is in the match, but their commander {} is gone", id.0)));
            continue;
        };
        let ok = world.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| world.blueprints.get(unit.0).is_commander()) && world.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| usize::from(stats.owner.0) == player);
        if !ok {
            found.push((Rule::Commanders, Some(id), format!("player {player}'s commander {} is not a commander of theirs", id.0)));
        }
    }
}

/// An enemy any weapon of the right kind can certainly hit: in plain sight, finished, and not
/// under the water. Raw `Fp` bits.
#[derive(Copy, Clone)]
struct SureTarget {
    x: i64,
    y: i64,
    z: i64,
    id: SimId,
    blueprint: BlueprintId,
    /// What can hit it.
    air: bool,
    naval: bool,
}

/// By team: the units of that team that the other team sees and could certainly hit, sorted by x.
fn sure_targets(world: &SimWorld) -> [Vec<SureTarget>; 2] {
    let mut targets: [Vec<SureTarget>; 2] = [Vec::new(), Vec::new()];
    let fog = world.config.fog_of_war;
    for &(id, entity) in &world.units {
        let (Ok(stats), Ok(unit), Ok(position)) = (world.ecs.get::<&UnitStats>(entity), world.ecs.get::<&Blueprinted>(entity), world.ecs.get::<&Position>(entity)) else { continue };
        if world.ecs.get::<&Construction>(entity).is_ok() {
            continue;
        }
        if world.ecs.get::<&Intel>(entity).is_ok_and(|intel| intel.cloaked || intel.cloak_on) {
            continue;
        }
        let blueprint = world.blueprints.get(unit.0);
        let at = position.0.xy();
        let (air, naval) = match blueprint.move_class() {
            MoveClass::Air => {
                // In the air, anti-air hits it; landed, what hits ground units does, as the
                // simulation has it (`Flight::airborne`). One still climbing or coming down is
                // left out, and one on a pad or over the water.
                let Ok(flight) = world.ecs.get::<&Flight>(entity) else { continue };
                if flight.docked || world.terrain.under_water(at) {
                    continue;
                }
                if flight.airborne() && flight.altitude >= flight.cruising_height() {
                    (true, false)
                } else if flight.altitude == Fp::ZERO {
                    (false, false)
                } else {
                    continue;
                }
            }
            MoveClass::Land | MoveClass::Hover => {
                if world.terrain.under_water(at) && blueprint.move_class() == MoveClass::Land {
                    continue;
                }
                (false, false)
            }
            MoveClass::Naval => (false, true),
            // Under the water, only torpedoes reach it, and only once it is found.
            MoveClass::Submarine | MoveClass::Seabed => continue,
        };
        let enemy = stats.team.enemy();
        if fog && !world.visibility.is_visible(enemy, at.x.to_bits(), at.y.to_bits()) {
            continue;
        }
        targets[stats.team.index()].push(SureTarget {
            x: i64::from(at.x.to_bits()),
            y: i64::from(at.y.to_bits()),
            z: i64::from(position.0.z.to_bits()),
            id,
            blueprint: unit.0,
            air,
            naval,
        });
    }
    for list in &mut targets {
        list.sort_by_key(|target| (target.x, target.id.0));
    }
    targets
}

/// A weapon the idle check watches, and what it can certainly hit.
struct Watched {
    blueprint: BlueprintId,
    enemy: Team,
    x: i64,
    y: i64,
    z: i64,
    /// Three quarters of its reach, in raw bits: well inside it, past any doubt over where
    /// exactly reach is measured from.
    reach: i64,
    hits_ground: bool,
    hits_air: bool,
    /// Torpedoes: only ships on the water, of what the check counts.
    torpedo: bool,
    /// Where its shots leave from, raw bits up, and how fast they fly, to see that the ground
    /// lets a shot through (`combat::shot_is_clear`), as the simulation does before it fires. A
    /// lobbed shell clears the ground anyway.
    muzzle: i64,
    speed: Fp,
    lobbed: bool,
}

/// The weapons of a unit the idle check watches: those that pick their own targets and fire
/// whenever they can. Not aircraft (nose guns and bombing runs), artillery (a reach it cannot
/// fire inside, setting up, and energy for each shot), missiles fired on order, broadside guns
/// (they fire with the main weapon), and not a unit that cannot fire at all just now.
fn shooter_weapons(world: &SimWorld, id: SimId, entity: hecs::Entity) -> Vec<(WeaponKey, Watched)> {
    let mut out = Vec::new();
    let (Ok(stats), Ok(unit), Ok(position)) = (world.ecs.get::<&UnitStats>(entity), world.ecs.get::<&Blueprinted>(entity), world.ecs.get::<&Position>(entity)) else { return out };
    let blueprint = world.blueprints.get(unit.0);
    if blueprint.is_air() || world.ecs.get::<&Artillery>(entity).is_ok() || world.ecs.get::<&Construction>(entity).is_ok() {
        return out;
    }
    if world.disabled.binary_search_by_key(&id, |unit| unit.0).is_ok() {
        return out;
    }
    // A Discharge order holds the main gun until the Discharge fires, by design (world.rs,
    // `gun_free`), even with too little energy stored for it to fire at all. Whether that should
    // give way to the never-idle rule is the design owner's call (asked 2026-12-09); until then
    // the check leaves a commander with a Discharge order alone.
    if world.ecs.get::<&DischargeOrder>(entity).is_ok() {
        return out;
    }
    // Under the water a submarine fires only torpedoes, which the check does not follow there.
    if matches!(stats.move_class, MoveClass::Submarine | MoveClass::Seabed) && world.terrain.under_water(position.0.xy()) {
        return out;
    }
    let muzzle = i64::from(position.0.z.to_bits()) + i64::from(stats.radius.to_bits());
    let base = |reach: Fp, targets: Targets, speed: Fp, lobbed: bool| Watched {
        muzzle,
        speed,
        lobbed,
        blueprint: unit.0,
        enemy: stats.team.enemy(),
        x: i64::from(position.0.x.to_bits()),
        y: i64::from(position.0.y.to_bits()),
        z: i64::from(position.0.z.to_bits()),
        reach: i64::from(reach.to_bits()) * 3 / 4,
        hits_ground: matches!(targets, Targets::Ground | Targets::Both),
        hits_air: matches!(targets, Targets::Air | Targets::Both),
        torpedo: matches!(targets, Targets::Naval),
    };
    if let (Ok(combat), Some(def)) = (world.ecs.get::<&Combat>(entity), blueprint.weapon) {
        let fires_itself = matches!(def.kind, WeaponKind::Shell) || def.automatic || def.homing;
        let ordered_missile = matches!(def.kind, WeaponKind::TacticalMissile | WeaponKind::StrategicMissile) && !def.automatic;
        if combat.enabled && combat.range > Fp::ZERO && fires_itself && !ordered_missile && !def.artillery && !combat.line_blocked && def.stun_ticks == 0 && def.crush_ticks == 0 {
            let targets = if world.ecs.get::<&Torpedo>(entity).is_ok() { Targets::Naval } else { def.targets };
            out.push(((id.0, 0), base(combat.range, targets, combat.projectile_speed, def.lobbed)));
        }
    }
    if let Ok(extras) = world.ecs.get::<&ExtraWeapons>(entity) {
        for (index, weapon) in extras.0.iter().enumerate() {
            if weapon.broadside || weapon.missile_height.is_some() || weapon.salvo.is_some() || weapon.stun_ticks > 0 || weapon.range == Fp::ZERO {
                continue;
            }
            let targets = match (weapon.torpedo, weapon.hits_ground, weapon.hits_air) {
                (true, _, _) => Targets::Naval,
                (false, true, true) => Targets::Both,
                (false, true, false) => Targets::Ground,
                (false, false, true) => Targets::Air,
                (false, false, false) => continue,
            };
            out.push(((id.0, index as u16 + 1), base(weapon.range, targets, weapon.projectile_speed, weapon.lobbed)));
        }
    }
    out
}

/// The nearest enemy the weapon can certainly hit within three quarters of its reach, with the
/// ground clear between them for a gun's shell (ships below a cliff cannot shell what is on top).
fn nearest_sure_target(terrain: &crate::sim::terrain::Terrain, targets: &[SureTarget], weapon: &Watched) -> Option<(SimId, BlueprintId)> {
    let start = targets.partition_point(|target| target.x < weapon.x - weapon.reach);
    let mut found: Vec<(i64, &SureTarget)> = Vec::new();
    for target in &targets[start..] {
        if target.x > weapon.x + weapon.reach {
            break;
        }
        let hits = if weapon.torpedo { target.naval } else if target.air { weapon.hits_air } else { weapon.hits_ground };
        if !hits {
            continue;
        }
        let (dx, dy) = (target.x - weapon.x, target.y - weapon.y);
        let dz = if target.air { target.z - weapon.z } else { 0 };
        let distance = dx * dx + dy * dy + dz * dz;
        if distance <= weapon.reach * weapon.reach {
            found.push((distance, target));
        }
    }
    found.sort_by_key(|&(distance, target)| (distance, target.id.0));
    let raw = |x: i64, y: i64, z: i64| Vec3Fp::new(Fp::from_bits(x as i32), Fp::from_bits(y as i32), Fp::from_bits(z as i32));
    found
        .into_iter()
        .find(|&(_, target)| {
            target.air || weapon.torpedo || weapon.lobbed || crate::sim::combat::shot_is_clear(terrain, raw(weapon.x, weapon.y, weapon.muzzle), raw(target.x, target.y, target.z), weapon.speed)
        })
        .map(|(_, target)| (target.id, target.blueprint))
}

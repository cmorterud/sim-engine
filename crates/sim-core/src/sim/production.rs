//! The flow economy, construction, factories, reclaim, and adjacency
//! (GAME_SPECIFICATION.md §3-6). Everything here runs once per tick in `SimId` order.

use std::collections::BTreeMap;
use std::hash::Hasher;

use super::blueprints::{BlueprintId, Res, Targets, UnitClass, WeaponKind, ADJACENCY_SCALE, TICKS_PER_SECOND};
use super::commands::SimCommand;
use super::components::{PlayerId, 
    Adjacency, AntiAir, BeingCaptured, BombBay, Flight, Blueprinted, BuildTask, Builder, FinishJob, Intel, Launcher, Upgrading, MissileDefense, MissileQueue, DischargeOrder, DischargeWeapon, Paused, Shield, Turning, Turret, Veterancy, Combat, Construction, Factory, Footprint, Health, Order, OrderKind, OrderQueue, Patrol,
    Position, SimId, Team, UnitStats, Wreck, WreckKind,
};
use super::config::{
    PATROL_SEARCH_INTERVAL, PATROL_SEARCH_RADIUS_UNITS, RECLAIM_ENERGY_PER_POWER, RECLAIM_MASS_PER_POWER, ROCK_MASS_PER_RADIUS, TERRAIN_CELL_UNITS, TREE_ENERGY, TREE_MASS, TREE_RADIUS_UNITS,
};
use super::spatial::{GridEntry, Layer};
use super::world::{BuildQueueView, EconomyView, OrderStopView, PlanStep, UnitRatesView, PlanStepKind, SimWorld, UnitPlanView, UnitSpawn, UnitSpendingView, WorkLinkView};
use crate::math::fp::{cos_sin_tenths_of_degree, fp_int, wide_mul, Fp, FpWide, Vec2Fp};

/// A new site starts with this share of its health, so that it exists to be shot at.
const SITE_STARTING_HEALTH_PERMILLE: i32 = 10;
/// How long an engineer's arms take to reach out from stowed into their build pose, in ticks:
/// half a second, long enough to be seen. It starts work only once they are out, and they fold
/// back as it drives off, so it pays this again only after moving, not between jobs in reach.
pub const ENGINEER_ARM_TICKS: u8 = 5;

/// One team's resources. Everything is per tick, except for stored amounts and capacities.
#[derive(Copy, Clone, Debug, Default)]
pub struct Economy {
    pub mass: Res,
    pub energy: Res,
    pub mass_capacity: Res,
    pub energy_capacity: Res,
    /// Storage that comes with the scenario rather than from any structure.
    pub base_mass_capacity: Res,
    pub base_energy_capacity: Res,
    /// Production from finished structures and commanders, updated when they change.
    pub mass_income: Res,
    pub energy_income: Res,
    /// This tick's mass and energy from reclaim.
    pub mass_reclaimed: Res,
    pub energy_reclaimed: Res,
    pub mass_demand: Res,
    pub energy_demand: Res,
    /// The share of demand that was met, from 0 to 1.
    pub satisfaction: Res,
    /// Mass extractors' share of `mass_income`, and the energy they need to make it, per tick.
    pub extractor_income: Res,
    pub extractor_upkeep: Res,
    /// The share of that energy paid this tick, from 0 to 1. Extractors make that share of
    /// their mass, so an energy stall slows them all alike.
    pub extractor_efficiency: Res,
    /// Everything reclaimed so far, for the economy panel. Nothing in the simulation reads it,
    /// so it is left out of the state hash.
    pub mass_reclaimed_total: Res,
    pub energy_reclaimed_total: Res,
}

impl Economy {
    pub fn hash_state(&self, hasher: &mut impl Hasher) {
        for value in [
            self.mass,
            self.energy,
            self.mass_capacity,
            self.energy_capacity,
            self.base_mass_capacity,
            self.base_energy_capacity,
            self.mass_income,
            self.energy_income,
            self.mass_reclaimed,
            self.energy_reclaimed,
            self.mass_demand,
            self.energy_demand,
            self.satisfaction,
            self.extractor_income,
            self.extractor_upkeep,
            self.extractor_efficiency,
        ] {
            hasher.write(&value.to_bits().to_le_bytes());
        }
    }

    /// The mass the extractors are not making this tick for want of energy.
    pub fn extractor_shortfall(&self) -> Res {
        self.extractor_income - self.extractor_income * self.extractor_efficiency
    }

    pub fn view(&self) -> EconomyView {
        let per_second = |value: Res| (value * TICKS_PER_SECOND).to_num::<i64>();
        EconomyView {
            mass: self.mass.to_num(),
            energy: self.energy.to_num(),
            mass_capacity: self.mass_capacity.to_num(),
            energy_capacity: self.energy_capacity.to_num(),
            mass_income: per_second(self.mass_income - self.extractor_shortfall() + self.mass_reclaimed),
            energy_income: per_second(self.energy_income + self.energy_reclaimed),
            mass_demand: per_second(self.mass_demand),
            energy_demand: per_second(self.energy_demand),
            satisfaction_permille: (self.satisfaction.to_bits() * 1000 / Res::ONE.to_bits()).clamp(0, 1000) as u16,
            mass_reclaim: per_second(self.mass_reclaimed),
            energy_reclaim: per_second(self.energy_reclaimed),
            mass_reclaimed: self.mass_reclaimed_total.to_num(),
            energy_reclaimed: self.energy_reclaimed_total.to_num(),
        }
    }
}

/// A builder that worked on something this tick.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct WorkLink {
    pub builder: SimId,
    pub target: SimId,
    pub reclaim: bool,
}

/// What a unit of build power is being spent on.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum WorkKind {
    Construct,
    FactoryItem,
    Repair,
    Upgrade,
    Enhance,
    Capture,
    /// A missile on a silo's missile queue.
    Missile,
}

/// The result of looking at a builder's first task.
enum TaskStep {
    Done,
    Work { target: SimId, kind: WorkKind },
    Reclaim { target: SimId, entity: hecs::Entity },
    MoveTo(Vec2Fp),
    Wait,
}

/// One item's cost per tick at full speed.
struct WorkItem {
    target: SimId,
    entity: hecs::Entity,
    kind: WorkKind,
    /// The player who pays for it: whose site, factory, or commander it is, or for a capture,
    /// the capturing side's first player.
    owner: PlayerId,
    /// The share of the job finished per tick at full speed.
    step: Res,
    mass: Res,
    energy: Res,
}

fn fp_to_res(value: Fp) -> Res {
    Res::from_bits(i64::from(value.to_bits()) << 12)
}

/// A factory's exits, best first: its two open ends, east and west, the one facing `toward`
/// first, then its closed sides, for when both ends are blocked. When two face it equally,
/// the one clockwise of it wins. Both measures turn with the map, so a factory on a mirrored
/// map picks the mirrored exit.
fn exit_order(center: Vec2Fp, toward: Vec2Fp) -> [(i32, i32); 4] {
    let (dx, dy) = (toward.x - center.x, toward.y - center.y);
    let mut exits = [(0, -1), (1, 0), (0, 1), (-1, 0)];
    // With unit sides, the dot and cross products need no multiplication.
    let pick = |x: i32, y: i32, along_x: Fp, along_y: Fp| match (x, y) {
        (1, _) => along_x,
        (-1, _) => -along_x,
        (_, 1) => along_y,
        _ => -along_y,
    };
    exits.sort_by_key(|&(x, y)| (x == 0, std::cmp::Reverse(pick(x, y, dx, dy)), std::cmp::Reverse(pick(x, y, dy, -dx))));
    exits
}

/// Which way a unit stands in its factory's bay while it is built, and drives or flies out:
/// along the bay, the way that leaves it least to turn to face `toward`. A land factory's bay
/// is open east and west, a dock's slip north and south, and an air factory's pad all round.
/// Ties go to the way to the right of `toward`, so that a side turned half about the map
/// picks the turned way.
pub(super) fn bay_heading(on_water: bool, flies: bool, center: Vec2Fp, toward: Vec2Fp) -> (i32, i32) {
    let (dx, dy) = (toward.x - center.x, toward.y - center.y);
    let ways: &[(i32, i32)] = if flies {
        &[(1, 0), (0, 1), (-1, 0), (0, -1)]
    } else if on_water {
        &[(0, 1), (0, -1)]
    } else {
        &[(1, 0), (-1, 0)]
    };
    // With unit sides, the dot and cross products need no multiplication.
    let along = |(x, y): (i32, i32), ax: Fp, ay: Fp| ax * x + ay * y;
    *ways
        .iter()
        .max_by_key(|&&way| (along(way, dx, dy), along(way, dy, -dx)))
        .expect("every bay has a way out")
}

/// The ways out of a bay after `heading`, best first: the other ways along the bay, then the
/// sides, for when the way ahead is blocked.
fn exits_after(heading: (i32, i32), center: Vec2Fp, toward: Vec2Fp) -> Vec<(i32, i32)> {
    let mut exits = vec![heading];
    exits.extend(exit_order(center, toward).into_iter().filter(|&way| way != heading));
    exits
}

/// The most rings of builders round a structure; any more wait their turn.
const POST_RINGS: u32 = 12;

/// The structure a builder's task has it stand by and work on, which it takes a post round
/// (`SimWorld::claim_post`).
fn post_target(task: BuildTask) -> Option<SimId> {
    match task {
        BuildTask::Assist { target } | BuildTask::Repair { target } | BuildTask::Finish { target, .. } => Some(target),
        // A capture closes in on the enemy by the shortest way.
        BuildTask::Capture { .. } | BuildTask::Build { .. } | BuildTask::Reclaim { .. } | BuildTask::Walk { .. } => None,
    }
}

pub(super) fn cell_center(cell_x: u32, cell_y: u32, size: u32) -> Vec2Fp {
    let half_cells = |cell: u32| fp_int(cell as i32 * TERRAIN_CELL_UNITS) + fp_int(size as i32 * TERRAIN_CELL_UNITS) / 2;
    Vec2Fp::new(half_cells(cell_x), half_cells(cell_y))
}

impl SimWorld {
    fn cell_index(&self, cell_x: u32, cell_y: u32) -> u32 {
        cell_y * self.terrain.cells_per_side() as u32 + cell_x
    }

    /// What spawning a blueprint for a team's first player makes.
    pub fn blueprint_spawn(&self, blueprint: BlueprintId, team: Team, position: Vec2Fp) -> UnitSpawn {
        self.blueprint_spawn_for(blueprint, self.first_player(team), position)
    }

    /// What spawning a blueprint for a player makes.
    pub fn blueprint_spawn_for(&self, blueprint: BlueprintId, owner: PlayerId, position: Vec2Fp) -> UnitSpawn {
        let unit = self.blueprints.get(blueprint);
        let weapon = unit.weapon;
        UnitSpawn {
            position,
            team: self.players[owner.index()],
            owner,
            max_speed: unit.speed,
            radius: unit.radius,
            health: unit.health,
            range: weapon.map_or(Fp::ZERO, |weapon| weapon.range),
            reload_ticks: weapon.map_or(0, |weapon| weapon.reload_ticks),
            projectile_speed: weapon.map_or(Fp::ZERO, |weapon| weapon.projectile_speed),
            projectile_damage: weapon.map_or(Fp::ZERO, |weapon| weapon.damage),
            projectile_splash: weapon.map_or(Fp::ZERO, |weapon| weapon.splash_radius),
            is_structure: unit.is_structure(),
            vision: unit.vision,
        }
    }

    /// The player a unit belongs to.
    pub(super) fn owner_of(&self, entity: hecs::Entity) -> PlayerId {
        self.ecs.get::<&UnitStats>(entity).expect("units have stats").owner
    }

    /// Spawns a finished mobile unit, for its team's first player.
    pub fn spawn_mobile(&mut self, blueprint: BlueprintId, team: Team, position: Vec2Fp) -> SimId {
        self.spawn_mobile_for(blueprint, self.first_player(team), position)
    }

    /// Spawns a finished mobile unit for a player.
    pub fn spawn_mobile_for(&mut self, blueprint: BlueprintId, owner: PlayerId, position: Vec2Fp) -> SimId {
        self.spawn_mobile_inner(blueprint, owner, position, false)
    }

    /// `in_bay`: spawned in a factory's bay, where it could not otherwise be, to drive out.
    fn spawn_mobile_inner(&mut self, blueprint: BlueprintId, owner: PlayerId, position: Vec2Fp, in_bay: bool) -> SimId {
        // Each faction fields its own copy of a unit its tempo applies to (`data/factions.toml`).
        let blueprint = self.blueprints.variant(blueprint, self.faction_of(owner));
        let spawn = self.blueprint_spawn_for(blueprint, owner, position);
        let move_class = self.blueprints.get(blueprint).move_class();
        let id = if in_bay { self.spawn_unit_anywhere(spawn, move_class) } else { self.spawn_unit_as(spawn, move_class) };
        let entity = self.find_unit(id).expect("just spawned").1;
        match move_class {
            super::components::MoveClass::Submarine => self.submarines.push((id, entity)),
            super::components::MoveClass::Seabed => self.seabed_walkers.push((id, entity)),
            _ => {}
        }
        self.attach_blueprint_parts(id, entity, blueprint);
        if self.blueprints.get(blueprint).is_commander() {
            self.commanders[owner.index()] = Some(id);
        }
        self.economy_dirty = true;
        id
    }

    /// Sets both teams' starting resources, once their commanders exist.
    pub fn start_economy(&mut self, mass: i64, energy: i64) {
        self.recompute_economy();
        for economy in &mut self.economies {
            economy.mass = Res::from_num(mass).min(economy.mass_capacity);
            economy.energy = Res::from_num(energy).min(economy.energy_capacity);
        }
    }

    /// Whether a structure could start at a cell right now.
    pub fn can_place(&self, blueprint: BlueprintId, cell_x: u32, cell_y: u32) -> bool {
        let unit = self.blueprints.get(blueprint);
        let size = u32::from(unit.footprint);
        if size == 0 {
            return false;
        }
        if unit.requires_deposit && !self.deposits.contains(&(cell_x, cell_y)) {
            return false;
        }
        if unit.requires_vent && !self.vents.contains(&(cell_x + size / 2, cell_y + size / 2)) {
            return false;
        }
        for y in cell_y..cell_y + size {
            for x in cell_x..cell_x + size {
                // A structure on the water needs deep water under all of it, and one on land, land.
                let open = if unit.on_water { self.terrain.cell_is_navigable(x, y) } else { self.terrain.cell_is_open(x, y) };
                if !open {
                    return false;
                }
                // Deposits are saved for extractors, and vents for geothermal plants.
                if !unit.requires_deposit && self.deposits.contains(&(x, y)) {
                    return false;
                }
                if !unit.requires_vent && self.vents.contains(&(x, y)) {
                    return false;
                }
            }
        }
        true
    }

    /// Adds a tree or a rock to the map. A tree is always the same size, and a rock holds
    /// mass in proportion to its radius.
    pub fn spawn_scenery(&mut self, kind: WreckKind, position: Vec2Fp, rock_radius: Fp) -> SimId {
        let (mass, energy, radius) = match kind {
            WreckKind::Tree => (Res::from_num(TREE_MASS), Res::from_num(TREE_ENERGY), fp_int(TREE_RADIUS_UNITS)),
            WreckKind::Rock => (fp_to_res(rock_radius) * ROCK_MASS_PER_RADIUS, Res::ZERO, rock_radius),
            WreckKind::Debris => panic!("debris comes from destroyed units"),
        };
        let id = self.next_id();
        let entity = self.ecs.spawn((id, Wreck { mass, energy, position, radius, kind, health: Fp::ZERO }));
        self.wrecks.push((id, entity));
        id
    }

    /// Trees and rocks on a new structure's ground are cleared, and the team gets what they
    /// held, as though its builder had reclaimed them first. Debris stays where it is.
    fn clear_scenery(&mut self, owner: PlayerId, cell_x: u32, cell_y: u32, size: u32) {
        let low = cell_center(cell_x, cell_y, 1) - Vec2Fp::new(fp_int(TERRAIN_CELL_UNITS / 2), fp_int(TERRAIN_CELL_UNITS / 2));
        let high = low + Vec2Fp::new(fp_int(TERRAIN_CELL_UNITS * size as i32), fp_int(TERRAIN_CELL_UNITS * size as i32));
        let mut cleared = Vec::new();
        for &(id, entity) in &self.wrecks {
            let wreck = *self.ecs.get::<&Wreck>(entity).expect("wreck list only holds wrecks");
            let inside = |value: Fp, low: Fp, high: Fp| value + wreck.radius > low && value - wreck.radius < high;
            if wreck.kind.is_scenery() && inside(wreck.position.x, low.x, high.x) && inside(wreck.position.y, low.y, high.y) {
                cleared.push((id, entity, wreck));
            }
        }
        let economy = &mut self.economies[owner.index()];
        for &(_, _, wreck) in &cleared {
            economy.mass = (economy.mass + wreck.mass).min(economy.mass_capacity);
            economy.energy = (economy.energy + wreck.energy).min(economy.energy_capacity);
        }
        for (id, entity, _) in cleared {
            self.ecs.despawn(entity).expect("wreck list only holds live wrecks");
            self.wrecks.retain(|wreck| wreck.0 != id);
        }
    }

    /// Starts a structure at a cell. It occupies the ground right away.
    pub fn spawn_site(&mut self, blueprint: BlueprintId, team: Team, cell_x: u32, cell_y: u32) -> Option<SimId> {
        self.place_structure(blueprint, self.first_player(team), cell_x, cell_y, false)
    }

    /// Starts a structure at a cell for a player.
    pub fn spawn_site_for(&mut self, blueprint: BlueprintId, owner: PlayerId, cell_x: u32, cell_y: u32) -> Option<SimId> {
        self.place_structure(blueprint, owner, cell_x, cell_y, false)
    }

    /// Places a finished structure, for scenarios and tests.
    pub fn spawn_finished_structure(&mut self, blueprint: BlueprintId, team: Team, cell_x: u32, cell_y: u32) -> Option<SimId> {
        self.place_structure(blueprint, self.first_player(team), cell_x, cell_y, true)
    }

    /// Places a finished structure for a player, for scenarios and tests.
    pub fn spawn_finished_structure_for(&mut self, blueprint: BlueprintId, owner: PlayerId, cell_x: u32, cell_y: u32) -> Option<SimId> {
        self.place_structure(blueprint, owner, cell_x, cell_y, true)
    }

    fn place_structure(&mut self, blueprint: BlueprintId, owner: PlayerId, cell_x: u32, cell_y: u32, finished: bool) -> Option<SimId> {
        if !self.can_place(blueprint, cell_x, cell_y) {
            return None;
        }
        let size = u32::from(self.blueprints.get(blueprint).footprint);
        self.clear_scenery(owner, cell_x, cell_y, size);
        let center = cell_center(cell_x, cell_y, size);
        let spawn = self.blueprint_spawn_for(blueprint, owner, center);
        // A structure on the water floats on it, as ships do.
        let class = if self.blueprints.get(blueprint).on_water { super::components::MoveClass::Naval } else { super::components::MoveClass::Land };
        let id = self.spawn_unit_as(spawn, class);
        let entity = self.find_unit(id).expect("just spawned").1;
        self.attach_blueprint_parts(id, entity, blueprint);
        self.ecs
            .insert(entity, (Footprint { cell_x, cell_y, size }, Adjacency::default()))
            .expect("entity was just spawned");
        self.structures.push((id, entity));
        self.terrain.set_structure_cells(cell_x, cell_y, size, true);
        self.flow_field.invalidate_cells(cell_x, cell_y, size);
        self.move_units_off(cell_x, cell_y, size);
        for y in cell_y..cell_y + size {
            for x in cell_x..cell_x + size {
                let cell = self.cell_index(x, y);
                self.occupancy.insert(cell, id);
            }
        }
        if finished {
            self.economy_dirty = true;
        } else {
            let mut health = self.ecs.get::<&mut Health>(entity).expect("units have health");
            health.current = (health.max * SITE_STARTING_HEALTH_PERMILLE / 1000).max(Fp::ONE);
            drop(health);
            self.ecs.get::<&mut Combat>(entity).expect("units have combat").enabled = false;
            self.ecs.insert_one(entity, Construction { progress: Res::ZERO }).expect("entity was just spawned");
        }
        Some(id)
    }

    /// Moves every unit standing on a structure's new footprint off it, to the nearest open ground
    /// beside it. One left there was walled in: an engineer coming out of a factory, onto the spot
    /// where the commander began a generator, could not take a step, and its order to the rally
    /// point was given up as unreachable.
    ///
    /// A unit exactly on the footprint's edge is beside it, not on it, whichever edge: counted
    /// as on it along the low edges and beside it along the high ones, an engineer waiting at
    /// its factory's exit, on a line between cells, was moved for one side of a mirrored map and
    /// left for the other. And a unit as near one side as another goes out toward the middle of
    /// the map, which turns with the map as the sides do.
    fn move_units_off(&mut self, cell_x: u32, cell_y: u32, size: u32) {
        let cell = fp_int(TERRAIN_CELL_UNITS);
        let (min_x, min_y) = (cell * cell_x as i32, cell * cell_y as i32);
        let (max_x, max_y) = (min_x + cell * size as i32, min_y + cell * size as i32);
        let inside = |at: Vec2Fp| at.x > min_x && at.x < max_x && at.y > min_y && at.y < max_y;
        let middle = fp_int(self.terrain.map_units() / 2);
        let trapped: Vec<(SimId, hecs::Entity)> = self
            .units
            .iter()
            .copied()
            .filter(|&(_, entity)| {
                let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
                !stats.is_structure && stats.move_class != super::components::MoveClass::Air && inside(self.ecs.get::<&Position>(entity).expect("units have positions").0.xy())
            })
            .collect();
        for (_, entity) in trapped {
            let (class, radius) = {
                let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
                (stats.move_class, stats.radius)
            };
            let here = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
            let clear = radius + fp_int(2);
            // Out the nearest side, then the others; of two as near, the one toward the middle
            // of the map. Each with how far it is, and how far toward the middle it leads.
            let mut ways = [
                (here.x - min_x, here.x - middle, Vec2Fp::new(min_x - clear, here.y)),
                (max_x - here.x, middle - here.x, Vec2Fp::new(max_x + clear, here.y)),
                (here.y - min_y, here.y - middle, Vec2Fp::new(here.x, min_y - clear)),
                (max_y - here.y, middle - here.y, Vec2Fp::new(here.x, max_y + clear)),
            ];
            ways.sort_by_key(|way| (way.0, std::cmp::Reverse(way.1)));
            let spot = ways
                .iter()
                .map(|way| way.2)
                .find(|&spot| self.terrain.in_bounds(spot) && self.terrain.passable_for(class, spot))
                .or_else(|| super::flowfield::nearest_passable_cell_for(&self.terrain, class, here).map(|(x, y)| cell_center(x as u32, y as u32, 1)));
            let Some(spot) = spot else { continue };
            let height = self.ecs.get::<&Position>(entity).expect("units have positions").0.z;
            self.ecs.get::<&mut Position>(entity).expect("units have positions").0 = crate::math::fp::Vec3Fp::new(spot.x, spot.y, height);
            if let Ok(mut leaving) = self.ecs.get::<&mut super::components::LeavingFactory>(entity) {
                if inside(leaving.exit) {
                    leaving.exit = spot;
                }
            }
        }
    }

    fn attach_blueprint_parts(&mut self, id: SimId, entity: hecs::Entity, blueprint: BlueprintId) {
        let unit = self.blueprints.get(blueprint);
        let (power, range, is_factory) = (unit.build_power, unit.build_range, unit.is_factory());
        self.ecs.insert_one(entity, Blueprinted(blueprint)).expect("entity was just spawned");
        // Each side starts out facing the middle of the map, as it is drawn.
        let half = Fp::from_bits(2_896);
        let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;
        let facing = match team {
            Team::Blue => Vec2Fp::new(half, half),
            Team::Red => Vec2Fp::new(-half, -half),
        };
        if let (Some(rate), false) = (unit.turn_rate, unit.is_structure()) {
            let radius = fp_int(unit.turn_radius as i32);
            self.ecs.insert_one(entity, Turning::new(facing, rate, radius)).expect("entity was just spawned");
        }
        if let Some(discharge) = unit.discharge {
            let weapon = DischargeWeapon { def: discharge, ticks_until_ready: 0 };
            self.ecs.insert_one(entity, weapon).expect("entity was just spawned");
        }
        if let Some(flight) = unit.flight {
            self.ecs.insert_one(entity, Turning::new(facing, flight.turn_rate, Fp::ZERO)).expect("entity was just spawned");
            let airborne = Flight {
                elevation: flight.elevation,
                altitude: flight.elevation,
                speed: unit.speed,
                fuel: flight.fuel_ticks,
                max_fuel: flight.fuel_ticks,
                size: match unit.tier {
                    0 | 1 => 1,
                    2 => 2,
                    _ => 4,
                },
                refit: None,
                docked: false,
                pad: 0,
                waiting_since: u32::MAX,
                hovers: flight.hovers,
                hovering_since: u32::MAX,
                min_speed: flight.min_speed,
                break_off: flight.break_off,
                breaking_off: false,
                breaking_off_ticks: 0,
                turn: Vec2Fp::new(Fp::ONE, Fp::ZERO),
                spot: None,
                move_landing: None,
            };
            self.ecs.insert_one(entity, airborne).expect("entity was just spawned");
            let mut position = self.ecs.get::<&mut Position>(entity).expect("units have positions");
            position.0.z = super::air::flying_height(&self.terrain, position.0.xy(), flight.elevation);
            drop(position);
            self.aircraft.push((id, entity));
        }
        match unit.weapon.map(|weapon| weapon.targets) {
            Some(targets @ (Targets::Air | Targets::Both)) => {
                let weapon = unit.weapon.expect("it has a weapon");
                let anti_air = AntiAir { also_ground: targets == Targets::Both, flak: weapon.kind == WeaponKind::Flak, homing: weapon.homing };
                self.ecs.insert_one(entity, anti_air).expect("entity was just spawned");
            }
            Some(Targets::Naval) => self.ecs.insert_one(entity, super::components::Torpedo).expect("entity was just spawned"),
            Some(Targets::Ground) | None => {}
        }
        if unit.weapon.is_some_and(|weapon| weapon.kind == WeaponKind::Bomb) {
            self.ecs.insert_one(entity, BombBay).expect("entity was just spawned");
        }
        if !unit.extra_weapons.is_empty() {
            let extras = unit
                .extra_weapons
                .iter()
                .map(|weapon| super::components::ExtraWeapon {
                    range: weapon.range,
                    reload_ticks: weapon.reload_ticks,
                    ticks_until_ready: 0,
                    projectile_speed: weapon.projectile_speed,
                    damage: weapon.damage,
                    splash: weapon.splash_radius,
                    hits_air: matches!(weapon.targets, Targets::Air | Targets::Both),
                    hits_ground: matches!(weapon.targets, Targets::Ground | Targets::Both),
                    flak: weapon.kind == WeaponKind::Flak,
                    homing: weapon.homing,
                    torpedo: weapon.targets == Targets::Naval,
                    missile_height: (weapon.kind == WeaponKind::TacticalMissile).then_some(weapon.cruise_height),
                    target: None,
                    turret: weapon.turn_rate.map(|rate| Turret::mounted(facing, rate, weapon.mount, weapon.aft, weapon.laid_for_range())),
                    arc: weapon.arc,
                    spread: weapon.spread,
                    stun_ticks: weapon.stun_ticks,
                    salvo: weapon.salvo.map(super::components::Salvo::new),
                    broadside: weapon.broadside,
                    aimed: false,
                    due: false,
                    lobbed: weapon.lobbed,
                    spreads: unit.tier >= super::world::SPREAD_FIRE_TIER,
                    blocked: super::components::Blocked::NONE,
                })
                .collect();
            self.ecs.insert_one(entity, super::components::ExtraWeapons(extras)).expect("entity was just spawned");
        }
        if let Some(salvo) = unit.weapon.and_then(|weapon| weapon.salvo) {
            self.ecs.insert_one(entity, super::components::Salvo::new(salvo)).expect("entity was just spawned");
        }
        if let Some(weapon) = unit.weapon.filter(|weapon| !weapon.artillery && weapon.spread > Fp::ZERO) {
            self.ecs.insert_one(entity, super::components::Scatter(weapon.spread)).expect("entity was just spawned");
        }
        if let Some(weapon) = unit.weapon.filter(|weapon| weapon.artillery) {
            let artillery = super::components::Artillery { min_range: weapon.min_range, spread: weapon.spread, energy_per_shot: weapon.energy_per_shot, arc_permille: weapon.arc_permille };
            self.ecs.insert_one(entity, artillery).expect("entity was just spawned");
            if weapon.setup_ticks > 0 {
                self.ecs.insert_one(entity, super::components::Setup::packed(weapon.setup_ticks)).expect("entity was just spawned");
            }
        }
        if unit.weapon.is_some_and(|weapon| weapon.lobbed && !weapon.artillery) {
            self.ecs.insert_one(entity, super::components::HighArc).expect("entity was just spawned");
        }
        if let Some(arc) = unit.weapon.and_then(|weapon| weapon.arc) {
            self.ecs.insert_one(entity, super::components::NoseGun(arc)).expect("entity was just spawned");
        }
        if let Some(weapon) = unit.weapon.filter(|weapon| weapon.stun_ticks > 0) {
            self.ecs.insert_one(entity, super::components::StunWeapon(weapon.stun_ticks)).expect("entity was just spawned");
        }
        if let Some(weapon) = unit.weapon.filter(|weapon| weapon.kind == WeaponKind::Tractor) {
            let beam = super::components::TractorBeam { crush_ticks: weapon.crush_ticks.max(1), holding: None };
            self.ecs.insert_one(entity, beam).expect("entity was just spawned");
            self.tractors.push((id, entity));
        }
        if let Some((weapon, rate)) = unit.weapon.and_then(|weapon| Some((weapon, weapon.turn_rate?))) {
            self.ecs.insert_one(entity, Turret::mounted(facing, rate, weapon.mount, weapon.aft, weapon.laid_for_range())).expect("entity was just spawned");
        }
        if let Some(weapon) = unit.weapon.filter(|weapon| matches!(weapon.kind, WeaponKind::TacticalMissile | WeaponKind::StrategicMissile)) {
            let launcher = Launcher {
                strategic: weapon.kind == WeaponKind::StrategicMissile,
                cruise_height: weapon.cruise_height,
                stock: 0,
                inner_radius: weapon.inner_radius,
                inner_damage: weapon.inner_damage,
                automatic: weapon.automatic,
            };
            self.ecs.insert_one(entity, launcher).expect("entity was just spawned");
        }
        if unit.has_intel() {
            // Without upkeep, it works from the start. With upkeep, once it is first paid for.
            let intel = Intel { running: unit.upkeep == Res::ZERO, cloak_on: false, cloaked: false, stealthed: false, jamming: false };
            self.ecs.insert_one(entity, intel).expect("entity was just spawned");
            self.intel.push((id, entity));
        }
        if let Some(def) = unit.missile_defense {
            let defense = MissileDefense { strategic: def.strategic, range: def.range, reload_ticks: def.reload_ticks, mounts: def.mounts, ticks_until_ready: [0; super::components::MAX_DEFENSE_MOUNTS], stock: 0 };
            self.ecs.insert_one(entity, defense).expect("entity was just spawned");
            self.missile_defenses.push((id, entity));
        }
        if let Some(def) = unit.torpedo_defense {
            let defense = super::components::TorpedoDefense { range: def.range, reload_ticks: def.reload_ticks, ticks_until_ready: 0 };
            self.ecs.insert_one(entity, defense).expect("entity was just spawned");
            self.torpedo_defenses.push((id, entity));
        }
        if let Some(def) = unit.shield {
            let shield = Shield {
                radius: def.radius,
                height: def.height,
                health: def.health,
                max_health: def.health,
                regen_per_tick: def.regen_per_tick,
                recharging: 0,
                recharge_ticks: def.recharge_ticks,
                upkeep: def.upkeep,
            };
            self.ecs.insert_one(entity, shield).expect("entity was just spawned");
            self.shields.push((id, entity));
        }
        if unit.airfield.is_some() {
            self.airfields.push((id, entity));
        }
        if unit.transport.is_some() {
            self.ecs.insert_one(entity, super::components::Transport::default()).expect("entity was just spawned");
            self.transports.push((id, entity));
        }
        if is_factory {
            let factory = Factory { power, queue: Vec::new(), repeat: false, progress: Res::ZERO, rally: None, assisting: None };
            self.ecs.insert_one(entity, factory).expect("entity was just spawned");
            self.factories.push((id, entity));
        } else if let Some(missile) = unit.missile() {
            // A silo builds its missiles on a queue of its own, and helps nothing else.
            let queue = MissileQueue { power, missile, ordered: 0, repeat: false, progress: Res::ZERO };
            self.ecs.insert_one(entity, queue).expect("entity was just spawned");
            self.silos.push((id, entity));
        } else if power > Fp::ZERO && (!unit.is_structure() || unit.assists) {
            // A structure's build power only drives its own upgrades, but for an engineering
            // station's, which helps whatever is in reach.
            let arm_ticks = if unit.class == UnitClass::Engineer { ENGINEER_ARM_TICKS } else { 0 };
            self.ecs.insert_one(entity, Builder { power, range, tasks: Vec::new(), arm_ticks, arms: 0, arms_held: false, post: None }).expect("entity was just spawned");
            self.builders.push((id, entity));
        }
    }

    pub(super) fn clear_footprint(&mut self, footprint: Footprint) {
        let Footprint { cell_x, cell_y, size } = footprint;
        self.terrain.set_structure_cells(cell_x, cell_y, size, false);
        self.flow_field.invalidate_cells(cell_x, cell_y, size);
        for y in cell_y..cell_y + size {
            for x in cell_x..cell_x + size {
                let cell = self.cell_index(x, y);
                self.occupancy.remove(&cell);
            }
        }
    }

    pub(super) fn apply_production_command(&mut self, command: &SimCommand) {
        match command {
            SimCommand::Patrol { units, points, queued } => {
                if points.is_empty() {
                    return;
                }
                if !*queued {
                    self.clear_unit_plans(units);
                }
                for &id in units {
                    if self.find_unit(id).is_none() {
                        continue;
                    }
                    let (_, entity) = self.find_unit(id).expect("just checked");
                    // Queued onto a patrol, its points join the loop, as Shift-clicking more patrol
                    // points does: the first point, where the queue ends, is already on it.
                    if *queued {
                        if let Ok(mut patrol) = self.ecs.get::<&mut Patrol>(entity) {
                            patrol.points.extend(points.iter().skip(1).copied());
                            continue;
                        }
                    } else {
                        self.set_order(id, Order::IDLE);
                    }
                    self.ecs.insert_one(entity, Patrol { points: points.clone(), next: 0 }).expect("unit is live");
                    // Keep the list sorted, since it is usually a small, recent change.
                    let at = self.patrols.partition_point(|patrol| patrol.0 < id);
                    self.patrols.insert(at, (id, entity));
                }
            }
            SimCommand::Build { units, blueprint, cell_x, cell_y, queued } => {
                let builders = self.units_that_can_build(units, *blueprint);
                // A commander being fitted with an fabrication pack can already queue what the
                // suite unlocks. That waits behind the suite, so it is queued whatever the order
                // says, and never cancels the suite.
                let after_suite: Vec<SimId> = units
                    .iter()
                    .copied()
                    .filter(|id| {
                        self.find_unit(*id).is_some_and(|(_, entity)| {
                            let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;
                            self.ecs.get::<&Builder>(entity).is_ok() && self.can_build_after_suite(entity, *blueprint) && self.support_allowed(team, *blueprint)
                        })
                    })
                    .collect();
                self.push_task(&after_suite, BuildTask::Build { blueprint: *blueprint, cell_x: *cell_x, cell_y: *cell_y, site: None });
                if !*queued {
                    self.clear_unit_plans(&builders);
                    for &id in &builders {
                        self.set_order(id, Order::IDLE);
                    }
                }
                let task = BuildTask::Build { blueprint: *blueprint, cell_x: *cell_x, cell_y: *cell_y, site: None };
                if *queued {
                    for &id in &builders {
                        self.adopt_current_order(id);
                    }
                }
                self.push_task(&builders, task);
                // The other mobile builders in the selection, which cannot build it, drop what they
                // were doing and help the first that can: told to build something new, a selection
                // builds that, and nothing else goes on being built.
                if !*queued {
                    if let Some(&lead) = builders.first() {
                        let helpers: Vec<SimId> = units
                            .iter()
                            .copied()
                            .filter(|id| !builders.contains(id) && !after_suite.contains(id))
                            .filter(|id| {
                                self.find_unit(*id).is_some_and(|(_, entity)| {
                                    self.ecs.get::<&Builder>(entity).is_ok() && self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| !stats.is_structure)
                                })
                            })
                            .collect();
                        self.replace_tasks(&helpers, BuildTask::Assist { target: lead });
                    }
                }
            }
            SimCommand::MoveBuild { units, task, cell_x, cell_y } => {
                let BuildTask::Build { blueprint, .. } = *task else {
                    return;
                };
                for &id in units {
                    let Some((_, entity)) = self.find_unit(id) else {
                        continue;
                    };
                    let Ok(mut builder) = self.ecs.get::<&mut Builder>(entity) else {
                        continue;
                    };
                    // A site that has been started stays where it is.
                    let at = builder.tasks.iter().position(|other| other.is_same_order(task) && matches!(other, BuildTask::Build { site: None, .. }));
                    let Some(at) = at else {
                        continue;
                    };
                    builder.tasks[at] = BuildTask::Build { blueprint, cell_x: *cell_x, cell_y: *cell_y, site: None };
                    drop(builder);
                    // It may be walking to the old spot.
                    if at == 0 {
                        self.set_order(id, Order::IDLE);
                    }
                }
            }
            SimCommand::QueueTask { units, task } => {
                let builders: Vec<SimId> = units
                    .iter()
                    .copied()
                    .filter(|id| self.find_unit(*id).is_some_and(|(_, entity)| self.ecs.get::<&Builder>(entity).is_ok()))
                    .collect();
                for &id in &builders {
                    let (_, entity) = self.find_unit(id).expect("just checked");
                    self.end_patrol(id, entity);
                    self.adopt_current_order(id);
                }
                self.push_task(&builders, *task);
            }
            SimCommand::Assist { units, target } => {
                self.replace_tasks(units, BuildTask::Assist { target: *target });
                // Factories told to assist another factory take work from its queue.
                if self.factory_entity(*target).is_some() {
                    let team = self.find_unit(*target).and_then(|(_, entity)| self.ecs.get::<&UnitStats>(entity).ok().map(|stats| stats.team));
                    for &id in units.iter().filter(|&&id| id != *target) {
                        let Some(entity) = self.factory_entity(id) else { continue };
                        if self.ecs.get::<&UnitStats>(entity).ok().map(|stats| stats.team) == team {
                            self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories").assisting = Some(*target);
                        }
                    }
                }
            }
            SimCommand::Reclaim { units, target } => self.replace_tasks(units, BuildTask::Reclaim { target: *target }),
            SimCommand::Repair { units, target } => self.replace_tasks(units, BuildTask::Repair { target: *target }),
            SimCommand::Capture { units, target } => self.replace_tasks(units, BuildTask::Capture { target: *target }),
            SimCommand::Finish { units, target } => self.replace_tasks(units, BuildTask::Finish { target: *target, job: FinishJob::Unseen }),
            SimCommand::QueueUnit { factory, blueprint, count } => {
                let Some(entity) = self.factory_entity(*factory) else {
                    return;
                };
                let current = self.ecs.get::<&Blueprinted>(entity).expect("factories have blueprints").0;
                let unit = self.blueprints.get(current);
                let is_upgrade = unit.upgrades_to == Some(*blueprint);
                let mut factory = self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories");
                // Always added at the end, so it can only come out after the upgrade has finished.
                let after_upgrade = unit
                    .upgrades_to
                    .is_some_and(|upgrade| factory.queue.contains(&upgrade) && self.blueprints.get(upgrade).builds.contains(blueprint));
                if unit.builds.contains(blueprint) || is_upgrade || after_upgrade {
                    if is_upgrade {
                        // A factory only upgrades once, however many times it is asked.
                        if !factory.queue.contains(blueprint) {
                            factory.queue.push(*blueprint);
                        }
                    } else {
                        factory.queue.extend(std::iter::repeat_n(*blueprint, (*count).min(100) as usize));
                    }
                }
            }
            SimCommand::ClearQueue { factory } => {
                if let Some(entity) = self.factory_entity(*factory) {
                    let mut factory = self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories");
                    factory.queue.clear();
                    factory.progress = Res::ZERO;
                    factory.assisting = None;
                }
            }
            SimCommand::SetPaused { units, paused } => {
                for &id in units {
                    let Some((_, entity)) = self.find_unit(id) else {
                        continue;
                    };
                    let has_upkeep = self.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| self.blueprints.get(unit.0).upkeep > Res::ZERO);
                    let pausable = self.ecs.get::<&Factory>(entity).is_ok() || self.ecs.get::<&MissileQueue>(entity).is_ok() || self.ecs.get::<&Construction>(entity).is_ok() || self.ecs.get::<&Shield>(entity).is_ok() || has_upkeep;
                    if !pausable {
                        continue;
                    }
                    if *paused {
                        self.ecs.insert_one(entity, Paused).expect("unit is live");
                    } else {
                        let _ = self.ecs.remove_one::<Paused>(entity);
                    }
                    // A paused extractor makes nothing.
                    self.economy_dirty = true;
                }
            }
            SimCommand::CancelTask { units, task } => {
                for &id in units {
                    let Some((_, entity)) = self.find_unit(id) else {
                        continue;
                    };
                    let Ok(mut builder) = self.ecs.get::<&mut Builder>(entity) else {
                        self.cancel_queued_walk(id, entity, task);
                        continue;
                    };
                    let Some(index) = builder.tasks.iter().position(|other| other.is_same_order(task)) else {
                        continue;
                    };
                    let removed = builder.tasks.remove(index);
                    drop(builder);
                    if let BuildTask::Walk { order, started: false } = removed {
                        self.flow_field.release(order.route);
                    }
                    // It may be walking to that order. The next tick starts it on whatever is left.
                    if index == 0 {
                        self.set_order(id, Order::IDLE);
                    }
                }
            }
            SimCommand::RemoveQueued { factory, blueprint } => {
                if let Some(entity) = self.factory_entity(*factory) {
                    let mut factory = self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories");
                    if let Some(index) = factory.queue.iter().rposition(|item| item == blueprint) {
                        factory.queue.remove(index);
                        if index == 0 {
                            factory.progress = Res::ZERO;
                        }
                        // Without its upgrade, a factory cannot build what was waiting for it.
                        if self.blueprints.get(*blueprint).is_factory_upgrade() {
                            let current = self.ecs.get::<&Blueprinted>(entity).expect("factories have blueprints").0;
                            let builds = &self.blueprints.get(current).builds;
                            factory.queue.retain(|item| builds.contains(item));
                        }
                    }
                }
            }
            SimCommand::SetCloak { units, on } => {
                for &id in units {
                    let Some((_, entity)) = self.find_unit(id) else {
                        continue;
                    };
                    if let Ok(mut intel) = self.ecs.get::<&mut Intel>(entity) {
                        intel.cloak_on = *on;
                        intel.cloaked &= *on;
                    }
                }
            }
            SimCommand::SetSurfaced { units, surfaced } => {
                for &id in units {
                    let is_sub = self.find_unit(id).is_some_and(|(_, entity)| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.move_class == super::components::MoveClass::Submarine));
                    if !is_sub {
                        continue;
                    }
                    match (self.surfaced.binary_search(&id), *surfaced) {
                        (Err(at), true) => self.surfaced.insert(at, id),
                        (Ok(at), false) => {
                            self.surfaced.remove(at);
                        }
                        _ => {}
                    }
                    // Up onto the water, or back down below it, at once, as movement would put it.
                    let (_, entity) = self.find_unit(id).expect("just checked");
                    let radius = self.ecs.get::<&UnitStats>(entity).expect("units have stats").radius;
                    let water = self.terrain.water_level();
                    let height = if *surfaced { water + radius } else { water - radius };
                    self.ecs.get::<&mut super::components::Position>(entity).expect("units have positions").0.z = height;
                }
            }
            SimCommand::Upgrade { units } => {
                for &id in units {
                    self.start_upgrade(id);
                }
            }
            SimCommand::CancelUpgrade { units } => {
                for &id in units {
                    let Some((_, entity)) = self.find_unit(id) else {
                        continue;
                    };
                    let structure = self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.is_structure);
                    if structure && self.ecs.remove_one::<Upgrading>(entity).is_ok() {
                        self.upgrading.retain(|unit| unit.0 != id);
                    }
                }
            }
            SimCommand::SetRepeat { factory, repeat } => {
                if let Some(entity) = self.factory_entity(*factory) {
                    self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories").repeat = *repeat;
                }
            }
            SimCommand::BuildMissiles { silos, count } => {
                for &id in silos {
                    if let Some(mut queue) = self.silo_entity(id).and_then(|entity| self.ecs.get::<&mut MissileQueue>(entity).ok()) {
                        queue.ordered = queue.ordered.saturating_add((*count).min(100)).min(100);
                    }
                }
            }
            SimCommand::RemoveMissiles { silos, count } => {
                for &id in silos {
                    if let Some(mut queue) = self.silo_entity(id).and_then(|entity| self.ecs.get::<&mut MissileQueue>(entity).ok()) {
                        queue.ordered = queue.ordered.saturating_sub(*count);
                        // With nothing left to build, the one under way is given up.
                        if !queue.wants() {
                            queue.progress = Res::ZERO;
                        }
                    }
                }
            }
            SimCommand::SetMissileRepeat { silos, repeat } => {
                for &id in silos {
                    if let Some(mut queue) = self.silo_entity(id).and_then(|entity| self.ecs.get::<&mut MissileQueue>(entity).ok()) {
                        queue.repeat = *repeat;
                        if !queue.wants() {
                            queue.progress = Res::ZERO;
                        }
                    }
                }
            }
            SimCommand::SetRally { factory, point } => {
                if let Some(entity) = self.factory_entity(*factory) {
                    self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories").rally = Some(*point);
                }
            }
            SimCommand::Move { .. }
            | SimCommand::Enhance { .. }
            | SimCommand::Teleport { .. }
            | SimCommand::SelfDestruct { .. }
            | SimCommand::Refit { .. }
            | SimCommand::Dock { .. }
            | SimCommand::Load { .. }
            | SimCommand::Unload { .. }
            | SimCommand::AttackMove { .. }
            | SimCommand::QueueMove { .. }
            | SimCommand::QueueAttack { .. }
            | SimCommand::FormationMove { .. }
            | SimCommand::Faced { .. }
            | SimCommand::SpreadAttack { .. }
            | SimCommand::AttackGround { .. }
            | SimCommand::Discharge { .. }
            | SimCommand::MoveOrder { .. }
            | SimCommand::Follow { .. }
            | SimCommand::Stop { .. }
            | SimCommand::Attack { .. } => {}
        }
    }

    /// Keeps a builder's current walk as the first thing in its queue, so that what is queued
    /// next waits for it, even if the next job happens to be within reach already.
    /// Starts a unit upgrading to what its blueprint upgrades to, if it can and is not already.
    fn start_upgrade(&mut self, id: SimId) {
        let Some((_, entity)) = self.find_unit(id) else {
            return;
        };
        let Ok(current) = self.ecs.get::<&Blueprinted>(entity).map(|unit| unit.0) else {
            return;
        };
        let Some(into) = self.blueprints.get(current).upgrades_to else {
            return;
        };
        if self.ecs.get::<&Factory>(entity).is_ok() {
            self.apply_production_command(&SimCommand::QueueUnit { factory: id, blueprint: into, count: 1 });
            return;
        }
        if self.ecs.get::<&Construction>(entity).is_ok() || self.ecs.get::<&Upgrading>(entity).is_ok() {
            return;
        }
        // A commander drops what it was doing, and stands still.
        if self.ecs.get::<&Builder>(entity).is_ok() {
            self.clear_unit_plans(&[id]);
            self.set_order(id, Order::IDLE);
        }
        self.ecs.insert_one(entity, Upgrading { into, progress: Res::ZERO }).expect("unit is live");
        let at = self.upgrading.partition_point(|unit| unit.0 < id);
        self.upgrading.insert(at, (id, entity));
    }

    /// The build power a unit puts into its own upgrade.
    fn upgrade_power(&self, entity: hecs::Entity) -> Fp {
        match self.ecs.get::<&Builder>(entity) {
            Ok(builder) => builder.power,
            Err(_) => self.ecs.get::<&Blueprinted>(entity).map_or(Fp::ZERO, |unit| self.blueprints.get(unit.0).build_power),
        }
    }

    /// Takes on the upgraded blueprint, at the same share of health.
    fn finish_upgrade(&mut self, id: SimId, entity: hecs::Entity, into: BlueprintId) {
        let unit = self.blueprints.get(into);
        let (power, max_health, vision) = (unit.build_power, unit.health, unit.vision);
        self.ecs.get::<&mut Blueprinted>(entity).expect("upgrades have blueprints").0 = into;
        if let Ok(mut builder) = self.ecs.get::<&mut Builder>(entity) {
            builder.power = power;
        }
        self.ecs.get::<&mut UnitStats>(entity).expect("units have stats").vision = vision;
        let mut health = self.ecs.get::<&mut Health>(entity).expect("units have health");
        let share = i64::from(health.current.to_bits()) * i64::from(max_health.to_bits()) / i64::from(health.max.to_bits().max(1));
        health.current = Fp::from_bits(share as i32);
        health.max = max_health;
        drop(health);
        self.ecs.remove_one::<Upgrading>(entity).expect("it was upgrading");
        self.upgrading.retain(|unit| unit.0 != id);
        self.economy_dirty = true;
    }

    pub(super) fn adopt_current_order(&mut self, id: SimId) {
        let Some((_, entity)) = self.find_unit(id) else {
            return;
        };
        let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
        if let Ok(mut builder) = self.ecs.get::<&mut Builder>(entity) {
            if builder.tasks.is_empty() && matches!(order.kind, OrderKind::Move | OrderKind::AttackMove) {
                builder.tasks.push(BuildTask::Walk { order, started: true });
            }
        }
    }

    /// Removes a walk from a unit that is not a builder, whether waiting or under way.
    fn cancel_queued_walk(&mut self, id: SimId, entity: hecs::Entity, task: &BuildTask) {
        let BuildTask::Walk { order: cancelled, .. } = task else {
            return;
        };
        let removed = self.ecs.get::<&mut OrderQueue>(entity).ok().and_then(|mut queue| {
            let index = queue.0.iter().position(|order| order.route == cancelled.route)?;
            queue.0.remove(index);
            Some(queue.0.is_empty())
        });
        if let Some(empty) = removed {
            self.flow_field.release(cancelled.route);
            if empty {
                self.ecs.remove_one::<OrderQueue>(entity).expect("just checked");
                self.order_queues.retain(|queue| queue.0 != id);
            }
            return;
        }
        let current = *self.ecs.get::<&Order>(entity).expect("units have orders");
        if current.kind != OrderKind::Idle && current.route == cancelled.route {
            self.set_order(id, Order::IDLE);
        }
    }

    fn silo_entity(&self, id: SimId) -> Option<hecs::Entity> {
        self.silos.binary_search_by_key(&id, |silo| silo.0).ok().map(|index| self.silos[index].1)
    }

    fn factory_entity(&self, id: SimId) -> Option<hecs::Entity> {
        self.factories.binary_search_by_key(&id, |factory| factory.0).ok().map(|index| self.factories[index].1)
    }

    /// The highest tier of finished headquarters of a kind the team has, and at least 1, since
    /// any factory builds T1.
    pub fn headquarters_tier(&self, team: Team, kind: super::blueprints::FactoryKind) -> u8 {
        self.factories
            .iter()
            .filter(|&&(_, entity)| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == team) && self.ecs.get::<&Construction>(entity).is_err())
            .filter_map(|&(_, entity)| {
                let unit = self.blueprints.get(self.ecs.get::<&Blueprinted>(entity).ok()?.0);
                (unit.is_headquarters() && unit.factory_kind == Some(kind)).then_some(unit.tier)
            })
            .max()
            .unwrap_or(1)
    }

    /// Whether the team may have this: anything but a support factory, which needs a
    /// headquarters of its kind of at least its tier.
    pub fn support_allowed(&self, team: Team, blueprint: BlueprintId) -> bool {
        let unit = self.blueprints.get(blueprint);
        match (unit.support, unit.factory_kind) {
            (true, Some(kind)) => self.headquarters_tier(team, kind) >= unit.tier,
            _ => true,
        }
    }

    /// Whether a factory may work on an item now. A support factory builds nothing above its
    /// headquarters' tier, and upgrades only to a tier its headquarters has reached.
    fn factory_may_build(&self, entity: hecs::Entity, item: BlueprintId) -> bool {
        let Ok(blueprint) = self.ecs.get::<&Blueprinted>(entity).map(|unit| unit.0) else {
            return false;
        };
        let unit = self.blueprints.get(blueprint);
        let (true, Some(kind)) = (unit.support, unit.factory_kind) else {
            return true;
        };
        let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;
        self.blueprints.get(item).tier <= self.headquarters_tier(team, kind)
    }

    fn units_that_can_build(&self, units: &[SimId], blueprint: BlueprintId) -> Vec<SimId> {
        units
            .iter()
            .copied()
            .filter(|id| {
                self.find_unit(*id).is_some_and(|(_, entity)| {
                    let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;
                    self.ecs.get::<&Builder>(entity).is_ok() && self.can_build(entity, blueprint) && self.support_allowed(team, blueprint)
                })
            })
            .collect()
    }

    fn push_task(&mut self, units: &[SimId], task: BuildTask) {
        for &id in units {
            if let Some((_, entity)) = self.find_unit(id) {
                if let Ok(mut builder) = self.ecs.get::<&mut Builder>(entity) {
                    builder.tasks.push(task);
                }
            }
        }
    }

    fn replace_tasks(&mut self, units: &[SimId], task: BuildTask) {
        let builders: Vec<SimId> = units
            .iter()
            .copied()
            .filter(|id| self.find_unit(*id).is_some_and(|(_, entity)| self.ecs.get::<&Builder>(entity).is_ok()))
            .collect();
        self.clear_unit_plans(&builders);
        for &id in &builders {
            self.set_order(id, Order::IDLE);
        }
        self.push_task(&builders, task);
    }

    fn within(&self, here: Vec2Fp, there: Vec2Fp, range: Fp) -> bool {
        here.distance_squared(&there) <= wide_mul(range, range)
    }

    /// Runs one tick of the economy and everything that spends from it.
    pub fn step_production(&mut self) {
        self.work_links.clear();
        self.factory_spending.clear();
        self.work_sources.clear();
        self.work_demand.clear();
        self.upkeep_paid.clear();
        if !self.self_destructing.is_empty() {
            self.step_self_destructs();
        }
        // Before anything else: the last builder dying still takes its income with it.
        if self.economy_dirty {
            self.recompute_economy();
        }
        // With nothing that builds, makes, pays upkeep, or patrols, there is nothing to do. A side
        // down to an army with mobile shields used to stop here, so its domes never healed or came
        // back.
        let idle = self.builders.is_empty() && self.factories.is_empty() && self.silos.is_empty() && self.structures.is_empty() && self.patrols.is_empty();
        if idle && self.shields.is_empty() && self.intel.is_empty() && self.teleporting.is_empty() {
            return;
        }
        self.step_patrols();
        self.step_stations();
        self.step_factory_assists();

        for economy in &mut self.economies {
            economy.mass_reclaimed = Res::ZERO;
            economy.energy_reclaimed = Res::ZERO;
        }
        // Shields are paid for first, then intel, out of what is stored and coming in. Extractors
        // and building share the rest (below).
        let upkeep = self.step_shields();
        let upkeep = self.step_intel_upkeep(upkeep);
        let mut upkeep = if self.teleporting.is_empty() { upkeep } else { self.step_teleports(upkeep) };
        let mut power_by_target: BTreeMap<(SimId, WorkKind), Fp> = BTreeMap::new();
        for index in 0..self.builders.len() {
            let (id, entity) = self.builders[index];
            self.step_builder(id, entity, &mut power_by_target);
            self.fold_unheld_arms(entity);
        }
        for index in 0..self.upgrading.len() {
            let (id, entity) = self.upgrading[index];
            let power = self.upgrade_power(entity);
            *power_by_target.entry((id, WorkKind::Upgrade)).or_insert(Fp::ZERO) += power;
            self.work_sources.push((id, WorkKind::Upgrade, id, power));
        }
        for index in 0..self.enhancing.len() {
            let (id, entity) = self.enhancing[index];
            let power = self.upgrade_power(entity);
            *power_by_target.entry((id, WorkKind::Enhance)).or_insert(Fp::ZERO) += power;
            self.work_sources.push((id, WorkKind::Enhance, id, power));
        }
        for index in 0..self.factories.len() {
            let (id, entity) = self.factories[index];
            let has_item = self.ecs.get::<&Factory>(entity).is_ok_and(|factory| !factory.queue.is_empty());
            if has_item && self.ecs.get::<&Construction>(entity).is_err() {
                let power = self.ecs.get::<&Factory>(entity).expect("factory list only holds factories").power;
                *power_by_target.entry((id, WorkKind::FactoryItem)).or_insert(Fp::ZERO) += power;
                self.work_sources.push((id, WorkKind::FactoryItem, id, power));
            }
        }
        for index in 0..self.silos.len() {
            let (id, entity) = self.silos[index];
            let queue = self.ecs.get::<&MissileQueue>(entity).expect("silo list only holds silos");
            let (wants, power) = (queue.wants(), queue.power);
            drop(queue);
            if wants && self.ecs.get::<&Construction>(entity).is_err() {
                *power_by_target.entry((id, WorkKind::Missile)).or_insert(Fp::ZERO) += power;
                self.work_sources.push((id, WorkKind::Missile, id, power));
            }
        }

        // Paused factories and sites take nothing, and nobody works on them meanwhile.
        let is_paused = |world: &Self, target: SimId| world.find_unit(target).is_some_and(|(_, entity)| world.ecs.get::<&Paused>(entity).is_ok());
        power_by_target.retain(|&(target, kind), _| kind == WorkKind::Repair || !is_paused(self, target));
        let mut links = std::mem::take(&mut self.work_links);
        links.retain(|link| link.reclaim || !is_paused(self, link.target));
        self.work_links = links;

        // Work out what everything costs at full speed.
        let mut items = Vec::with_capacity(power_by_target.len());
        for (&(target, kind), &power) in &power_by_target {
            if let Some(item) = self.work_item(target, kind, power) {
                self.work_demand.push((target, kind, item.mass, item.energy, power));
                items.push(item);
            }
        }
        let mut demand = vec![(Res::ZERO, Res::ZERO); self.players.len()];
        for item in &items {
            demand[item.owner.index()].0 += item.mass;
            demand[item.owner.index()].1 += item.energy;
        }

        // When demand exceeds supply, everything slows by the same share. A team is
        // limited by whichever resource is scarcer, so both are spent in step. Extractors' energy
        // slows by the same share as building: paid for first, as it used to be, a team whose
        // generators had been raided spent all its energy on its extractors, had none to build
        // generators with, and stood still for the rest of the match.
        let mut satisfaction = vec![Res::ONE; self.players.len()];
        for (team_index, economy) in self.economies.iter_mut().enumerate() {
            let (mass_demand, energy_demand) = demand[team_index];
            let share = |supply: Res, wanted: Res| {
                if wanted <= supply || wanted == Res::ZERO {
                    Res::ONE
                } else {
                    (supply / wanted).clamp(Res::ZERO, Res::ONE)
                }
            };
            let energy_supply = (economy.energy + economy.energy_income + economy.energy_reclaimed - upkeep[team_index]).max(Res::ZERO);
            let energy_share = share(energy_supply, economy.extractor_upkeep + energy_demand);
            economy.extractor_efficiency = if economy.extractor_upkeep == Res::ZERO { Res::ONE } else { energy_share };
            let extractors = economy.extractor_upkeep * economy.extractor_efficiency;
            let mass_supply = economy.mass + economy.mass_income - economy.extractor_shortfall() + economy.mass_reclaimed;
            satisfaction[team_index] = share(mass_supply, mass_demand).min(if energy_demand == Res::ZERO { Res::ONE } else { energy_share });
            economy.mass_demand = mass_demand;
            economy.energy_demand = energy_demand + upkeep[team_index] + economy.extractor_upkeep;
            upkeep[team_index] += extractors;
            economy.satisfaction = satisfaction[team_index];
        }

        let mut spent = vec![(Res::ZERO, Res::ZERO); self.players.len()];
        for item in &items {
            let team = item.owner.index();
            let share = satisfaction[team];
            // The last bit of work costs only its part: a step rounds down, so a whole number of
            // them falls a hair short, and the one more that was needed was charged in full, a tank
            // costing 40.33 materiel rather than 40.
            let wanted = item.step * share;
            let amount = self.work_left(item.kind, item.entity).map_or(wanted, |left| wanted.min(left));
            let part = if wanted > Res::ZERO { share * (amount / wanted) } else { share };
            spent[team].0 += item.mass * part;
            spent[team].1 += item.energy * part;
            if item.kind == WorkKind::FactoryItem {
                self.factory_spending.push((item.target, item.mass * part, item.energy * part));
            }
            self.apply_work(item, amount);
        }
        if !self.being_captured.is_empty() {
            self.drop_stopped_captures();
        }
        for (team_index, economy) in self.economies.iter_mut().enumerate() {
            let mass = economy.mass + economy.mass_income - economy.extractor_shortfall() + economy.mass_reclaimed - spent[team_index].0;
            let energy = economy.energy + economy.energy_income + economy.energy_reclaimed - spent[team_index].1 - upkeep[team_index];
            economy.mass = mass.clamp(Res::ZERO, economy.mass_capacity);
            economy.energy = energy.clamp(Res::ZERO, economy.energy_capacity);
        }
    }

    /// Counts down collapsed domes, and for those that are up, takes their upkeep and lets them
    /// heal. A team that cannot pay for a dome loses it, so its shields fail one by one, in
    /// `SimId` order, as its energy runs out. Paused generators and sites neither pay nor heal.
    /// Returns what each player paid this tick.
    fn step_shields(&mut self) -> Vec<Res> {
        let mut paid = vec![Res::ZERO; self.players.len()];
        let mut paid_by = Vec::new();
        for &(id, entity) in &self.shields {
            if self.ecs.get::<&Construction>(entity).is_ok() || self.ecs.get::<&Paused>(entity).is_ok() {
                continue;
            }
            let team = self.owner_of(entity).index();
            let discount = self.ecs.get::<&Adjacency>(entity).map_or(0, |adjacency| adjacency.upkeep_discount);
            let mut shield = self.ecs.get::<&mut Shield>(entity).expect("shield list only holds shields");
            if !shield.is_up() {
                shield.recharging -= 1;
                if shield.is_up() {
                    shield.health = shield.max_health;
                }
                continue;
            }
            let cost = Adjacency::less(shield.upkeep, discount);
            let economy = &self.economies[team];
            if economy.energy + economy.energy_income - paid[team] < cost {
                shield.collapse();
                continue;
            }
            paid[team] += cost;
            paid_by.push((id, cost));
            shield.health = (shield.health + shield.regen_per_tick).min(shield.max_health);
        }
        self.upkeep_paid.extend(paid_by);
        paid
    }

    /// Pays for intel, in `SimId` order, after shields: a structure's sensors, field, and
    /// jamming run while paid for, and a cloak that cannot be paid for switches off. Paused and
    /// unfinished structures neither pay nor run. Returns what each player has paid, shields included.
    fn step_intel_upkeep(&mut self, mut paid: Vec<Res>) -> Vec<Res> {
        let mut paid_by = Vec::new();
        for &(id, entity) in &self.intel {
            let blueprint = self.blueprints.get(self.ecs.get::<&Blueprinted>(entity).expect("intel units have blueprints").0);
            let (upkeep, cloak_upkeep) = (blueprint.upkeep, self.cloak_upkeep(entity).unwrap_or(Res::ZERO));
            let effects = if self.enhanced.is_empty() { None } else { Some(self.enhancement_effects(entity)) };
            let (stealth_upkeep, jammer_upkeep) = effects.map_or((None, None), |effects| (effects.stealth_upkeep, effects.jammer.and(effects.jammer_upkeep.or(Some(Res::ZERO)))));
            let team = self.owner_of(entity).index();
            let switched_off = self.ecs.get::<&Construction>(entity).is_ok() || self.ecs.get::<&Paused>(entity).is_ok();
            let discount = self.ecs.get::<&Adjacency>(entity).map_or(0, |adjacency| adjacency.upkeep_discount);
            let mut intel = self.ecs.get::<&mut Intel>(entity).expect("intel list only holds intel units");
            // Stunned, or held in a tractor beam, everything is off, and nothing is paid for.
            if !self.disabled.is_empty() && self.disabled.binary_search_by_key(&id, |unit| unit.0).is_ok() {
                intel.running &= upkeep == Res::ZERO;
                (intel.cloaked, intel.stealthed, intel.jamming) = (false, false, false);
                continue;
            }
            let economy = &self.economies[team];
            let mut afford = |cost: Res| {
                let ok = economy.energy + economy.energy_income - paid[team] >= cost;
                if ok {
                    paid[team] += cost;
                    if cost > Res::ZERO {
                        paid_by.push((id, cost));
                    }
                }
                ok
            };
            if upkeep > Res::ZERO {
                intel.running = !switched_off && afford(upkeep * i64::from(1000 - discount) / 1000);
            }
            if intel.cloak_on {
                intel.cloaked = afford(cloak_upkeep);
                intel.cloak_on = intel.cloaked;
            }
            if let Some(cost) = stealth_upkeep {
                intel.stealthed = afford(cost);
            }
            if let Some(cost) = jammer_upkeep {
                intel.jamming = afford(cost);
            }
        }
        self.upkeep_paid.extend(paid_by);
        paid
    }

    /// Reaches a builder's arms out a tick further, as it stands at its work: whether they were
    /// already all the way out, so that it can work this tick.
    fn reach_out_arms(&mut self, entity: hecs::Entity) -> bool {
        let mut builder = self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders");
        builder.arms_held = true;
        if builder.arms >= builder.arm_ticks {
            return true;
        }
        builder.arms += 1;
        false
    }

    /// Folds a builder's arms back a tick, if it did not stand at its work this tick and is
    /// moving or has nothing left to do. One waiting by its task, such as a factory it helps
    /// that has nothing queued yet, keeps them out.
    fn fold_unheld_arms(&mut self, entity: hecs::Entity) {
        let moving = self.ecs.get::<&Order>(entity).is_ok_and(|order| order.kind != OrderKind::Idle);
        let mut builder = self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders");
        if !builder.arms_held && builder.arms > 0 && (moving || builder.tasks.is_empty()) {
            builder.arms -= 1;
        }
        builder.arms_held = false;
    }

    /// How far out each builder's arms are that has them out at all, as a share in thousandths,
    /// sorted by `SimId`. Drawing only.
    pub fn builder_arms(&self) -> Vec<(SimId, u16)> {
        self.builders
            .iter()
            .filter_map(|&(id, entity)| {
                let builder = self.ecs.get::<&Builder>(entity).ok()?;
                (builder.arms > 0).then(|| (id, (u32::from(builder.arms) * 1_000 / u32::from(builder.arm_ticks.max(1))) as u16))
            })
            .collect()
    }

    fn step_builder(&mut self, id: SimId, entity: hecs::Entity, power_by_target: &mut BTreeMap<(SimId, WorkKind), Fp>) {
        // Upgrading takes all of its build power, and its other work waits, as does a teleport.
        if self.is_busy_in_place(entity) {
            return;
        }
        let (task, power, range) = {
            let builder = self.ecs.get::<&Builder>(entity).expect("builder list only holds builders");
            let Some(&task) = builder.tasks.first() else {
                return;
            };
            (task, builder.power, builder.range)
        };
        // Its way to this task turned out to be cut off, so the task cannot be done.
        if !matches!(task, BuildTask::Walk { .. }) && self.unreachable.binary_search(&id).is_ok() {
            self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders").tasks.remove(0);
            return;
        }
        if let BuildTask::Walk { order, started } = task {
            let idle = self.ecs.get::<&Order>(entity).expect("units have orders").kind == OrderKind::Idle;
            if idle {
                let mut builder = self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders");
                if started {
                    builder.tasks.remove(0);
                } else {
                    builder.tasks[0] = BuildTask::Walk { order, started: true };
                    drop(builder);
                    if !self.start_queued_order(id, order) {
                        // An attack on something already gone: on to the next task.
                        self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders").tasks.remove(0);
                    }
                }
            }
            return;
        }
        let here = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
        let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;

        match self.look_at_task(task, entity, here, team, range) {
            TaskStep::Done => {
                let mut builder = self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders");
                builder.tasks.remove(0);
                builder.post = None;
                drop(builder);
                self.set_order(id, Order::IDLE);
            }
            TaskStep::Work { target, kind } => {
                self.halt(id, entity);
                if !self.reach_out_arms(entity) {
                    return;
                }
                *power_by_target.entry((target, kind)).or_insert(Fp::ZERO) += power;
                self.work_sources.push((target, kind, id, power));
                self.work_links.push(WorkLink { builder: id, target, reclaim: false });
            }
            TaskStep::Reclaim { target, entity: wreck_entity } => {
                self.halt(id, entity);
                if !self.reach_out_arms(entity) {
                    return;
                }
                self.work_links.push(WorkLink { builder: id, target, reclaim: true });
                let per_tick = |rate: i64| fp_to_res(power) * rate / TICKS_PER_SECOND;
                let mut wreck = self.ecs.get::<&mut Wreck>(wreck_entity).expect("task checked the wreck");
                let mass = per_tick(RECLAIM_MASS_PER_POWER).min(wreck.mass);
                let energy = per_tick(RECLAIM_ENERGY_PER_POWER).min(wreck.energy);
                wreck.mass -= mass;
                wreck.energy -= energy;
                let finished = wreck.mass <= Res::ZERO && wreck.energy <= Res::ZERO;
                drop(wreck);
                let owner = self.owner_of(entity);
                let economy = &mut self.economies[owner.index()];
                economy.mass_reclaimed += mass;
                economy.energy_reclaimed += energy;
                economy.mass_reclaimed_total += mass;
                economy.energy_reclaimed_total += energy;
                if finished {
                    self.ecs.despawn(wreck_entity).expect("task checked the wreck");
                    self.wrecks.retain(|wreck| wreck.0 != target);
                    self.settling_wrecks.retain(|wreck| wreck.0 != target);
                }
            }
            TaskStep::MoveTo(goal) => {
                // A field workshop cannot go to work out of its reach, so it lets it go.
                if self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.is_structure) {
                    self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders").tasks.remove(0);
                    return;
                }
                // Round a structure, to a post of its own in the ring of those helping it.
                let current = self.ecs.get::<&Builder>(entity).expect("builder list only holds builders").tasks.first().copied();
                let post = current.and_then(post_target).and_then(|target| self.claim_post(id, entity, target, here));
                let idle = self.ecs.get::<&Order>(entity).expect("units have orders").kind == OrderKind::Idle;
                if idle {
                    match post {
                        Some(post) => self.send_to_post(id, entity, post),
                        None => self.assign_route(&[id], OrderKind::Move, goal, None),
                    }
                }
            }
            TaskStep::Wait => self.halt(id, entity),
        }
    }

    /// Whether a builder is where it works on `target` from: at its post round it, if it has one
    /// there (`Builder::post`), even beyond its build range; or else within `reach` of it.
    fn reaches(&self, entity: hecs::Entity, target: SimId, here: Vec2Fp, target_position: Vec2Fp, reach: Fp) -> bool {
        match self.ecs.get::<&Builder>(entity).ok().and_then(|builder| builder.post) {
            Some((held, post)) if held == target => {
                // Near enough its spot, as a unit rolling out of a factory may nudge it off.
                let radius = self.ecs.get::<&UnitStats>(entity).expect("units have stats").radius;
                self.within(here, post, radius * 2)
            }
            _ => self.within(here, target_position, reach),
        }
    }

    /// A builder's post round the structure `target`, which it claims now if it has none there:
    /// on the innermost ring round the structure with a spot free, the free spot nearest to it.
    /// A spot is free if no other builder on the structure has a post, or stands, where the two
    /// would touch, and it is open ground for the builder, clear of structures. The rings start
    /// clear of the structure's corners and are three builder's radii apart, with its spots as
    /// far apart round each, as in a rally grid, so that a crowd packs round in a formation and each
    /// stops dead at its own spot. `None` for a target that is not a structure, which may move.
    fn claim_post(&mut self, id: SimId, entity: hecs::Entity, target: SimId, here: Vec2Fp) -> Option<Vec2Fp> {
        if let Some((held, post)) = self.ecs.get::<&Builder>(entity).ok().and_then(|builder| builder.post) {
            if held == target {
                return Some(post);
            }
        }
        let (_, target_entity) = self.find_unit(target)?;
        let target_stats = *self.ecs.get::<&UnitStats>(target_entity).ok()?;
        if !target_stats.is_structure {
            return None;
        }
        let center = self.ecs.get::<&Position>(target_entity).ok()?.0.xy();
        let stats = *self.ecs.get::<&UnitStats>(entity).expect("units have stats");
        let radius = stats.radius;
        // Where the others on this structure are, or are going.
        let mut taken: Vec<(Vec2Fp, Fp)> = Vec::new();
        for &(other_id, other_entity) in &self.builders {
            if other_id == id {
                continue;
            }
            let Ok(other) = self.ecs.get::<&Builder>(other_entity) else { continue };
            if other.tasks.first().copied().and_then(post_target) != Some(target) {
                continue;
            }
            let other_radius = self.ecs.get::<&UnitStats>(other_entity).map_or(Fp::ZERO, |stats| stats.radius);
            let spot = match other.post {
                Some((held, post)) if held == target => post,
                _ => self.ecs.get::<&Position>(other_entity).expect("units have positions").0.xy(),
            };
            taken.push((spot, other_radius));
        }
        let spacing = radius * 3;
        // Clear of the square footprint's corners, at the structure's radius times the square
        // root of two.
        let first = target_stats.radius * Fp::from_bits(5_796) + radius * 3 / 2;
        let cells = self.terrain.cells_per_side() as i32;
        let open = |world: &Self, spot: Vec2Fp| -> bool {
            [(-1, -1), (1, -1), (-1, 1), (1, 1), (0, 0)].iter().all(|&(dx, dy)| {
                let corner = Vec2Fp::new(spot.x + radius * dx, spot.y + radius * dy);
                let (cx, cy) = ((corner.x / fp_int(TERRAIN_CELL_UNITS)).to_num::<i32>(), (corner.y / fp_int(TERRAIN_CELL_UNITS)).to_num::<i32>());
                corner.x >= Fp::ZERO
                    && corner.y >= Fp::ZERO
                    && cx < cells
                    && cy < cells
                    && !world.occupancy.contains_key(&world.cell_index(cx as u32, cy as u32))
                    && world.terrain.passable_for(stats.move_class, corner)
            })
        };
        for ring in 0..POST_RINGS {
            let distance = first + spacing * ring as i32;
            // As many spots as fit round, a builder's width apart; every other ring half a step
            // round, so that the rings nest.
            // An even number, so that each spot has one straight across the structure from it,
            // and two sides playing a map turned half round get their posts turned with it.
            let count = ((distance / spacing * 6_283 / 1_000).to_num::<u32>() & !1).max(2);
            let best = (0..count)
                .filter_map(|index| {
                    let tenths = ((2 * index + ring % 2) * 1_800 / count) % 3_600;
                    // Scaled before the signs go on, so that a spot and the one across from it
                    // are exactly opposite.
                    let (cos, sin) = cos_sin_tenths_of_degree(tenths % 900);
                    let (along, across) = (distance * cos, distance * sin);
                    let (x, y) = match tenths / 900 {
                        0 => (along, across),
                        1 => (-across, along),
                        2 => (-along, -across),
                        _ => (across, -along),
                    };
                    let spot = Vec2Fp::new(center.x + x, center.y + y);
                    let free = taken.iter().all(|&(other, other_radius)| !self.within(spot, other, radius + other_radius));
                    // Of two spots as near, the one round to the left of the builder as seen
                    // from the structure, which holds with the map turned half round.
                    let (from_center, to_spot) = (here - center, spot - center);
                    let right = (i64::from(from_center.x.to_bits()) * i64::from(to_spot.y.to_bits()) - i64::from(from_center.y.to_bits()) * i64::from(to_spot.x.to_bits())) < 0;
                    (free && open(self, spot)).then(|| (spot.distance_squared(&here), right, spot))
                })
                .min_by_key(|&(distance, right, _)| (distance, right));
            if let Some((_, _, spot)) = best {
                self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders").post = Some((target, spot));
                return Some(spot);
            }
        }
        None
    }

    fn halt(&mut self, id: SimId, entity: hecs::Entity) {
        if self.ecs.get::<&Order>(entity).expect("units have orders").kind != OrderKind::Idle {
            self.set_order(id, Order::IDLE);
        }
    }

    fn look_at_task(&mut self, task: BuildTask, entity: hecs::Entity, here: Vec2Fp, team: Team, range: Fp) -> TaskStep {
        match task {
            BuildTask::Build { blueprint, cell_x, cell_y, site } => {
                let size = u32::from(self.blueprints.get(blueprint).footprint);
                let center = cell_center(cell_x, cell_y, size);
                let reach = range + self.blueprints.get(blueprint).radius;
                if !self.within(here, center, reach) {
                    return TaskStep::MoveTo(center);
                }
                if let Some(site) = site {
                    return match self.find_unit(site) {
                        Some((_, site_entity)) if self.ecs.get::<&Construction>(site_entity).is_ok() => {
                            TaskStep::Work { target: site, kind: WorkKind::Construct }
                        }
                        _ => TaskStep::Done,
                    };
                }
                // Join a site another builder already started here, or start a new one.
                let cell = self.cell_index(cell_x, cell_y);
                let found = match self.occupancy.get(&cell).copied() {
                    Some(occupant) => {
                        let (_, occupant_entity) = self.find_unit(occupant).expect("occupancy only holds live units");
                        let joinable = self.ecs.get::<&Construction>(occupant_entity).is_ok()
                            && self.ecs.get::<&Blueprinted>(occupant_entity).is_ok_and(|unit| unit.0 == blueprint)
                            && self.ecs.get::<&UnitStats>(occupant_entity).is_ok_and(|stats| stats.team == team);
                        joinable.then_some(occupant)
                    }
                    // A support factory whose headquarters is gone by now is not started.
                    None if !self.support_allowed(team, blueprint) => None,
                    None => self.spawn_site_for(blueprint, self.owner_of(entity), cell_x, cell_y),
                };
                let Some(found) = found else {
                    return TaskStep::Done;
                };
                let mut builder = self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders");
                builder.tasks[0] = BuildTask::Build { blueprint, cell_x, cell_y, site: Some(found) };
                TaskStep::Wait
            }
            BuildTask::Assist { target } => {
                let Some((_, target_entity)) = self.find_unit(target) else {
                    return TaskStep::Done;
                };
                let target_position = self.ecs.get::<&Position>(target_entity).expect("units have positions").0.xy();
                let target_radius = self.ecs.get::<&UnitStats>(target_entity).expect("units have stats").radius;
                if !self.reaches(entity, target, here, target_position, range + target_radius) {
                    return TaskStep::MoveTo(target_position);
                }
                if self.ecs.get::<&Construction>(target_entity).is_ok() {
                    return TaskStep::Work { target, kind: WorkKind::Construct };
                }
                if self.ecs.get::<&Upgrading>(target_entity).is_ok() {
                    return TaskStep::Work { target, kind: WorkKind::Upgrade };
                }
                if self.ecs.get::<&super::components::Enhancing>(target_entity).is_ok() {
                    return TaskStep::Work { target, kind: WorkKind::Enhance };
                }
                if let Ok(factory) = self.ecs.get::<&Factory>(target_entity) {
                    return if factory.queue.is_empty() {
                        TaskStep::Wait
                    } else {
                        TaskStep::Work { target, kind: WorkKind::FactoryItem }
                    };
                }
                // Helping a silo builds its missiles faster, while it has any to build.
                if let Ok(queue) = self.ecs.get::<&MissileQueue>(target_entity) {
                    return if queue.wants() { TaskStep::Work { target, kind: WorkKind::Missile } } else { TaskStep::Wait };
                }
                // Assisting a builder means working on whatever it is working on.
                if let Ok(other) = self.ecs.get::<&Builder>(target_entity) {
                    if let Some(BuildTask::Build { site: Some(site), .. }) = other.tasks.first() {
                        return TaskStep::Work { target: *site, kind: WorkKind::Construct };
                    }
                    return TaskStep::Wait;
                }
                TaskStep::Done
            }
            BuildTask::Repair { target } => {
                let Some((_, target_entity)) = self.find_unit(target) else {
                    return TaskStep::Done;
                };
                let target_position = self.ecs.get::<&Position>(target_entity).expect("units have positions").0.xy();
                let target_radius = self.ecs.get::<&UnitStats>(target_entity).expect("units have stats").radius;
                if !self.reaches(entity, target, here, target_position, range + target_radius) {
                    return TaskStep::MoveTo(target_position);
                }
                let health = *self.ecs.get::<&Health>(target_entity).expect("units have health");
                // A unit captured away from its team is not repaired by its old one.
                let theirs = self.ecs.get::<&UnitStats>(target_entity).expect("units have stats").team != team;
                if health.current >= health.max || theirs {
                    return TaskStep::Done;
                }
                TaskStep::Work { target, kind: WorkKind::Repair }
            }
            BuildTask::Finish { target, job } => {
                let Some((_, target_entity)) = self.find_unit(target) else {
                    return TaskStep::Done;
                };
                // A unit captured away from its team is not helped by its old one.
                if self.ecs.get::<&UnitStats>(target_entity).expect("units have stats").team != team {
                    return TaskStep::Done;
                }
                let target_position = self.ecs.get::<&Position>(target_entity).expect("units have positions").0.xy();
                let target_radius = self.ecs.get::<&UnitStats>(target_entity).expect("units have stats").radius;
                if !self.reaches(entity, target, here, target_position, range + target_radius) {
                    return TaskStep::MoveTo(target_position);
                }
                let set_job = |world: &mut Self, task: BuildTask| {
                    world.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders").tasks[0] = task;
                };
                let kind = if self.ecs.get::<&Construction>(target_entity).is_ok() {
                    Some(WorkKind::Construct)
                } else if self.ecs.get::<&Upgrading>(target_entity).is_ok() {
                    Some(WorkKind::Upgrade)
                } else if self.ecs.get::<&super::components::Enhancing>(target_entity).is_ok() {
                    Some(WorkKind::Enhance)
                } else {
                    None
                };
                if let Some(kind) = kind {
                    set_job(self, BuildTask::Finish { target, job: FinishJob::Work });
                    return TaskStep::Work { target, kind };
                }
                // What it was making is made.
                if job == FinishJob::Work {
                    return TaskStep::Done;
                }
                // Damaged, it is mended to full health, and that is all.
                let health = *self.ecs.get::<&Health>(target_entity).expect("units have health");
                if health.current < health.max {
                    set_job(self, BuildTask::Repair { target });
                    return TaskStep::Work { target, kind: WorkKind::Repair };
                }
                // A factory's item in production, until it is finished and the next one starts.
                let factory = self.ecs.get::<&Factory>(target_entity).ok().map(|factory| (factory.queue.is_empty(), factory.progress.to_bits()));
                if let Some((empty, progress)) = factory {
                    let finished = match job {
                        FinishJob::Item { progress: seen } => progress < seen,
                        FinishJob::Unseen | FinishJob::Work => false,
                    };
                    if empty || finished {
                        return TaskStep::Done;
                    }
                    set_job(self, BuildTask::Finish { target, job: FinishJob::Item { progress } });
                    return TaskStep::Work { target, kind: WorkKind::FactoryItem };
                }
                // A builder's site, the one it is on now, and not the ones it goes on to.
                let site = self.ecs.get::<&Builder>(target_entity).ok().and_then(|other| match other.tasks.first() {
                    Some(BuildTask::Build { site: Some(site), .. }) => Some(*site),
                    _ => None,
                });
                if let Some(site) = site {
                    set_job(self, BuildTask::Finish { target: site, job: FinishJob::Unseen });
                    return TaskStep::Wait;
                }
                TaskStep::Done
            }
            BuildTask::Capture { target } => {
                let Some((_, target_entity)) = self.find_unit(target) else {
                    return TaskStep::Done;
                };
                if !self.capturable(target_entity, team) {
                    return TaskStep::Done;
                }
                let target_position = self.ecs.get::<&Position>(target_entity).expect("units have positions").0.xy();
                let target_radius = self.ecs.get::<&UnitStats>(target_entity).expect("units have stats").radius;
                if !self.reaches(entity, target, here, target_position, range + target_radius) {
                    return TaskStep::MoveTo(target_position);
                }
                TaskStep::Work { target, kind: WorkKind::Capture }
            }
            BuildTask::Walk { .. } => unreachable!("walks are handled before looking at a task"),
            BuildTask::Reclaim { target } => {
                let Ok(index) = self.wrecks.binary_search_by_key(&target, |wreck| wreck.0) else {
                    return TaskStep::Done;
                };
                let wreck_entity = self.wrecks[index].1;
                let wreck = *self.ecs.get::<&Wreck>(wreck_entity).expect("wreck list only holds wrecks");
                // Reach is measured across the ground, so a wreck on the sea floor, or sinking to
                // it, is reclaimed as readily by a builder floating on the water over it as by
                // one walking the seabed beside it.
                if !self.within(here, wreck.position, range + wreck.radius) {
                    return TaskStep::MoveTo(wreck.position);
                }
                // Debris still falling through the air is out of reach until it comes down.
                if self.wreck_in_the_air(wreck_entity) {
                    return TaskStep::Wait;
                }
                TaskStep::Reclaim { target, entity: wreck_entity }
            }
        }
    }

    fn work_item(&self, target: SimId, kind: WorkKind, power: Fp) -> Option<WorkItem> {
        let (_, entity) = self.find_unit(target)?;
        let team = self.ecs.get::<&UnitStats>(entity).ok()?.team;
        let adjacency = self.ecs.get::<&Adjacency>(entity).map_or(Adjacency::default(), |adjacency| *adjacency);
        // A capture takes half the target's build time, and costs its energy, to the capturers.
        if kind == WorkKind::Capture {
            let unit = self.blueprints.get(self.ecs.get::<&Blueprinted>(entity).ok()?.0);
            let step = fp_to_res(power) * 2 / (unit.build_time * TICKS_PER_SECOND);
            return Some(WorkItem { target, entity, kind, owner: self.first_player(team.enemy()), step, mass: Res::ZERO, energy: unit.energy * step });
        }
        if kind == WorkKind::Enhance {
            let enhancement = self.blueprints.enhancement(self.ecs.get::<&super::components::Enhancing>(entity).ok()?.enhancement);
            let step = fp_to_res(power) / (enhancement.build_time * TICKS_PER_SECOND);
            return Some(WorkItem { target, entity, kind, owner: self.owner_of(entity), step, mass: enhancement.mass * step, energy: enhancement.energy * step });
        }
        let blueprint = match kind {
            WorkKind::Enhance | WorkKind::Capture => unreachable!("worked out above"),
            WorkKind::FactoryItem => {
                let factory = self.ecs.get::<&Factory>(entity).ok()?;
                *factory.queue.first()?
            }
            WorkKind::Missile => {
                let queue = self.ecs.get::<&MissileQueue>(entity).ok()?;
                if !queue.wants() {
                    return None;
                }
                queue.missile
            }
            WorkKind::Construct | WorkKind::Repair => self.ecs.get::<&Blueprinted>(entity).ok()?.0,
            WorkKind::Upgrade => self.ecs.get::<&Upgrading>(entity).ok()?.into,
        };
        let unit = self.blueprints.get(blueprint);
        // A full silo builds no more, and takes nothing, until it fires.
        if kind == WorkKind::Missile && self.silo_is_full(entity) {
            return None;
        }
        // A support factory waits, at no cost, for a headquarters of the item's tier.
        if kind == WorkKind::FactoryItem && !self.factory_may_build(entity, blueprint) {
            return None;
        }
        let step = fp_to_res(power) / (unit.build_time * TICKS_PER_SECOND);
        // What a structure builds, or upgrades to, costs less beside the right neighbors.
        let (mass_discount, energy_discount) = if matches!(kind, WorkKind::FactoryItem | WorkKind::Upgrade | WorkKind::Missile) {
            (adjacency.mass_cost_discount, adjacency.energy_cost_discount)
        } else {
            (0, 0)
        };
        let mass = Adjacency::less(unit.mass * step, mass_discount);
        let energy = Adjacency::less(unit.energy * step, energy_discount);
        Some(WorkItem { target, entity, kind, owner: self.owner_of(entity), step, mass, energy })
    }

    /// How much of a piece of work is left to do, if it has a progress bar: repairs are limited by
    /// health instead.
    fn work_left(&self, kind: WorkKind, entity: hecs::Entity) -> Option<Res> {
        let done = match kind {
            WorkKind::FactoryItem => self.ecs.get::<&Factory>(entity).map(|factory| factory.progress).ok(),
            WorkKind::Missile => self.ecs.get::<&MissileQueue>(entity).map(|queue| queue.progress).ok(),
            WorkKind::Construct => self.ecs.get::<&Construction>(entity).map(|construction| construction.progress).ok(),
            WorkKind::Upgrade => self.ecs.get::<&Upgrading>(entity).map(|upgrading| upgrading.progress).ok(),
            WorkKind::Enhance => self.ecs.get::<&super::components::Enhancing>(entity).map(|enhancing| enhancing.progress).ok(),
            WorkKind::Capture => Some(self.ecs.get::<&BeingCaptured>(entity).map_or(Res::ZERO, |capture| capture.progress)),
            WorkKind::Repair => None,
        };
        done.map(|done| (Res::ONE - done).max(Res::ZERO))
    }

    fn apply_work(&mut self, item: &WorkItem, amount: Res) {
        match item.kind {
            WorkKind::Construct => {
                let Ok(mut construction) = self.ecs.get::<&mut Construction>(item.entity) else {
                    return;
                };
                construction.progress += amount;
                let finished = construction.progress >= Res::ONE;
                drop(construction);
                self.heal(item.entity, amount);
                if finished {
                    self.ecs.remove_one::<Construction>(item.entity).expect("just checked");
                    self.ecs.get::<&mut Combat>(item.entity).expect("units have combat").enabled = true;
                    let mut health = self.ecs.get::<&mut Health>(item.entity).expect("units have health");
                    // Damage taken while under construction stays; the rest of the health is earned.
                    health.current = health.current.min(health.max);
                    drop(health);
                    self.economy_dirty = true;
                    self.tally_built(item.entity);
                }
            }
            WorkKind::Repair => self.heal(item.entity, amount),
            WorkKind::Capture => {
                let progress = self.ecs.get::<&BeingCaptured>(item.entity).map_or(Res::ZERO, |capture| capture.progress) + amount;
                if progress >= Res::ONE {
                    self.capture_unit(item.target, item.entity, item.owner);
                } else {
                    self.ecs.insert_one(item.entity, BeingCaptured { progress }).expect("work item checked the unit");
                    if let Err(at) = self.being_captured.binary_search_by_key(&item.target, |unit| unit.0) {
                        self.being_captured.insert(at, (item.target, item.entity));
                    }
                    self.captured_this_tick.push(item.target);
                }
            }
            WorkKind::Enhance => {
                let Ok(mut under_way) = self.ecs.get::<&mut super::components::Enhancing>(item.entity) else {
                    return;
                };
                under_way.progress += amount;
                let finished = under_way.progress >= Res::ONE;
                drop(under_way);
                if finished {
                    self.finish_enhancement(item.target, item.entity);
                }
            }
            WorkKind::Upgrade => {
                let Ok(mut upgrading) = self.ecs.get::<&mut Upgrading>(item.entity) else {
                    return;
                };
                upgrading.progress += amount;
                let (finished, into) = (upgrading.progress >= Res::ONE, upgrading.into);
                drop(upgrading);
                if finished {
                    self.finish_upgrade(item.target, item.entity, into);
                }
            }
            WorkKind::Missile => {
                let mut queue = self.ecs.get::<&mut MissileQueue>(item.entity).expect("work item checked the silo");
                queue.progress += amount;
                if queue.progress < Res::ONE {
                    return;
                }
                queue.progress = Res::ZERO;
                queue.ordered = queue.ordered.saturating_sub(1);
                drop(queue);
                // A silo keeps the missiles it builds, until it fires them.
                if let Ok(mut launcher) = self.ecs.get::<&mut Launcher>(item.entity) {
                    launcher.stock += 1;
                } else if let Ok(mut defense) = self.ecs.get::<&mut MissileDefense>(item.entity) {
                    defense.stock += 1;
                }
            }
            WorkKind::FactoryItem => {
                let mut factory = self.ecs.get::<&mut Factory>(item.entity).expect("work item checked the factory");
                factory.progress += amount;
                if factory.progress < Res::ONE {
                    return;
                }
                factory.progress = Res::ZERO;
                let finished = factory.queue.remove(0);
                // Repeat loops units, not upgrades, which only happen once.
                if factory.repeat && !self.blueprints.get(finished).is_factory_upgrade() {
                    factory.queue.push(finished);
                }
                let (rally, helped) = (factory.rally, factory.assisting);
                drop(factory);
                // A factory helping another sends what it makes to that one's rally point, if it
                // has none of its own.
                let rally = rally.or_else(|| helped.and_then(|helped| self.factory_entity(helped)).and_then(|entity| self.ecs.get::<&Factory>(entity).ok().and_then(|factory| factory.rally)));
                self.finish_factory_item(item.entity, finished, rally);
            }
        }
    }

    fn heal(&mut self, entity: hecs::Entity, share: Res) {
        let mut health = self.ecs.get::<&mut Health>(entity).expect("units have health");
        let gain = Fp::from_bits(((i64::from(health.max.to_bits()) * share.to_bits()) >> 24) as i32);
        health.current = health.current.saturating_add(gain).min(health.max);
    }

    /// Whether a team's builders can capture this unit: an enemy's, finished, and not a
    /// commander or field rig, which cannot be captured.
    fn capturable(&self, entity: hecs::Entity, team: Team) -> bool {
        let theirs = self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team != team);
        let finished = self.ecs.get::<&Construction>(entity).is_err();
        // Nor can an aircraft in flight be reached.
        let commander = self.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| {
            let class = self.blueprints.get(unit.0).class;
            matches!(class, UnitClass::Commander | UnitClass::FieldRig | UnitClass::Air)
        });
        theirs && finished && !commander
    }

    /// A capture nobody worked on this tick starts over.
    fn drop_stopped_captures(&mut self) {
        let worked = std::mem::take(&mut self.captured_this_tick);
        let (kept, stopped): (Vec<_>, Vec<_>) = self.being_captured.iter().partition(|unit| worked.contains(&unit.0));
        for (_, entity) in stopped {
            let _ = self.ecs.remove_one::<BeingCaptured>(entity);
        }
        self.being_captured = kept;
    }

    /// Hands a unit to the team that captured it, as it is, with nothing to do.
    fn capture_unit(&mut self, id: SimId, entity: hecs::Entity, owner: PlayerId) {
        let team = self.players[owner.index()];
        self.clear_unit_plans(&[id]);
        self.set_order(id, Order::IDLE);
        let _ = self.ecs.remove_one::<BeingCaptured>(entity);
        self.being_captured.retain(|unit| unit.0 != id);
        let _ = self.ecs.remove_one::<Paused>(entity);
        if self.ecs.remove_one::<super::components::SelfDestructing>(entity).is_ok() {
            self.self_destructing.retain(|unit| unit.0 != id);
        }
        if let Ok(mut factory) = self.ecs.get::<&mut Factory>(entity) {
            factory.queue.clear();
            factory.repeat = false;
            factory.progress = Res::ZERO;
            factory.rally = None;
        }
        if let Ok(mut queue) = self.ecs.get::<&mut MissileQueue>(entity) {
            (queue.ordered, queue.repeat, queue.progress) = (0, false, Res::ZERO);
        }
        {
            let mut stats = self.ecs.get::<&mut UnitStats>(entity).expect("units have stats");
            (stats.team, stats.owner) = (team, owner);
        }
        // Nobody keeps shooting at it: its new side would be shooting its own.
        for &(_, other) in &self.units {
            if let Ok(mut combat) = self.ecs.get::<&mut Combat>(other) {
                if combat.target == Some(id) {
                    combat.target = None;
                }
                if combat.forced_target == Some(id) {
                    combat.forced_target = None;
                }
            }
        }
        self.economy_dirty = true;
    }

    fn silo_is_full(&self, entity: hecs::Entity) -> bool {
        let Ok(blueprint) = self.ecs.get::<&Blueprinted>(entity) else {
            return false;
        };
        let limit = self.blueprints.get(blueprint.0).max_stock;
        let launcher = self.ecs.get::<&Launcher>(entity).ok().map(|launcher| launcher.stock);
        let stock = launcher.or_else(|| self.ecs.get::<&MissileDefense>(entity).ok().map(|defense| defense.stock)).unwrap_or(0);
        limit > 0 && stock >= limit
    }

    /// Where a factory's units go: its rally point, or else the middle of the map.
    fn bay_target(&self, rally: Option<Vec2Fp>) -> Vec2Fp {
        rally.unwrap_or_else(|| {
            let middle = fp_int(self.terrain.map_units() / 2);
            Vec2Fp::new(middle, middle)
        })
    }

    /// Which way what `factory` is building stands in its bay (`bay_heading`).
    pub(super) fn bay_heading_of(&self, factory: hecs::Entity, item: BlueprintId, center: Vec2Fp, rally: Option<Vec2Fp>) -> (i32, i32) {
        let on_water = self.ecs.get::<&Blueprinted>(factory).is_ok_and(|blueprint| self.blueprints.get(blueprint.0).on_water);
        let flies = self.blueprints.get(item).move_class() == super::components::MoveClass::Air;
        bay_heading(on_water, flies, center, self.bay_target(rally))
    }

    /// Where a factory sends what it makes: its own rally point, or else, while it helps
    /// another factory, that one's.
    pub(super) fn rally_of(&self, factory: &Factory) -> Option<Vec2Fp> {
        factory.rally.or_else(|| factory.assisting.and_then(|helped| self.factory_entity(helped)).and_then(|entity| self.ecs.get::<&Factory>(entity).ok().and_then(|factory| factory.rally)))
    }

    fn finish_factory_item(&mut self, entity: hecs::Entity, finished: BlueprintId, rally: Option<Vec2Fp>) {
        let unit = self.blueprints.get(finished);
        if unit.is_factory_upgrade() {
            // An upgrade: the same structure takes on its new stats, at the same share of health.
            let (power, max_health, vision) = (unit.build_power, unit.health, unit.vision);
            self.ecs.get::<&mut Blueprinted>(entity).expect("factories have blueprints").0 = finished;
            self.ecs.get::<&mut Factory>(entity).expect("work item checked the factory").power = power;
            self.ecs.get::<&mut UnitStats>(entity).expect("units have stats").vision = vision;
            let mut health = self.ecs.get::<&mut Health>(entity).expect("units have health");
            let share = i64::from(health.current.to_bits()) * i64::from(max_health.to_bits()) / i64::from(health.max.to_bits());
            health.current = Fp::from_bits(share as i32);
            health.max = max_health;
            return;
        }
        let center = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
        let factory_radius = self.ecs.get::<&UnitStats>(entity).expect("units have stats").radius;
        let reach = factory_radius + unit.radius + fp_int(6);
        let toward = self.bay_target(rally);
        let heading = self.bay_heading_of(entity, finished, center, rally);
        // Out the way it faces, unless that is blocked.
        let exit = exits_after(heading, center, toward)
            .into_iter()
            .map(|(x, y)| ((x, y), center + Vec2Fp::new(reach * x, reach * y)))
            .find(|(_, point)| self.terrain.in_bounds(*point) && self.terrain.passable_for(unit.move_class(), *point))
            .map(|(way, point)| (Some(way), point))
            .or_else(|| {
                super::flowfield::nearest_passable_cell_for(&self.terrain, unit.move_class(), center).map(|(x, y)| (None, cell_center(x as u32, y as u32, 1)))
            });
        let Some((way, exit)) = exit else {
            return;
        };
        // It is built in the bay, so it starts there. An aircraft lifts off and flies; anything
        // else drives out of the open end first (`LeavingFactory`), then heads for the rally.
        let flies = unit.move_class() == super::components::MoveClass::Air;
        let id = self.spawn_mobile_inner(finished, self.owner_of(entity), center, true);
        self.tally_built(self.find_unit(id).expect("just spawned").1);
        // It faces the way it stood in the bay, which is the way it leaves.
        let (x, y) = way.unwrap_or(heading);
        if let Ok(mut turning) = self.ecs.get::<&mut Turning>(self.find_unit(id).expect("just spawned").1) {
            turning.facing = Vec2Fp::new(fp_int(x), fp_int(y));
        }
        if flies {
            // With no rally point, it clears the pad for the next.
            self.assign_route(&[id], OrderKind::Move, rally.unwrap_or(exit), None);
        } else {
            let entity = self.find_unit(id).expect("just spawned").1;
            self.ecs.insert_one(entity, super::components::LeavingFactory { exit, rally }).expect("just spawned");
        }
    }

    /// Recalculates storage, income, and adjacency after a structure appears or disappears.
    fn recompute_economy(&mut self) {
        self.economy_dirty = false;
        for economy in &mut self.economies {
            economy.mass_capacity = economy.base_mass_capacity;
            economy.energy_capacity = economy.base_energy_capacity;
            economy.mass_income = Res::ZERO;
            economy.energy_income = Res::ZERO;
            economy.extractor_income = Res::ZERO;
            economy.extractor_upkeep = Res::ZERO;
        }
        let mut adjacency_updates = Vec::with_capacity(self.structures.len());
        let mut links = Vec::new();
        for &(id, entity) in &self.structures {
            if self.ecs.get::<&Construction>(entity).is_ok() {
                continue;
            }
            let blueprint = self.ecs.get::<&Blueprinted>(entity).expect("structures have blueprints").0;
            let footprint = *self.ecs.get::<&Footprint>(entity).expect("structures have footprints");
            let owner = self.owner_of(entity);
            let bonus = self.adjacency_of(id, blueprint, footprint, owner, &mut links);
            adjacency_updates.push((entity, bonus));
            let unit = self.blueprints.get(blueprint);
            // An extractor makes mass for energy, and a paused one makes nothing and needs nothing.
            let extractor = unit.mass_income > Res::ZERO && unit.upkeep > Res::ZERO;
            let paused = extractor && self.ecs.get::<&Paused>(entity).is_ok();
            let economy = &mut self.economies[owner.index()];
            economy.mass_capacity += unit.mass_storage;
            economy.energy_capacity += unit.energy_storage;
            if paused {
                continue;
            }
            let mass = Adjacency::more(unit.mass_income, bonus.mass_output_bonus);
            economy.mass_income += mass;
            economy.energy_income += Adjacency::more(unit.energy_income, bonus.energy_output_bonus);
            if extractor {
                economy.extractor_income += mass;
                economy.extractor_upkeep += Adjacency::less(unit.upkeep, bonus.upkeep_discount);
            }
        }
        links.sort_unstable();
        self.adjacency_links = links;
        for (entity, bonus) in adjacency_updates {
            *self.ecs.get::<&mut Adjacency>(entity).expect("structures have adjacency") = bonus;
        }
        // Commanders and field rigs make and store resources of their own.
        for &(_, entity) in &self.builders {
            let Ok(blueprint) = self.ecs.get::<&Blueprinted>(entity).map(|unit| unit.0) else {
                continue;
            };
            let unit = self.blueprints.get(blueprint);
            let stats = *self.ecs.get::<&UnitStats>(entity).expect("units have stats");
            let earns = unit.mass_income > Res::ZERO || unit.energy_income > Res::ZERO || unit.mass_storage > Res::ZERO || unit.energy_storage > Res::ZERO;
            if stats.is_structure || !(earns || self.ecs.get::<&super::components::Enhancements>(entity).is_ok()) || self.ecs.get::<&Construction>(entity).is_ok() {
                continue;
            }
            let effects = self.enhancement_effects(entity);
            let economy = &mut self.economies[stats.owner.index()];
            economy.mass_capacity += unit.mass_storage;
            economy.energy_capacity += unit.energy_storage;
            economy.mass_income += unit.mass_income + effects.mass_income;
            economy.energy_income += unit.energy_income + effects.energy_income;
        }
        for economy in &mut self.economies {
            economy.mass = economy.mass.min(economy.mass_capacity);
            economy.energy = economy.energy.min(economy.energy_capacity);
        }
    }

    /// Finds the finished, friendly structures touching a footprint's edges.
    /// Also adds to `links` each neighbor that gives this structure a bonus it uses, as (giver,
    /// receiver), for drawing.
    fn adjacency_of(&self, id: SimId, blueprint: BlueprintId, footprint: Footprint, owner: PlayerId, links: &mut Vec<(SimId, SimId)>) -> Adjacency {
        let unit = self.blueprints.get(blueprint);
        let Footprint { cell_x, cell_y, size } = footprint;
        let mut neighbors: Vec<SimId> = Vec::new();
        for offset in 0..size {
            let around = [
                (cell_x.wrapping_sub(1), cell_y + offset),
                (cell_x + size, cell_y + offset),
                (cell_x + offset, cell_y.wrapping_sub(1)),
                (cell_x + offset, cell_y + size),
            ];
            for (x, y) in around {
                let cells = self.terrain.cells_per_side() as u32;
                if x >= cells || y >= cells {
                    continue;
                }
                if let Some(&neighbor) = self.occupancy.get(&self.cell_index(x, y)) {
                    if neighbor != id && !neighbors.contains(&neighbor) {
                        neighbors.push(neighbor);
                    }
                }
            }
        }
        // Each finished neighbor of the same player gives its bonuses for this structure's size, and they add up.
        let size = unit.adjacency_size;
        let artillery = unit.weapon.is_some_and(|weapon| weapon.artillery);
        let mut adjacency = Adjacency::default();
        for neighbor in neighbors {
            let Some((_, entity)) = self.find_unit(neighbor) else {
                continue;
            };
            let same_owner = self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.owner == owner);
            if !same_owner || self.ecs.get::<&Construction>(entity).is_ok() {
                continue;
            }
            let other = self.blueprints.get(self.ecs.get::<&Blueprinted>(entity).expect("structures have blueprints").0);
            if let Some(giver) = other.adjacency_giver {
                let bonus = giver.bonus();
                // Only a bonus this structure has a use for counts as a link worth showing.
                let builds = unit.is_factory() || unit.build_power > Fp::ZERO;
                let upkeep = unit.upkeep > Res::ZERO || unit.shield.is_some();
                let used = (builds && (bonus.energy_active[size] != 0 || bonus.mass_active[size] != 0))
                    || (upkeep && bonus.upkeep[size] != 0)
                    || (unit.mass_income > Res::ZERO && bonus.mass_output[size] != 0)
                    || (unit.energy_income > Res::ZERO && bonus.energy_output[size] != 0)
                    || (artillery && (bonus.weapon_energy[size] != 0 || bonus.rate_of_fire[size] != 0));
                if used {
                    links.push((neighbor, id));
                }
                adjacency.energy_cost_discount += bonus.energy_active[size];
                adjacency.mass_cost_discount += bonus.mass_active[size];
                adjacency.upkeep_discount += bonus.upkeep[size];
                adjacency.mass_output_bonus += bonus.mass_output[size];
                adjacency.energy_output_bonus += bonus.energy_output[size];
                // Weapon energy and rate of fire only matter to artillery, as in the inspiration.
                if artillery {
                    adjacency.weapon_energy_discount += bonus.weapon_energy[size];
                    adjacency.reload_discount += bonus.rate_of_fire[size];
                }
            }
        }
        // A discount can never make something free.
        let most = (ADJACENCY_SCALE * 9 / 10) as i32;
        for discount in [&mut adjacency.energy_cost_discount, &mut adjacency.mass_cost_discount, &mut adjacency.upkeep_discount, &mut adjacency.weapon_energy_discount, &mut adjacency.reload_discount] {
            *discount = (*discount).min(most);
        }
        adjacency
    }

    /// Sends idle patrollers to their next waypoint. Idle engineers look for work first.
    fn step_patrols(&mut self) {
        for index in 0..self.patrols.len() {
            let (id, entity) = self.patrols[index];
            let is_idle = self.ecs.get::<&Order>(entity).expect("units have orders").kind == OrderKind::Idle;
            // An aircraft gone to refuel comes back to its patrol once it is done.
            if self.ecs.get::<&Flight>(entity).is_ok_and(|flight| flight.refit.is_some()) {
                continue;
            }
            let tasks = self.ecs.get::<&Builder>(entity).map_or(0, |builder| builder.tasks.len());
            let is_builder = self.ecs.get::<&Builder>(entity).is_ok();
            if tasks > 0 {
                continue;
            }
            let phase = self.ecs.get::<&UnitStats>(entity).map_or(0, |stats| stats.phase);
            // One after an intruder finishes with it before it looks for work.
            let attacking = self.ecs.get::<&Combat>(entity).is_ok_and(|combat| combat.forced_target.is_some() || combat.target.is_some());
            if is_builder && !attacking && phase.wrapping_add(self.current_tick).is_multiple_of(PATROL_SEARCH_INTERVAL) {
                if let Some(task) = self.find_patrol_work(entity) {
                    self.set_order(id, Order::IDLE);
                    self.ecs.get::<&mut Builder>(entity).expect("just checked").tasks.push(task);
                    continue;
                }
            }
            // A queued patrol waits for the moves ahead of it.
            if !is_idle || self.ecs.get::<&OrderQueue>(entity).is_ok_and(|queue| !queue.0.is_empty()) {
                continue;
            }
            let mut patrol = self.ecs.get::<&mut Patrol>(entity).expect("patrol list only holds patrols");
            let goal = patrol.points[patrol.next as usize];
            patrol.next = (patrol.next + 1) % patrol.points.len() as u32;
            drop(patrol);
            // Each leg is an attack-move: an enemy that comes within range is fought, and chased
            // until it is destroyed or out of sight, and then the unit goes on to the point it was
            // heading for (the design owner, 2026-11-28). An unarmed builder only walks.
            let armed = self.ecs.get::<&Combat>(entity).is_ok_and(|combat| combat.range > Fp::ZERO);
            let kind = if is_builder && !armed { OrderKind::Move } else { OrderKind::AttackMove };
            self.assign_route(&[id], kind, goal, None);
        }
    }

    /// Each factory helping another, with nothing of its own to build, takes the next item that
    /// one has not started and can build it itself, onto its own queue, in `SimId` order: off
    /// the other's queue, or, if that one repeats, to the back of it, so that its cycle goes on.
    /// One whose factory is gone, or no longer its team's, stops helping.
    fn step_factory_assists(&mut self) {
        for index in 0..self.factories.len() {
            let (_, entity) = self.factories[index];
            let Some(helped) = self.ecs.get::<&Factory>(entity).ok().and_then(|factory| factory.assisting.filter(|_| factory.queue.is_empty())) else {
                continue;
            };
            if self.ecs.get::<&Construction>(entity).is_ok() || self.ecs.get::<&Paused>(entity).is_ok() {
                continue;
            }
            let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;
            let other = self.factory_entity(helped).filter(|&other| self.ecs.get::<&UnitStats>(other).is_ok_and(|stats| stats.team == team));
            let Some(other) = other else {
                self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories").assisting = None;
                continue;
            };
            let builds = self.ecs.get::<&Blueprinted>(entity).map(|unit| self.blueprints.get(unit.0).builds.clone()).unwrap_or_default();
            let (queue, started, repeats) = {
                let factory = self.ecs.get::<&Factory>(other).expect("checked above");
                (factory.queue.clone(), factory.progress > Res::ZERO, factory.repeat)
            };
            // What it is building already stays with it.
            let first = usize::from(started);
            let taken = (first..queue.len()).find(|&at| {
                let item = queue[at];
                builds.contains(&item) && !self.blueprints.get(item).is_factory_upgrade() && self.factory_may_build(entity, item)
            });
            let Some(at) = taken else { continue };
            let item = queue[at];
            {
                let mut factory = self.ecs.get::<&mut Factory>(other).expect("checked above");
                factory.queue.remove(at);
                if repeats {
                    factory.queue.push(item);
                }
            }
            self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories").queue.push(item);
        }
    }

    /// Engineering stations look for work within their reach every so often while they have
    /// none, and give up assisting a factory once it has nothing left to make.
    fn step_stations(&mut self) {
        for index in 0..self.builders.len() {
            let (_, entity) = self.builders[index];
            let Ok(stats) = self.ecs.get::<&UnitStats>(entity).map(|stats| *stats) else {
                continue;
            };
            if !stats.is_structure || self.ecs.get::<&Construction>(entity).is_ok() || self.ecs.get::<&Paused>(entity).is_ok() {
                continue;
            }
            if !stats.phase.wrapping_add(self.current_tick).is_multiple_of(PATROL_SEARCH_INTERVAL) {
                continue;
            }
            let current = self.ecs.get::<&Builder>(entity).ok().and_then(|builder| builder.tasks.first().copied());
            if let Some(BuildTask::Assist { target }) = current {
                let idle_factory = self.find_unit(target).is_some_and(|(_, target)| {
                    self.ecs.get::<&Factory>(target).is_ok_and(|factory| factory.queue.is_empty()) || self.ecs.get::<&Paused>(target).is_ok()
                });
                if idle_factory {
                    self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders").tasks.clear();
                }
            }
            let has_work = self.ecs.get::<&Builder>(entity).is_ok_and(|builder| !builder.tasks.is_empty());
            if !has_work {
                if let Some(task) = self.find_station_work(entity) {
                    self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders").tasks.push(task);
                }
            }
        }
    }

    /// What a field workshop helps with: the nearest friendly construction site, factory
    /// at work, or upgrade within its reach, or failing that, the nearest damaged friend. Ties go
    /// to the lowest id.
    fn find_station_work(&self, entity: hecs::Entity) -> Option<BuildTask> {
        let here = self.ecs.get::<&Position>(entity).ok()?.0.xy();
        let team = self.ecs.get::<&UnitStats>(entity).ok()?.team;
        let range = self.ecs.get::<&Builder>(entity).ok()?.range;
        let mut best_build: Option<(FpWide, SimId, BuildTask)> = None;
        let mut best_repair: Option<(FpWide, SimId, BuildTask)> = None;
        let mut consider = |other: &GridEntry| {
            if other.entity == entity {
                return;
            }
            let position = Vec2Fp::new(Fp::from_bits(other.x), Fp::from_bits(other.y));
            let reach = range + Fp::from_bits(other.radius);
            let distance = here.distance_squared(&position);
            if distance > wide_mul(reach, reach) {
                return;
            }
            let paused = self.ecs.get::<&Paused>(other.entity).is_ok();
            let building = !paused
                && (self.ecs.get::<&Construction>(other.entity).is_ok()
                    || self.ecs.get::<&Upgrading>(other.entity).is_ok()
                    || self.ecs.get::<&Factory>(other.entity).is_ok_and(|factory| !factory.queue.is_empty()));
            let damaged = self.ecs.get::<&Health>(other.entity).is_ok_and(|health| health.current < health.max) && self.ecs.get::<&Construction>(other.entity).is_err();
            let better = |best: &Option<(FpWide, SimId, BuildTask)>| best.as_ref().is_none_or(|&(closest, id, _)| (distance, other.id) < (closest, id));
            if building && better(&best_build) {
                best_build = Some((distance, other.id, BuildTask::Assist { target: other.id }));
            } else if damaged && better(&best_repair) {
                best_repair = Some((distance, other.id, BuildTask::Repair { target: other.id }));
            }
        };
        let (x, y) = (here.x.to_bits(), here.y.to_bits());
        let search = range + Fp::from_bits(self.max_structure_radius().max(self.max_mobile_radius()));
        self.spatial_grid.for_each_candidate(Some(team), Layer::Structure, x, y, search.to_bits(), &mut consider);
        self.spatial_grid.for_each_candidate(Some(team), Layer::Mobile, x, y, search.to_bits(), &mut consider);
        best_build.or(best_repair).map(|(_, _, task)| task)
    }

    /// The nearest wreck, construction site, or damaged friend. Ties go to the lowest id.
    fn find_patrol_work(&self, entity: hecs::Entity) -> Option<BuildTask> {
        let here = self.ecs.get::<&Position>(entity).ok()?.0.xy();
        let team = self.ecs.get::<&UnitStats>(entity).ok()?.team;
        let radius = fp_int(PATROL_SEARCH_RADIUS_UNITS);
        let limit = wide_mul(radius, radius);
        let mut best = None;
        for &(id, wreck_entity) in &self.wrecks {
            let wreck = self.ecs.get::<&Wreck>(wreck_entity).ok()?;
            let distance = here.distance_squared(&wreck.position);
            if distance <= limit && best.is_none_or(|(closest, _)| distance < closest) && !self.wreck_in_the_air(wreck_entity) {
                best = Some((distance, BuildTask::Reclaim { target: id }));
            }
        }
        if let Some((_, task)) = best {
            return Some(task);
        }
        let mut consider = |other: &GridEntry| {
            let position = Vec2Fp::new(Fp::from_bits(other.x), Fp::from_bits(other.y));
            let distance = here.distance_squared(&position);
            if distance > limit || other.entity == entity {
                return;
            }
            let needs_work = self.ecs.get::<&Construction>(other.entity).is_ok();
            let damaged = self.ecs.get::<&Health>(other.entity).is_ok_and(|health| health.current < health.max);
            if (needs_work || damaged) && best.is_none_or(|(closest, _)| distance < closest) {
                let task = if needs_work { BuildTask::Assist { target: other.id } } else { BuildTask::Repair { target: other.id } };
                best = Some((distance, task));
            }
        };
        let (x, y) = (here.x.to_bits(), here.y.to_bits());
        self.spatial_grid.for_each_candidate(Some(team), Layer::Structure, x, y, radius.to_bits(), &mut consider);
        self.spatial_grid.for_each_candidate(Some(team), Layer::Mobile, x, y, radius.to_bits(), &mut consider);
        best.map(|(_, task)| task)
    }

    /// The pending orders of one team's units. A plan never reveals what the team cannot
    /// see: a step at a hidden position, such as a fogged attack target, is left out.
    pub(super) fn plans_for(&self, team: Team) -> Vec<UnitPlanView> {
        let mut plans = Vec::new();
        for &(id, entity) in &self.units {
            let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
            if stats.team != team || stats.is_structure {
                continue;
            }
            let mut steps = Vec::new();
            if let Ok(builder) = self.ecs.get::<&Builder>(entity) {
                for task in &builder.tasks {
                    if let Some(step) = self.task_step(task) {
                        steps.push(step);
                    }
                }
            }
            let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
            // A builder's route only leads to its first task, which is already listed.
            if steps.is_empty() && order.kind != OrderKind::Idle {
                steps.extend(self.order_step(&order));
            }
            // An aircraft on its way to refuel, or on the pad, or waiting for one.
            if let Some(staging) = self.ecs.get::<&Flight>(entity).ok().and_then(|flight| flight.refit) {
                if let Some(at) = self.unit_position(staging) {
                    steps.push(self.plan_step(PlanStepKind::Support, at.xy(), 0));
                }
            }
            if let Ok(queue) = self.ecs.get::<&OrderQueue>(entity) {
                steps.extend(queue.0.iter().filter_map(|order| self.order_step(order)));
            }
            if let Ok(patrol) = self.ecs.get::<&Patrol>(entity) {
                let count = patrol.points.len() as u32;
                for offset in 0..count {
                    let point = patrol.points[((patrol.next + offset) % count) as usize];
                    steps.push(self.plan_step(PlanStepKind::Patrol, point, 0));
                }
            }
            steps.retain(|step| {
                !self.config.fog_of_war || step.kind != PlanStepKind::Attack || self.visibility.is_visible(team, step.x, step.y)
            });
            if !steps.is_empty() {
                plans.push(UnitPlanView { id, steps });
            }
        }
        plans
    }

    /// The viewer's paused factories and sites, in `SimId` order.
    pub(super) fn paused_for(&self, team: Team) -> Vec<SimId> {
        self.units
            .iter()
            .filter(|&&(_, entity)| self.ecs.get::<&Paused>(entity).is_ok() && self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == team))
            .map(|&(id, _)| id)
            .collect()
    }

    /// The viewer's units with orders waiting, in `SimId` order. A unit that is not a builder
    /// shows its current walk first, so that it can be removed like any other.
    pub(super) fn build_queues_for(&self, team: Team) -> Vec<BuildQueueView> {
        let on_team = |entity: hecs::Entity| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == team);
        let mut queues: Vec<BuildQueueView> = self
            .builders
            .iter()
            .filter(|(_, entity)| on_team(*entity))
            .filter_map(|&(id, entity)| {
                let builder = self.ecs.get::<&Builder>(entity).ok()?;
                (!builder.tasks.is_empty()).then(|| BuildQueueView { id, tasks: builder.tasks.clone() })
            })
            .collect();
        for &(id, entity) in self.order_queues.iter().filter(|(_, entity)| on_team(*entity)) {
            let current = *self.ecs.get::<&Order>(entity).expect("units have orders");
            let waiting = self.ecs.get::<&OrderQueue>(entity).expect("queue list only holds queues");
            let walking = (current.kind != OrderKind::Idle).then_some(BuildTask::Walk { order: current, started: true });
            let tasks = walking.into_iter().chain(waiting.0.iter().map(|order| BuildTask::Walk { order: *order, started: false })).collect();
            queues.push(BuildQueueView { id, tasks });
        }
        queues.sort_unstable_by_key(|queue| queue.id);
        queues
    }

    /// The viewer's orders that can still be moved. Patrols repeat on their own, attacks and
    /// follow orders go wherever their target goes, and a site that has started stays put.
    pub(super) fn order_stops_for(&self, team: Team) -> Vec<OrderStopView> {
        let mut stops = Vec::new();
        for &(id, entity) in &self.units {
            let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
            if stats.team != team || stats.is_structure || self.ecs.get::<&Patrol>(entity).is_ok() {
                continue;
            }
            // Only a walk to a place can be moved: an attack, queued or not, goes where its
            // target goes, and shown with the others it read as a move to the player.
            let movable = |order: &Order| matches!(order.kind, OrderKind::Move | OrderKind::AttackMove) && !self.flow_field.is_following(order.route);
            let mut add = |task: BuildTask| {
                if let BuildTask::Walk { order, .. } = task {
                    if !movable(&order) {
                        return;
                    }
                }
                if let Some(step) = self.task_step(&task) {
                    stops.push(OrderStopView { unit: id, task, position: [step.x, step.y, step.z] });
                }
            };
            let tasks = self.ecs.get::<&Builder>(entity).map_or(0, |builder| builder.tasks.len());
            if let Ok(builder) = self.ecs.get::<&Builder>(entity) {
                for task in &builder.tasks {
                    if matches!(task, BuildTask::Walk { .. } | BuildTask::Build { site: None, .. }) {
                        add(*task);
                    }
                }
            }
            let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
            // A builder's route only leads to its first task, which is already listed.
            if tasks == 0 && order.kind != OrderKind::Idle {
                add(BuildTask::Walk { order, started: true });
            }
            if let Ok(queue) = self.ecs.get::<&OrderQueue>(entity) {
                for order in &queue.0 {
                    add(BuildTask::Walk { order: *order, started: false });
                }
            }
        }
        stops
    }

    /// What the viewer's structures and commander make and spend, in tenths per second.
    pub(super) fn rates_for(&self, team: Team) -> Vec<UnitRatesView> {
        let tenths_per_second = |per_tick: Res| (per_tick * TICKS_PER_SECOND * 10).round().to_num::<i32>();
        let efficiency = self.economies[team.index()].extractor_efficiency;
        let mut rates: Vec<UnitRatesView> = self
            .finished_earners(team)
            .filter_map(|(id, entity)| {
                let unit = self.blueprints.get(self.ecs.get::<&Blueprinted>(entity).ok()?.0);
                let adjacency = self.ecs.get::<&Adjacency>(entity).map_or(Adjacency::default(), |adjacency| *adjacency);
                let mut mass = Adjacency::more(unit.mass_income, adjacency.mass_output_bonus);
                // An extractor makes the share of its mass its team can power.
                if unit.mass_income > Res::ZERO && unit.upkeep > Res::ZERO {
                    mass = if self.ecs.get::<&Paused>(entity).is_ok() { Res::ZERO } else { mass * efficiency };
                }
                let spent = self.factory_spending.iter().find(|spending| spending.0 == id);
                Some(UnitRatesView {
                    id,
                    mass_income: tenths_per_second(mass),
                    energy_income: tenths_per_second(Adjacency::more(unit.energy_income, adjacency.energy_output_bonus)),
                    mass_use: spent.map_or(0, |spending| tenths_per_second(spending.1)),
                    energy_use: spent.map_or(0, |spending| tenths_per_second(spending.2)) + tenths_per_second(self.upkeep_of(entity, efficiency)),
                })
            })
            .collect();
        rates.sort_unstable_by_key(|rates| rates.id);
        rates
    }

    /// A team's finished structures, and its commander: what makes resources and pays upkeep.
    fn finished_earners(&self, team: Team) -> impl Iterator<Item = (SimId, hecs::Entity)> + '_ {
        let commander = self.commanders[team.index()].and_then(|id| self.find_unit(id).map(|(_, entity)| (id, entity)));
        self.structures
            .iter()
            .copied()
            .chain(commander)
            .filter(move |&(_, entity)| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == team) && self.ecs.get::<&Construction>(entity).is_err())
    }

    /// The energy a unit's upkeep takes a tick: a dome that is up, running intel and a cloak, and
    /// an extractor, which pays for the `efficiency` share of its mass its team can power.
    fn upkeep_of(&self, entity: hecs::Entity, efficiency: Res) -> Res {
        let Ok(blueprinted) = self.ecs.get::<&Blueprinted>(entity) else {
            return Res::ZERO;
        };
        let unit = self.blueprints.get(blueprinted.0);
        let adjacency = self.ecs.get::<&Adjacency>(entity).map_or(Adjacency::default(), |adjacency| *adjacency);
        let paused = self.ecs.get::<&Paused>(entity).is_ok();
        let extractor = self.extractor_upkeep(entity, efficiency);
        // A dome that is up costs its upkeep, less the discount from neighbors.
        let shield = self.ecs.get::<&Shield>(entity).ok().filter(|shield| shield.is_up() && !paused).map_or(Res::ZERO, |shield| Adjacency::less(shield.upkeep, adjacency.upkeep_discount));
        // So does running intel, and a cloak.
        let intel = self.ecs.get::<&Intel>(entity).ok().map_or(Res::ZERO, |intel| {
            let running = if intel.running { Adjacency::less(unit.upkeep, adjacency.upkeep_discount) } else { Res::ZERO };
            running + if intel.cloaked { unit.cloak_upkeep.unwrap_or(Res::ZERO) } else { Res::ZERO }
        });
        extractor + shield + intel
    }

    /// The energy an extractor takes a tick to run at the `efficiency` share its team can power.
    /// Nothing for anything else, or for one that is paused.
    fn extractor_upkeep(&self, entity: hecs::Entity, efficiency: Res) -> Res {
        let Ok(blueprinted) = self.ecs.get::<&Blueprinted>(entity) else {
            return Res::ZERO;
        };
        let unit = self.blueprints.get(blueprinted.0);
        if unit.mass_income == Res::ZERO || unit.upkeep == Res::ZERO || self.ecs.get::<&Paused>(entity).is_ok() {
            return Res::ZERO;
        }
        let discount = self.ecs.get::<&Adjacency>(entity).map_or(0, |adjacency| adjacency.upkeep_discount);
        Adjacency::less(unit.upkeep, discount) * efficiency
    }

    /// What each of a team's units would spend this tick at full speed, in tenths a second: its
    /// share of each job it puts build power into, by how much of the job's power is its, and the
    /// upkeep it paid for its shield, intel, cloak, stealth, jamming, or a teleport, mobile units'
    /// as well as structures', and an extractor's in full. Units spending nothing are left out.
    pub(super) fn spending_for(&self, team: Team) -> Vec<UnitSpendingView> {
        let tenths_per_second = |per_tick: Res| i64::from((per_tick * TICKS_PER_SECOND * 10).round().to_num::<i32>());
        let mut by_unit: BTreeMap<SimId, (i64, i64)> = BTreeMap::new();
        for &(target, kind, source, power) in &self.work_sources {
            let Some((_, entity)) = self.find_unit(source) else { continue };
            if self.ecs.get::<&UnitStats>(entity).map_or(true, |stats| stats.team != team) {
                continue;
            }
            let Ok(at) = self.work_demand.binary_search_by(|job| (job.0, job.1).cmp(&(target, kind))) else { continue };
            let (_, _, mass, energy, total) = self.work_demand[at];
            if total <= Fp::ZERO {
                continue;
            }
            let share = |amount: Res| tenths_per_second(amount) * i64::from(power.to_bits()) / i64::from(total.to_bits());
            let spent = by_unit.entry(source).or_default();
            spent.0 += share(mass);
            spent.1 += share(energy);
        }
        // Until 2026-11-20 only structures' and the commander's upkeep was counted here, so mobile
        // shields and cloaks spent energy the list did not show.
        let mut paid: BTreeMap<SimId, Res> = BTreeMap::new();
        for &(id, cost) in &self.upkeep_paid {
            *paid.entry(id).or_insert(Res::ZERO) += cost;
        }
        for (id, cost) in paid {
            let ours = self.find_unit(id).is_some_and(|(_, entity)| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == team));
            if ours {
                by_unit.entry(id).or_default().1 += tenths_per_second(cost);
            }
        }
        for (id, entity) in self.finished_earners(team) {
            let upkeep = tenths_per_second(self.extractor_upkeep(entity, Res::ONE));
            if upkeep > 0 {
                by_unit.entry(id).or_default().1 += upkeep;
            }
        }
        by_unit
            .into_iter()
            .filter(|&(_, (mass, energy))| mass > 0 || energy > 0)
            .map(|(id, (mass, energy))| UnitSpendingView { id, mass: i32::try_from(mass).unwrap_or(i32::MAX), energy: i32::try_from(energy).unwrap_or(i32::MAX) })
            .collect()
    }

    /// A team's mobile builders with nothing to do: no order, no work, nothing queued, not on
    /// patrol, and not carried or still leaving their factory. Only its first player's, the one
    /// a person plays, as allies' are not theirs to order. Not the commander, which the quick
    /// select bar has a square of its own for.
    pub(super) fn idle_engineers(&self, team: Team) -> Vec<SimId> {
        let player = self.first_player(team);
        let mut idle: Vec<SimId> = self
            .builders
            .iter()
            .filter(|&&(_, entity)| {
                self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == team && stats.owner == player && !stats.is_structure)
                    && self.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| !self.blueprints.get(unit.0).is_commander())
                    && self.ecs.get::<&Builder>(entity).is_ok_and(|builder| builder.tasks.is_empty())
                    && self.ecs.get::<&Order>(entity).is_ok_and(|order| order.kind == OrderKind::Idle)
                    && self.ecs.get::<&OrderQueue>(entity).map_or(true, |queue| queue.0.is_empty())
                    && self.ecs.get::<&Patrol>(entity).is_err()
                    && self.ecs.get::<&Construction>(entity).is_err()
                    && self.ecs.get::<&super::components::Carried>(entity).is_err()
                    && self.ecs.get::<&super::components::LeavingFactory>(entity).is_err()
            })
            .map(|&(id, _)| id)
            .collect();
        idle.sort_unstable();
        idle
    }

    /// A team's finished factories with nothing queued and no other factory to help. A missile
    /// launcher is not one: with nothing queued, it is ready with what it has. Only its first
    /// player's, the one a person plays: an ally's idle factory is not theirs to fill.
    pub(super) fn idle_factories(&self, team: Team) -> Vec<SimId> {
        let player = self.first_player(team);
        let makes_units = |entity: hecs::Entity| {
            self.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| self.blueprints.get(unit.0).builds.iter().any(|&item| self.blueprints.get(item).class != UnitClass::Ammo))
        };
        let mut idle: Vec<SimId> = self
            .factories
            .iter()
            .filter(|&&(_, entity)| {
                self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == team && stats.owner == player)
                    && self.ecs.get::<&Construction>(entity).is_err()
                    && makes_units(entity)
                    && self.ecs.get::<&Factory>(entity).is_ok_and(|factory| factory.queue.is_empty() && factory.assisting.is_none())
            })
            .map(|&(id, _)| id)
            .collect();
        idle.sort_unstable();
        idle
    }

    /// This tick's work, limited to what `seen` allows. A team with nothing to spend is
    /// not building anything, however hard its builders are trying.
    pub(super) fn work_link_views(&self, seen: impl Fn(Team, i32, i32) -> bool) -> Vec<WorkLinkView> {
        if self.match_result.is_some() {
            return Vec::new();
        }
        self.work_links
            .iter()
            .filter_map(|link| {
                let (_, builder) = self.find_unit(link.builder)?;
                let stats = *self.ecs.get::<&UnitStats>(builder).ok()?;
                let (owner, team) = (stats.owner, stats.team);
                if !link.reclaim && self.economies[owner.index()].satisfaction == Res::ZERO {
                    return None;
                }
                let (place, z) = if link.reclaim {
                    let index = self.wrecks.binary_search_by_key(&link.target, |wreck| wreck.0).ok()?;
                    let wreck_entity = self.wrecks[index].1;
                    let wreck = *self.ecs.get::<&Wreck>(wreck_entity).ok()?;
                    (wreck.position, self.wreck_height(wreck_entity, &wreck))
                } else {
                    let (_, target) = self.find_unit(link.target)?;
                    let radius = self.ecs.get::<&UnitStats>(target).ok()?.radius;
                    let place = self.ecs.get::<&Position>(target).ok()?.0.xy();
                    (place, self.terrain.height_at(place) + radius / 2)
                };
                let here = self.ecs.get::<&Position>(builder).ok()?.0;
                let (x, y) = (place.x.to_bits(), place.y.to_bits());
                if !seen(team, here.x.to_bits(), here.y.to_bits()) || !seen(team, x, y) {
                    return None;
                }
                Some(WorkLinkView { builder: link.builder, target: [x, y, z.to_bits()], reclaim: link.reclaim })
            })
            .collect()
    }

    fn order_step(&self, order: &Order) -> Option<PlanStep> {
        let goal = order.slot.or_else(|| self.flow_field.goal(order.route))?;
        let kind = match order.kind {
            OrderKind::AttackMove => PlanStepKind::AttackMove,
            // An attack on a unit follows it. One that does not is aimed at the ground.
            OrderKind::Attack if self.flow_field.is_following(order.route) => PlanStepKind::Attack,
            OrderKind::Attack => PlanStepKind::AttackGround,
            OrderKind::Move | OrderKind::Idle => PlanStepKind::Move,
            OrderKind::Refit => PlanStepKind::Support,
        };
        Some(self.plan_step(kind, goal, 0))
    }

    fn plan_step(&self, kind: PlanStepKind, point: Vec2Fp, pending_width: i32) -> PlanStep {
        PlanStep {
            kind,
            x: point.x.to_bits(),
            y: point.y.to_bits(),
            z: self.terrain.height_at(point).to_bits(),
            pending_width,
        }
    }

    fn task_step(&self, task: &BuildTask) -> Option<PlanStep> {
        let unit_point = |target: SimId| {
            let (_, entity) = self.find_unit(target)?;
            Some(self.ecs.get::<&Position>(entity).ok()?.0.xy())
        };
        match *task {
            BuildTask::Build { blueprint, cell_x, cell_y, site } => {
                let size = u32::from(self.blueprints.get(blueprint).footprint);
                let width = if site.is_none() { fp_int(size as i32 * TERRAIN_CELL_UNITS).to_bits() } else { 0 };
                Some(self.plan_step(PlanStepKind::Build, cell_center(cell_x, cell_y, size), width))
            }
            BuildTask::Assist { target } | BuildTask::Repair { target } | BuildTask::Capture { target } | BuildTask::Finish { target, .. } => {
                Some(self.plan_step(PlanStepKind::Support, unit_point(target)?, 0))
            }
            BuildTask::Walk { order, .. } => self.order_step(&order),
            BuildTask::Reclaim { target } => {
                let index = self.wrecks.binary_search_by_key(&target, |wreck| wreck.0).ok()?;
                let position = self.ecs.get::<&Wreck>(self.wrecks[index].1).ok()?.position;
                Some(self.plan_step(PlanStepKind::Support, position, 0))
            }
        }
    }

    /// Hashes the parts only some units have. A tag byte keeps "absent" distinct from zero.
    pub(super) fn hash_unit_extras(&self, entity: hecs::Entity, hasher: &mut impl Hasher) {
        if let Ok(blueprint) = self.ecs.get::<&Blueprinted>(entity) {
            hasher.write(&[1]);
            hasher.write(&blueprint.0 .0.to_le_bytes());
        }
        if let Ok(construction) = self.ecs.get::<&Construction>(entity) {
            hasher.write(&[2]);
            hasher.write(&construction.progress.to_bits().to_le_bytes());
        }
        if let Ok(footprint) = self.ecs.get::<&Footprint>(entity) {
            hasher.write(&[3]);
            for value in [footprint.cell_x, footprint.cell_y, footprint.size] {
                hasher.write(&value.to_le_bytes());
            }
        }
        if let Ok(adjacency) = self.ecs.get::<&Adjacency>(entity) {
            hasher.write(&[4]);
            for value in [adjacency.mass_output_bonus, adjacency.energy_output_bonus, adjacency.energy_cost_discount, adjacency.mass_cost_discount, adjacency.upkeep_discount] {
                hasher.write(&value.to_le_bytes());
            }
            // Only for structures that have them, so that checksums from before artillery still hold.
            if adjacency.weapon_energy_discount != 0 || adjacency.reload_discount != 0 {
                hasher.write(&[1]);
                hasher.write(&adjacency.weapon_energy_discount.to_le_bytes());
                hasher.write(&adjacency.reload_discount.to_le_bytes());
            }
        }
        if let Ok(builder) = self.ecs.get::<&Builder>(entity) {
            hasher.write(&[5]);
            hasher.write(&builder.power.to_bits().to_le_bytes());
            hasher.write(&builder.range.to_bits().to_le_bytes());
            // Only for builders with arms to reach out, so that checksums without engineers hold.
            if builder.arm_ticks > 0 {
                hasher.write(&[builder.arms]);
            }
            if let Some((target, post)) = builder.post {
                hasher.write(&target.0.to_le_bytes());
                hasher.write(&post.x.to_bits().to_le_bytes());
                hasher.write(&post.y.to_bits().to_le_bytes());
            }
            for task in &builder.tasks {
                let (kind, first, second, third, fourth) = match *task {
                    BuildTask::Build { blueprint, cell_x, cell_y, site } => {
                        (0u8, u32::from(blueprint.0), cell_x, cell_y, site.map_or(u32::MAX, |site| site.0))
                    }
                    BuildTask::Assist { target } => (1, target.0, 0, 0, 0),
                    BuildTask::Reclaim { target } => (2, target.0, 0, 0, 0),
                    BuildTask::Repair { target } => (3, target.0, 0, 0, 0),
                    BuildTask::Capture { target } => (5, target.0, 0, 0, 0),
                    BuildTask::Finish { target, job } => {
                        let (stage, progress) = match job {
                            FinishJob::Unseen => (0, 0),
                            FinishJob::Work => (1, 0),
                            FinishJob::Item { progress } => (2, progress),
                        };
                        (6, target.0, stage, progress as u32, (progress >> 32) as u32)
                    }
                    BuildTask::Walk { order, started } => {
                        hash_slot(hasher, order.slot);
                        (4, order.route, u32::from(started), order.slot_ticks, order.kind as u32)
                    }
                };
                hasher.write(&[kind]);
                for value in [first, second, third, fourth] {
                    hasher.write(&value.to_le_bytes());
                }
            }
        }
        if let Ok(factory) = self.ecs.get::<&Factory>(entity) {
            hasher.write(&[6, u8::from(factory.repeat)]);
            hasher.write(&factory.power.to_bits().to_le_bytes());
            hasher.write(&factory.progress.to_bits().to_le_bytes());
            for item in &factory.queue {
                hasher.write(&item.0.to_le_bytes());
            }
            if let Some(rally) = factory.rally {
                hasher.write(&rally.x.to_bits().to_le_bytes());
                hasher.write(&rally.y.to_bits().to_le_bytes());
            }
            if let Some(helped) = factory.assisting {
                hasher.write(&[7]);
                hasher.write(&helped.0.to_le_bytes());
            }
        }
        if let Ok(queue) = self.ecs.get::<&MissileQueue>(entity) {
            hasher.write(&[41, u8::from(queue.repeat)]);
            hasher.write(&queue.power.to_bits().to_le_bytes());
            hasher.write(&queue.missile.0.to_le_bytes());
            hasher.write(&queue.ordered.to_le_bytes());
            hasher.write(&queue.progress.to_bits().to_le_bytes());
        }
        if self.ecs.get::<&Paused>(entity).is_ok() {
            hasher.write(&[11]);
        }
        if let Ok(weapon) = self.ecs.get::<&DischargeWeapon>(entity) {
            hasher.write(&[12]);
            hasher.write(&weapon.ticks_until_ready.to_le_bytes());
        }
        if let Ok(order) = self.ecs.get::<&DischargeOrder>(entity) {
            hasher.write(&[13]);
            hasher.write(&order.target.0.to_le_bytes());
        }
        if let Ok(damage) = self.ecs.get::<&super::components::VetDamage>(entity) {
            hasher.write(&[40]);
            hasher.write(&damage.total.to_bits().to_le_bytes());
            for (attacker, dealt) in &damage.by {
                hasher.write(&attacker.0.to_le_bytes());
                hasher.write(&dealt.to_bits().to_le_bytes());
            }
        }
        if let Ok(veterancy) = self.ecs.get::<&Veterancy>(entity) {
            hasher.write(&[14, veterancy.rank]);
            hasher.write(&veterancy.experience.to_bits().to_le_bytes());
        }
        if let Ok(turret) = self.ecs.get::<&Turret>(entity) {
            hasher.write(&[10]);
            hasher.write(&turret.facing.x.to_bits().to_le_bytes());
            hasher.write(&turret.facing.y.to_bits().to_le_bytes());
            hasher.write(&turret.elevation.x.to_bits().to_le_bytes());
            hasher.write(&turret.elevation.y.to_bits().to_le_bytes());
        }
        if let Ok(turning) = self.ecs.get::<&Turning>(entity) {
            hasher.write(&[9]);
            hasher.write(&turning.facing.x.to_bits().to_le_bytes());
            hasher.write(&turning.facing.y.to_bits().to_le_bytes());
        }
        if let Ok(queue) = self.ecs.get::<&OrderQueue>(entity) {
            hasher.write(&[8]);
            for order in &queue.0 {
                hasher.write(&[order.kind as u8]);
                hasher.write(&order.route.to_le_bytes());
                hasher.write(&order.slot_ticks.to_le_bytes());
                hasher.write(&[u8::from(order.settles)]);
                hash_slot(hasher, order.slot);
                // Nothing without a facing, so that checksums from before it still hold.
                if let Some(face) = order.face {
                    hasher.write(&[1]);
                    hash_slot(hasher, Some(face));
                }
            }
        }
        if let Ok(intel) = self.ecs.get::<&Intel>(entity) {
            hasher.write(&[19, u8::from(intel.running), u8::from(intel.cloak_on), u8::from(intel.cloaked)]);
            if intel.stealthed || intel.jamming {
                hasher.write(&[1, u8::from(intel.jamming)]);
            }
        }
        self.hash_enhancement_state(entity, hasher);
        if let Ok(capture) = self.ecs.get::<&BeingCaptured>(entity) {
            hasher.write(&[24]);
            hasher.write(&capture.progress.to_bits().to_le_bytes());
        }
        if let Ok(flight) = self.ecs.get::<&Flight>(entity) {
            hasher.write(&[25, u8::from(flight.breaking_off), u8::from(flight.docked), flight.pad, flight.size, u8::from(flight.hovers)]);
            for value in [flight.elevation, flight.altitude, flight.speed] {
                hasher.write(&value.to_bits().to_le_bytes());
            }
            for value in [flight.fuel, flight.max_fuel, flight.refit.map_or(u32::MAX, |staging| staging.0), flight.hovering_since, flight.waiting_since] {
                hasher.write(&value.to_le_bytes());
            }
            hasher.write(&flight.break_off.to_bits().to_le_bytes());
            hasher.write(&flight.breaking_off_ticks.to_le_bytes());
            if let Some(spot) = flight.spot {
                hasher.write(&[26]);
                for value in [spot.x, spot.y] {
                    hasher.write(&value.to_bits().to_le_bytes());
                }
            }
            if let Some(landing) = flight.move_landing {
                hasher.write(&[landing as u8]);
            }
        }
        if let Ok(anti_air) = self.ecs.get::<&AntiAir>(entity) {
            hasher.write(&[26, u8::from(anti_air.also_ground)]);
        }
        if self.ecs.get::<&BombBay>(entity).is_ok() {
            hasher.write(&[27]);
        }
        if self.ecs.get::<&super::components::Torpedo>(entity).is_ok() {
            hasher.write(&[30]);
        }
        if let Ok(extras) = self.ecs.get::<&super::components::ExtraWeapons>(entity) {
            hasher.write(&[29]);
            for weapon in &extras.0 {
                hasher.write(&weapon.ticks_until_ready.to_le_bytes());
                hasher.write(&weapon.target.map_or(u32::MAX, |target| target.0).to_le_bytes());
                // Only for a weapon that fires volleys, so that checksums from before them hold.
                if let Some(salvo) = weapon.salvo {
                    hasher.write(&[1]);
                    hasher.write(&salvo.fired.to_le_bytes());
                    hasher.write(&salvo.next_volley.to_le_bytes());
                }
                // Only while one is passed over, so that checksums from before it hold.
                for (target, until) in weapon.blocked.0.into_iter().flatten() {
                    hasher.write(&[2]);
                    hasher.write(&target.0.to_le_bytes());
                    hasher.write(&until.to_le_bytes());
                }
                if let Some(turret) = weapon.turret {
                    hasher.write(&turret.facing.x.to_bits().to_le_bytes());
                    hasher.write(&turret.facing.y.to_bits().to_le_bytes());
                    hasher.write(&turret.elevation.x.to_bits().to_le_bytes());
                    hasher.write(&turret.elevation.y.to_bits().to_le_bytes());
                }
            }
        }
        if let Ok(salvo) = self.ecs.get::<&super::components::Salvo>(entity) {
            hasher.write(&[66]);
            hasher.write(&salvo.fired.to_le_bytes());
            hasher.write(&salvo.next_volley.to_le_bytes());
        }
        if let Ok(artillery) = self.ecs.get::<&super::components::Artillery>(entity) {
            hasher.write(&[28]);
            hasher.write(&artillery.min_range.to_bits().to_le_bytes());
            hasher.write(&artillery.spread.to_bits().to_le_bytes());
            hasher.write(&artillery.energy_per_shot.to_bits().to_le_bytes());
        }
        if let Ok(setup) = self.ecs.get::<&super::components::Setup>(entity) {
            hasher.write(&[65]);
            hasher.write(&setup.remaining.to_le_bytes());
        }
        if let Ok(upgrading) = self.ecs.get::<&Upgrading>(entity) {
            hasher.write(&[18]);
            hasher.write(&upgrading.into.0.to_le_bytes());
            hasher.write(&upgrading.progress.to_bits().to_le_bytes());
        }
        if let Ok(launcher) = self.ecs.get::<&Launcher>(entity) {
            hasher.write(&[16, u8::from(launcher.strategic)]);
            hasher.write(&launcher.cruise_height.to_bits().to_le_bytes());
            hasher.write(&launcher.stock.to_le_bytes());
            if launcher.inner_radius > Fp::ZERO {
                hasher.write(&launcher.inner_radius.to_bits().to_le_bytes());
                hasher.write(&launcher.inner_damage.to_bits().to_le_bytes());
            }
            if launcher.automatic {
                hasher.write(&[1]);
            }
        }
        if let Ok(defense) = self.ecs.get::<&MissileDefense>(entity) {
            hasher.write(&[17, u8::from(defense.strategic)]);
            hasher.write(&defense.range.to_bits().to_le_bytes());
            for value in [defense.reload_ticks, defense.ticks_until_ready[0], defense.stock] {
                hasher.write(&value.to_le_bytes());
            }
            // Further mounts only, so that checksums from before each had its own reload hold.
            for value in &defense.ticks_until_ready[1..usize::from(defense.mounts.max(1))] {
                hasher.write(&value.to_le_bytes());
            }
        }
        if let Ok(defense) = self.ecs.get::<&super::components::TorpedoDefense>(entity) {
            hasher.write(&[31]);
            hasher.write(&defense.ticks_until_ready.to_le_bytes());
        }
        if let Ok(shield) = self.ecs.get::<&Shield>(entity) {
            hasher.write(&[15]);
            for value in [shield.radius, shield.height, shield.health, shield.max_health, shield.regen_per_tick] {
                hasher.write(&value.to_bits().to_le_bytes());
            }
            hasher.write(&shield.recharging.to_le_bytes());
            hasher.write(&shield.recharge_ticks.to_le_bytes());
            hasher.write(&shield.upkeep.to_bits().to_le_bytes());
        }
        // §12's status effects and tractor beams, only for the units that have them.
        if let Ok(stunned) = self.ecs.get::<&super::components::Stunned>(entity) {
            hasher.write(&[32]);
            hasher.write(&stunned.ticks_left.to_le_bytes());
        }
        if let Ok(held) = self.ecs.get::<&super::components::Held>(entity) {
            hasher.write(&[33]);
            hasher.write(&held.by.0.to_le_bytes());
            hasher.write(&held.ticks_left.to_le_bytes());
        }
        if let Ok(beam) = self.ecs.get::<&super::components::TractorBeam>(entity) {
            hasher.write(&[34]);
            hasher.write(&beam.crush_ticks.to_le_bytes());
            hasher.write(&beam.holding.map_or(u32::MAX, |id| id.0).to_le_bytes());
        }
        if let Ok(weapon) = self.ecs.get::<&super::components::StunWeapon>(entity) {
            hasher.write(&[35]);
            hasher.write(&weapon.0.to_le_bytes());
        }
        if let Ok(transport) = self.ecs.get::<&super::components::Transport>(entity) {
            hasher.write(&[62]);
            hasher.write(&(transport.cargo.len() as u64).to_le_bytes());
            for id in &transport.cargo {
                hasher.write(&id.0.to_le_bytes());
            }
            if let Some((point, route)) = transport.unload {
                hasher.write(&point.x.to_bits().to_le_bytes());
                hasher.write(&point.y.to_bits().to_le_bytes());
                hasher.write(&route.to_le_bytes());
            }
        }
        if let Ok(boarding) = self.ecs.get::<&super::components::Boarding>(entity) {
            hasher.write(&[63]);
            hasher.write(&boarding.transport.0.to_le_bytes());
            hasher.write(&boarding.route.to_le_bytes());
        }
        if let Ok(carried) = self.ecs.get::<&super::components::Carried>(entity) {
            hasher.write(&[64]);
            hasher.write(&carried.transport.0.to_le_bytes());
            hasher.write(&carried.lists.to_le_bytes());
        }
        if let Ok(leaving) = self.ecs.get::<&super::components::LeavingFactory>(entity) {
            hasher.write(&[61]);
            hasher.write(&leaving.exit.x.to_bits().to_le_bytes());
            hasher.write(&leaving.exit.y.to_bits().to_le_bytes());
            if let Some(rally) = leaving.rally {
                hasher.write(&rally.x.to_bits().to_le_bytes());
                hasher.write(&rally.y.to_bits().to_le_bytes());
            }
        }
        if let Ok(patrol) = self.ecs.get::<&Patrol>(entity) {
            hasher.write(&[7]);
            hasher.write(&patrol.next.to_le_bytes());
            for point in &patrol.points {
                hasher.write(&point.x.to_bits().to_le_bytes());
                hasher.write(&point.y.to_bits().to_le_bytes());
            }
        }
    }
}

fn hash_slot(hasher: &mut impl Hasher, slot: Option<Vec2Fp>) {
    if let Some(slot) = slot {
        hasher.write(&slot.x.to_bits().to_le_bytes());
        hasher.write(&slot.y.to_bits().to_le_bytes());
    }
}

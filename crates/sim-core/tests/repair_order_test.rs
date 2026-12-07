//! The player's Repair order (`SimCommand::Finish`): builders help finish the one thing a
//! target is making or mending, then stop, where Assist stays with the target and helps whatever
//! it starts next (Cody, 2026-12-07).

use sim_core::math::fp::{fp_int, Vec2Fp};
use sim_core::sim::blueprints::Res;
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{BuildTask, Builder, Construction, Factory, Health, SimId, Team};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::world::SimWorld;

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

fn rich_world() -> SimWorld {
    let config = SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    for economy in &mut world.economies {
        for value in [&mut economy.base_mass_capacity, &mut economy.mass_capacity, &mut economy.mass] {
            *value = Res::from_num(100_000);
        }
        for value in [&mut economy.base_energy_capacity, &mut economy.energy_capacity, &mut economy.energy] {
            *value = Res::from_num(5_000_000);
        }
    }
    world
}

fn tasks(world: &SimWorld, id: SimId) -> Vec<BuildTask> {
    world.unit_entity(id).map_or_else(Vec::new, |entity| world.ecs.get::<&Builder>(entity).unwrap().tasks.clone())
}

fn site_of(world: &SimWorld, id: SimId) -> Option<SimId> {
    match tasks(world, id).first() {
        Some(BuildTask::Build { site, .. }) => *site,
        _ => None,
    }
}

fn under_construction(world: &SimWorld, site: SimId) -> bool {
    world.unit_entity(site).is_some_and(|entity| world.ecs.get::<&Construction>(entity).is_ok())
}

fn queue_len(world: &SimWorld, factory: SimId) -> usize {
    world.ecs.get::<&Factory>(world.unit_entity(factory).unwrap()).unwrap().queue.len()
}

fn helping(world: &SimWorld, builder: SimId) -> bool {
    world.snapshot().work_links.iter().any(|link| link.builder == builder)
}

fn run_until(world: &mut SimWorld, ticks: u32, mut done: impl FnMut(&SimWorld) -> bool) -> bool {
    for _ in 0..ticks {
        if done(world) {
            return true;
        }
        world.advance_tick(&[]);
    }
    done(world)
}

/// On a factory, Repair helps with the item in production and stops when it is made; Assist,
/// given at the same time to another engineer, is still helping with the next one.
#[test]
fn repair_on_a_factory_finishes_its_current_item_and_stops() {
    let mut world = rich_world();
    let factory = world.spawn_finished_structure(world.blueprints.id("land_factory_t1"), Team::Blue, 50, 50).unwrap();
    let repairer = world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, point(1_000, 1_100));
    let assister = world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, point(1_040, 1_100));
    let tank = world.blueprints.id("t1_medium_tank");
    world.advance_tick(&[
        SimCommand::QueueUnit { factory, blueprint: tank, count: 3 },
        SimCommand::Finish { units: vec![repairer], target: factory },
        SimCommand::Assist { units: vec![assister], target: factory },
    ]);
    assert!(run_until(&mut world, 600, |world| helping(world, repairer)), "the repairer should help build the tank");
    assert!(run_until(&mut world, 3_000, |world| queue_len(world, factory) == 2), "the first tank should be made");
    world.advance_tick(&[]);
    world.advance_tick(&[]);
    assert!(tasks(&world, repairer).is_empty(), "the repairer stops once the tank is made: {:?}", tasks(&world, repairer));
    assert!(!helping(&world, repairer));
    assert_eq!(tasks(&world, assister), [BuildTask::Assist { target: factory }], "the assister stays on the factory");
    assert!(helping(&world, assister), "and helps with the next tank");
}

/// On a builder, Repair helps finish the structure it is building now, not the one it has queued
/// after it; Assist goes on to the next.
#[test]
fn repair_on_a_builder_finishes_its_current_site_only() {
    let mut world = rich_world();
    let commander = world.spawn_mobile(world.blueprints.id("command_rig"), Team::Blue, point(1_000, 1_000));
    let repairer = world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, point(1_000, 1_060));
    let assister = world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, point(1_040, 1_060));
    let (generator, storage) = (world.blueprints.id("power_generator"), world.blueprints.id("energy_storage"));
    world.advance_tick(&[
        SimCommand::Build { units: vec![commander], blueprint: generator, cell_x: 60, cell_y: 50, queued: false },
        SimCommand::Build { units: vec![commander], blueprint: storage, cell_x: 60, cell_y: 56, queued: true },
    ]);
    assert!(run_until(&mut world, 600, |world| site_of(world, commander).is_some()), "the commander should start the generator");
    let first = site_of(&world, commander).unwrap();
    world.advance_tick(&[SimCommand::Finish { units: vec![repairer], target: commander }, SimCommand::Assist { units: vec![assister], target: commander }]);
    assert!(run_until(&mut world, 300, |world| helping(world, repairer)), "the repairer should help with the generator");
    assert!(run_until(&mut world, 5_000, |world| !under_construction(world, first)), "the generator should be finished");
    assert!(run_until(&mut world, 600, |world| site_of(world, commander).is_some_and(|site| site != first)), "the commander goes on to the storage");
    for _ in 0..20 {
        world.advance_tick(&[]);
    }
    assert!(tasks(&world, repairer).is_empty(), "the repairer stops with the generator built: {:?}", tasks(&world, repairer));
    assert!(!helping(&world, repairer));
    assert!(helping(&world, assister), "the assister goes on to the storage");
}

/// On a damaged unit, Repair mends it to full health and stops; on a site, it builds it up and
/// stops.
#[test]
fn repair_mends_a_damaged_unit_and_builds_up_a_site() {
    let mut world = rich_world();
    let repairer = world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, point(1_000, 1_000));
    let tank = world.spawn_mobile(world.blueprints.id("t1_medium_tank"), Team::Blue, point(1_040, 1_000));
    {
        let mut health = world.ecs.get::<&mut Health>(world.unit_entity(tank).unwrap()).unwrap();
        health.current = health.max / 2;
    }
    world.advance_tick(&[SimCommand::Finish { units: vec![repairer], target: tank }]);
    let full = |world: &SimWorld| world.ecs.get::<&Health>(world.unit_entity(tank).unwrap()).is_ok_and(|health| health.current >= health.max);
    assert!(run_until(&mut world, 3_000, full), "the tank should be mended");
    world.advance_tick(&[]);
    assert!(tasks(&world, repairer).is_empty(), "the repairer stops once the tank is mended");

    // A site the commander started and walked away from.
    let commander = world.spawn_mobile(world.blueprints.id("command_rig"), Team::Blue, point(1_200, 1_200));
    world.advance_tick(&[SimCommand::Build { units: vec![commander], blueprint: world.blueprints.id("power_generator"), cell_x: 70, cell_y: 70, queued: false }]);
    assert!(run_until(&mut world, 600, |world| site_of(world, commander).is_some()));
    let site = site_of(&world, commander).unwrap();
    world.advance_tick(&[SimCommand::Stop { units: vec![commander] }, SimCommand::Finish { units: vec![repairer], target: site }]);
    assert!(run_until(&mut world, 5_000, |world| !under_construction(world, site)), "the repairer should finish the site");
    world.advance_tick(&[]);
    assert!(world.unit_entity(site).is_some(), "the generator stands");
    assert!(tasks(&world, repairer).is_empty(), "and the repairer stops");
}

/// An Assist order ends when what it assists is destroyed.
#[test]
fn assist_ends_when_its_target_is_destroyed() {
    let mut world = rich_world();
    let factory = world.spawn_finished_structure(world.blueprints.id("land_factory_t1"), Team::Blue, 50, 50).unwrap();
    let engineer = world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, point(1_000, 1_100));
    world.advance_tick(&[SimCommand::QueueUnit { factory, blueprint: world.blueprints.id("t1_medium_tank"), count: 3 }, SimCommand::Assist { units: vec![engineer], target: factory }]);
    assert!(run_until(&mut world, 600, |world| helping(world, engineer)));
    world.advance_tick(&[SimCommand::SelfDestruct { units: vec![factory] }]);
    assert!(run_until(&mut world, 600, |world| world.unit_entity(factory).is_none()), "the factory should be gone");
    world.advance_tick(&[]);
    world.advance_tick(&[]);
    assert!(tasks(&world, engineer).is_empty(), "the engineer drops the assist: {:?}", tasks(&world, engineer));
}

/// A crowd of engineers told to assist a factory settles round it in rings, each at a spot of
/// its own, and every one of them helps, rather than pushing for the nearest edge (Cody,
/// 2026-12-07: thirty T3 engineers mosh-pitted beside a factory).
#[test]
fn a_crowd_assisting_a_factory_settles_round_it_and_all_help() {
    let mut world = rich_world();
    let factory = world.spawn_finished_structure(world.blueprints.id("land_factory_t1"), Team::Blue, 100, 100).unwrap();
    let engineer = world.blueprints.id("t3_engineer");
    let crowd: Vec<SimId> = (0..30).map(|index| world.spawn_mobile(engineer, Team::Blue, point(2_300 + (index % 6) * 30, 2_400 + (index / 6) * 30))).collect();
    let tank = world.blueprints.id("t1_medium_tank");
    world.advance_tick(&[SimCommand::QueueUnit { factory, blueprint: tank, count: 50 }, SimCommand::SetRepeat { factory, repeat: true }, SimCommand::SetRally { factory, point: point(1_000, 1_000) }, SimCommand::Assist { units: crowd.clone(), target: factory }]);
    let all_help = |world: &SimWorld| {
        let links = world.snapshot().work_links;
        crowd.iter().all(|id| links.iter().any(|link| link.builder == *id))
    };
    let ok = run_until(&mut world, 1_200, all_help);
    assert!(ok, "every engineer should be helping within two minutes");
    // They stand still, apart.
    let spots: Vec<(Vec2Fp, sim_core::math::fp::Fp)> = crowd
        .iter()
        .map(|&id| {
            let entity = world.unit_entity(id).unwrap();
            (world.ecs.get::<&sim_core::sim::components::Position>(entity).unwrap().0.xy(), world.ecs.get::<&sim_core::sim::components::UnitStats>(entity).unwrap().radius)
        })
        .collect();
    for _ in 0..50 {
        world.advance_tick(&[]);
    }
    assert!(all_help(&world), "and they keep helping");
    for (index, &id) in crowd.iter().enumerate() {
        let entity = world.unit_entity(id).unwrap();
        let now = world.ecs.get::<&sim_core::sim::components::Position>(entity).unwrap().0.xy();
        let moved = now.distance_squared(&spots[index].0).to_num::<f64>().sqrt();
        assert!(moved < spots[index].1.to_num::<f64>(), "engineer {index} should stay at its spot, but moved {moved:.0}");
    }
    for (a, &(first, r1)) in spots.iter().enumerate() {
        for &(second, r2) in &spots[a + 1..] {
            let apart = (r1 + r2).to_num::<f64>() * 0.9;
            assert!(first.distance_squared(&second).to_num::<f64>() >= apart * apart, "two engineers stand on top of each other");
        }
    }
}


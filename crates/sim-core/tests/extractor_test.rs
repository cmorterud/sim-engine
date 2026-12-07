//! Mass extractors: their upkeep, their upgrades from T1 to T3, and what an energy stall does
//! to them (GAME_SPECIFICATION.md §3, with the inspiration's numbers).

use sim_core::math::fp::fp_int;
use sim_core::sim::blueprints::Res;
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{Blueprinted, SimId, Team};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::world::SimWorld;

fn world() -> SimWorld {
    let config = SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    for economy in &mut world.economies {
        // Half full, so that gains are not lost to full storage.
        for value in [&mut economy.base_mass_capacity, &mut economy.mass_capacity, &mut economy.base_energy_capacity, &mut economy.energy_capacity] {
            *value = Res::from_num(1_000_000);
        }
        economy.mass = Res::from_num(500_000);
        economy.energy = Res::from_num(500_000);
    }
    world
}

fn extractor(world: &mut SimWorld, cell_x: u32, cell_y: u32) -> SimId {
    world.deposits.push((cell_x, cell_y));
    let blueprint = world.blueprints.id("mass_extractor");
    world.spawn_finished_structure(blueprint, Team::Blue, cell_x, cell_y).unwrap()
}

fn key_of(world: &SimWorld, id: SimId) -> String {
    let blueprint = world.ecs.get::<&Blueprinted>(world.unit_entity(id).unwrap()).unwrap().0;
    world.blueprints.get(blueprint).key.clone()
}

/// The mass and energy gained over one tick.
fn one_tick(world: &mut SimWorld) -> (Res, Res) {
    let (mass, energy) = (world.economies[0].mass, world.economies[0].energy);
    world.advance_tick(&[]);
    (world.economies[0].mass - mass, world.economies[0].energy - energy)
}

#[test]
fn a_t1_extractor_makes_two_mass_a_second_for_two_energy() {
    let mut world = world();
    let mex = extractor(&mut world, 50, 50);
    world.advance_tick(&[]);
    assert_eq!(one_tick(&mut world), (Res::from_num(2) / 10, -Res::from_num(2) / 10));
    assert_eq!(world.unit_health(mex), Some(world.blueprints.get(world.blueprints.id("mass_extractor")).health));
}

#[test]
fn an_extractor_upgrades_to_t2_and_then_t3_while_it_keeps_working() {
    let mut world = world();
    let mex = extractor(&mut world, 50, 50);
    // An upgrade takes its build time at the extractor's own build power, and spends its mass
    // evenly over it.
    let upgrade = |world: &SimWorld, from: &str, to: &str| {
        let (from, to) = (world.blueprints.get(world.blueprints.id(from)), world.blueprints.get(world.blueprints.id(to)));
        let seconds = to.build_time.to_num::<f64>() / from.build_power.to_num::<f64>();
        (seconds, to.mass.to_num::<f64>() / seconds)
    };
    let (seconds, spends) = upgrade(&world, "mass_extractor", "mass_extractor_t2");
    world.advance_tick(&[SimCommand::Upgrade { units: vec![mex] }]);
    // While it upgrades it still makes its 2 a second, and the upgrade's mass goes in at its
    // rate: 943 over 94.3 seconds, 10 a second.
    let (mass, _) = one_tick(&mut world);
    assert!((mass.to_num::<f64>() - (0.2 - spends / 10.0)).abs() < 0.001, "{mass}");
    let ticks = (seconds * 10.0).round() as usize;
    let took = (0..ticks + 100).position(|_| {
        world.advance_tick(&[]);
        key_of(&world, mex) == "mass_extractor_t2"
    });
    assert!(took.is_some_and(|took| (ticks - 10..=ticks + 5).contains(&took)), "{took:?}, not about {ticks}");
    world.advance_tick(&[]);
    let t2_upkeep = world.blueprints.get(world.blueprints.id("mass_extractor_t2")).upkeep;
    assert_eq!(one_tick(&mut world), (Res::from_num(6) / 10, -t2_upkeep), "6 materiel a second, for its upkeep ([economy] extractor_upkeep_tier_multiple)");
    assert_eq!(world.unit_health(mex), Some(world.blueprints.get(world.blueprints.id("mass_extractor_t2")).health), "full health kept at the same share");

    // And on to T3: 2,807 build time at the T2's 15 build power, about 187 seconds.
    let (seconds, _) = upgrade(&world, "mass_extractor_t2", "mass_extractor_t3");
    world.advance_tick(&[SimCommand::Upgrade { units: vec![mex] }]);
    let ticks = (seconds * 10.0).round() as usize;
    let took = (0..ticks + 200).position(|_| {
        world.advance_tick(&[]);
        key_of(&world, mex) == "mass_extractor_t3"
    });
    assert!(took.is_some_and(|took| (ticks - 10..=ticks + 30).contains(&took)), "{took:?}, not about {ticks}");
    world.advance_tick(&[]);
    assert_eq!(one_tick(&mut world), (Res::from_num(18) / 10, -Res::from_num(54) / 10), "18 materiel a second, for 54 energy");
    world.advance_tick(&[SimCommand::Upgrade { units: vec![mex] }]);
    assert_eq!(key_of(&world, mex), "mass_extractor_t3", "T3 is the last tier");
}

#[test]
fn an_energy_stall_slows_every_extractor_alike() {
    let mut world = world();
    // Twenty extractors want 4 energy a tick. One generator, far from them, makes 2.
    for index in 0..20 {
        extractor(&mut world, 20 + index * 3, 20);
    }
    let generator = world.blueprints.id("power_generator");
    world.spawn_finished_structure(generator, Team::Blue, 200, 200).unwrap();
    world.economies[0].energy = Res::ZERO;
    world.advance_tick(&[]);
    world.economies[0].energy = Res::ZERO;
    let (mass, _) = one_tick(&mut world);
    // A tenth of a second's energy is not exact in fixed point, so these are a hair off.
    let near = |value: Res, wanted: Res| (value - wanted).abs() < Res::from_num(0.0001);
    assert!(near(world.economies[0].extractor_efficiency, Res::from_num(1) / 2), "{}", world.economies[0].extractor_efficiency);
    assert!(near(mass, Res::from_num(2)), "half of their 4 materiel a tick, not {mass}");
    let shown = world.snapshot_for(Some(Team::Blue)).economy.mass_income;
    assert!((19..=20).contains(&shown), "the bar shows what they really make, not {shown}");
}

/// Extractors wanting more energy than comes in used to be paid first, leaving building
/// nothing: a team whose generators had been raided could never build new ones, and stood still
/// for the rest of the match (soak, Twin Passes seed 106). Extractors and building now slow alike.
#[test]
fn an_energy_stall_still_lets_new_generators_be_built() {
    let mut world = world();
    // Twenty extractors want 4 energy a tick. One generator makes 2.
    for index in 0..20 {
        extractor(&mut world, 20 + index * 3, 20);
    }
    let generator = world.blueprints.id("power_generator");
    world.spawn_finished_structure(generator, Team::Blue, 200, 200).unwrap();
    let engineer = world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, sim_core::math::fp::Vec2Fp::new(fp_int(1_000), fp_int(1_000)));
    world.advance_tick(&[SimCommand::Build { units: vec![engineer], blueprint: generator, cell_x: 52, cell_y: 52, queued: false }]);
    let mut built = false;
    for _ in 0..3_000 {
        world.economies[0].energy = world.economies[0].energy.min(Res::from_num(1));
        world.advance_tick(&[]);
        let generators = world.units.iter().filter(|&&(id, _)| key_of(&world, id) == "power_generator" && world.unit_health(id).is_some()).count();
        let finished = world.units.iter().filter(|&&(id, entity)| key_of(&world, id) == "power_generator" && world.ecs.get::<&sim_core::sim::components::Construction>(entity).is_err()).count();
        if generators >= 2 && finished >= 2 {
            built = true;
            break;
        }
    }
    assert!(built, "the second generator should get built, slowly, in the stall");
    assert!(world.economies[0].extractor_efficiency < Res::ONE, "the extractors still slow down");
}

#[test]
fn a_paused_extractor_makes_and_spends_nothing() {
    let mut world = world();
    let mex = extractor(&mut world, 50, 50);
    world.advance_tick(&[SimCommand::SetPaused { units: vec![mex], paused: true }]);
    world.advance_tick(&[]);
    assert_eq!(one_tick(&mut world), (Res::ZERO, Res::ZERO));
    world.advance_tick(&[SimCommand::SetPaused { units: vec![mex], paused: false }]);
    world.advance_tick(&[]);
    assert_eq!(one_tick(&mut world).0, Res::from_num(2) / 10);
}

#[test]
fn a_generator_beside_an_extractor_cuts_its_upkeep() {
    let mut world = world();
    let mex = extractor(&mut world, 50, 50);
    world.advance_tick(&[]);
    let alone = one_tick(&mut world).1;
    let generator = world.blueprints.id("power_generator");
    world.spawn_finished_structure(generator, Team::Blue, 51, 50).unwrap();
    world.advance_tick(&[]);
    let beside = one_tick(&mut world).1 - Res::from_num(2);
    assert!(beside > alone, "it pays less with a generator beside it: {beside} against {alone}");
    let _ = mex;
}

/// An upgrade started from the upgrade queue can be cancelled from it (2026-12-07): the
/// extractor stays at its level, stops spending, and can be told to upgrade again.
#[test]
fn an_extractors_upgrade_can_be_cancelled_from_its_queue() {
    let mut world = world();
    let mex = extractor(&mut world, 50, 50);
    world.advance_tick(&[SimCommand::Upgrade { units: vec![mex] }]);
    for _ in 0..50 {
        world.advance_tick(&[]);
    }
    let entity = world.unit_entity(mex).unwrap();
    assert!(world.ecs.get::<&sim_core::sim::components::Upgrading>(entity).is_ok(), "upgrading");
    world.advance_tick(&[SimCommand::CancelUpgrade { units: vec![mex] }]);
    assert!(world.ecs.get::<&sim_core::sim::components::Upgrading>(entity).is_err(), "cancelled");
    assert!(world.snapshot_for(Some(Team::Blue)).upgrades.is_empty(), "no upgrade shows");
    assert_eq!(key_of(&world, mex), "mass_extractor");
    world.advance_tick(&[]);
    assert_eq!(one_tick(&mut world), (Res::from_num(2) / 10, -Res::from_num(2) / 10), "back to making 2 for 2, spending nothing more");
    world.advance_tick(&[SimCommand::Upgrade { units: vec![mex] }]);
    world.advance_tick(&[]);
    assert!(world.ecs.get::<&sim_core::sim::components::Upgrading>(entity).is_ok(), "and it can start again");
}

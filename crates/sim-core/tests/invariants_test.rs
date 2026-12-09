//! The match-wide rules (`sim_core::invariants`) and the order fuzzer (`sim_core::fuzz`): that each
//! rule catches what it is for, and that an AI match and a fuzzed one keep every rule. Many fuzzed
//! matches at once run from the command line, `sim-engine --fuzz <matches>` (docs/fuzzing.md).

use sim_core::ai::play_match_on;
use sim_core::fuzz::{fuzz_match, FuzzSettings};
use sim_core::invariants::{Invariants, Rule, IDLE_WEAPON_TICKS, OFF_MAP_TICKS};
use sim_core::math::fp::{fp_int, Fp, Vec2Fp, Vec3Fp};
use sim_core::sim::components::{Blueprinted, Combat, Health, Position, Team};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::scenario::MapSource;
use sim_core::sim::world::SimWorld;

/// A skirmish world a few seconds in, with the checks fed every tick so far.
fn started() -> (sim_core::sim::world::SimWorld, Invariants) {
    let mut world = MapSource::Skirmish.scenario(3).world;
    let mut checks = Invariants::new();
    for _ in 0..20 {
        world.advance_tick(&[]);
        assert_eq!(checks.check(&world), 0, "{:?}", checks.first());
    }
    (world, checks)
}

/// Blue's commander.
fn commander(world: &sim_core::sim::world::SimWorld) -> (sim_core::sim::components::SimId, hecs::Entity) {
    let id = world.commanders[0].expect("Blue has a commander");
    (id, world.unit_entity(id).expect("a live commander"))
}

#[test]
fn a_unit_turned_into_what_it_does_not_upgrade_to_is_caught() {
    let (mut world, mut checks) = started();
    let (id, entity) = commander(&world);
    // The Strategic Missile Submarine bug: one thing replaced by another that it does not upgrade to.
    world.ecs.get::<&mut Blueprinted>(entity).expect("a unit").0 = world.blueprints.id("t1_engineer");
    world.advance_tick(&[]);
    checks.check(&world);
    let broken = checks.first().expect("the change is caught");
    assert_eq!((broken.rule, broken.unit), (Rule::BlueprintChange, Some(id)), "{broken}");
}

#[test]
fn a_ground_unit_off_the_map_is_caught_at_once() {
    let (world, mut checks) = started();
    let max = world.terrain.max_coordinate_raw();
    let off = Vec3Fp::new(Fp::from_bits(max + (800 << 12)), Fp::from_bits(max / 2), Fp::from_num(60));
    // A ground unit off the map breaks the rule on the tick it is there.
    let (id, entity) = commander(&world);
    world.ecs.get::<&mut Position>(entity).expect("a unit").0 = off;
    checks.check(&world);
    assert_eq!(checks.first().map(|broken| (broken.rule, broken.unit)), Some((Rule::InPlay, Some(id))));
}

/// A flat 5 km map with no fog, for a few units set out by hand.
fn flat() -> SimWorld {
    SimWorld::new(SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() }, 1)
}

fn at(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

/// An aircraft past the edge breaks the rule only once it has stayed there `OFF_MAP_TICKS`:
/// a pass carries a bomber past the edge, and it turns back.
#[test]
fn an_aircraft_kept_off_the_map_is_caught_once_it_stays() {
    let mut world = flat();
    let plane = world.spawn_mobile(world.blueprints.id("t1_air_scout"), Team::Blue, at(2_500, 2_500));
    let mut checks = Invariants::new();
    let max = world.terrain.max_coordinate_raw();
    for tick in 1..=OFF_MAP_TICKS + 20 {
        world.advance_tick(&[]);
        let entity = world.unit_entity(plane).expect("the plane");
        let z = world.ecs.get::<&Position>(entity).expect("a unit").0.z;
        world.ecs.get::<&mut Position>(entity).expect("a unit").0 = Vec3Fp::new(Fp::from_bits(max + (600 << 12)), fp_int(2_500), z);
        checks.check(&world);
        if tick < OFF_MAP_TICKS {
            assert!(checks.first().is_none(), "tick {tick}: {:?}", checks.first());
        }
    }
    assert_eq!(checks.first().map(|broken| (broken.rule, broken.unit)), Some((Rule::AircraftOffMap, Some(plane))));
}

/// A Blue tank half its reach from a Red one that cannot die or fire back: the tank fires, and
/// keeps the rule; jammed, loaded but never firing, it is caught after `IDLE_WEAPON_TICKS`.
#[test]
fn a_weapon_that_holds_fire_with_an_enemy_in_reach_is_caught() {
    for jammed in [false, true] {
        let mut world = flat();
        let tank = world.blueprints.id("t1_medium_tank");
        let reach = world.blueprints.get(tank).weapon.expect("a gun").range.to_num::<i32>();
        let shooter = world.spawn_mobile(tank, Team::Blue, at(2_000, 2_000));
        let target = world.spawn_mobile(tank, Team::Red, at(2_000 + reach / 2, 2_000));
        let entity = world.unit_entity(target).expect("the target");
        world.ecs.get::<&mut Combat>(entity).expect("combat").range = Fp::ZERO;
        let mut checks = Invariants::new();
        for _ in 0..IDLE_WEAPON_TICKS + 40 {
            if let Some(entity) = world.unit_entity(target) {
                let mut health = world.ecs.get::<&mut Health>(entity).expect("health");
                health.current = health.max;
            }
            world.advance_tick(&[]);
            if jammed {
                world.ecs.get::<&mut Combat>(world.unit_entity(shooter).expect("the shooter")).expect("combat").ticks_until_ready = 0;
            }
            checks.check(&world);
        }
        let found = checks.first().map(|broken| (broken.rule, broken.unit));
        if jammed {
            assert_eq!(found, Some((Rule::WeaponIdle, Some(shooter))), "{:?}", checks.first());
        } else {
            assert_eq!(found, None, "{:?}", checks.first());
        }
    }
}

#[test]
fn an_ai_match_keeps_every_rule() {
    let mut checks = Invariants::new();
    let record = play_match_on(&MapSource::Skirmish, 1, 9_000, |world| {
        checks.check(world);
    });
    println!("{} ticks, {:?}", record.ticks, record.result);
    assert!(record.ticks > 0);
    let report: Vec<String> = checks.violations.iter().map(ToString::to_string).collect();
    assert!(report.is_empty(), "rules broken:\n{}", report.join("\n"));
}

#[test]
fn a_fuzzed_match_keeps_every_rule_and_replays() {
    let settings = FuzzSettings { max_ticks: 6_000, ..FuzzSettings::default() };
    let outcome = fuzz_match(&settings, 1, Invariants::new()).expect("the skirmish map is made");
    let report: Vec<String> = outcome.violations.iter().map(ToString::to_string).collect();
    assert!(outcome.panic.is_none(), "panicked: {:?}", outcome.panic);
    assert!(report.is_empty(), "rules broken:\n{}", report.join("\n"));
    assert!(outcome.replay_matches, "the replay played differently");
}

//! The artillery and missile playtest scenarios (data/scenarios.toml) play out as their text says:
//! the installations get their adjacency from the generators placed beside them, and a volley
//! from the bank of tactical missile launchers swamps the base's missile defenses, which stop
//! every missile fired one at a time.

use std::sync::Arc;

use sim_core::sim::blueprints::BlueprintId;
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{Adjacency, Combat, SimId, Team};
use sim_core::sim::playtest_scenarios;
use sim_core::sim::scenario::{MapSource, Scenario};
use sim_core::sim::world::SimWorld;

fn build(id: &str) -> Scenario {
    let scenario = playtest_scenarios::find(id).unwrap_or_else(|| panic!("no scenario {id}"));
    MapSource::Scenario(Arc::new(scenario)).scenario(1).with_fog_of_war(false)
}

fn units_of(world: &SimWorld, team: Team, key: &str) -> Vec<SimId> {
    world.snapshot().units.iter().filter(|unit| unit.team == team && world.blueprints.get(BlueprintId(unit.blueprint)).key == key).map(|unit| unit.id).collect()
}

fn reload_discount(world: &SimWorld, id: SimId) -> i32 {
    world.ecs.get::<&Adjacency>(world.unit_entity(id).expect("it stands")).map_or(0, |adjacency| adjacency.reload_discount)
}

/// Each installation's reload discount, from the north: 10,000 is a tenth.
fn discounts(world: &SimWorld, team: Team, key: &str) -> Vec<i32> {
    let mut found: Vec<(i32, i32)> = world.snapshot().units.iter().filter(|unit| unit.team == team && world.blueprints.get(BlueprintId(unit.blueprint)).key == key).map(|unit| (-unit.y, reload_discount(world, unit.id))).collect();
    found.sort();
    found.into_iter().map(|(_, discount)| discount).collect()
}

#[test]
fn the_artillery_scenarios_installations_get_their_adjacency() {
    // Four T3 generators, a tenth each, round the northern Heavy Artillery Installation; none round the southern.
    let world = build("t3_artillery_installations_against_a_base").world;
    assert_eq!(discounts(&world, Team::Blue, "t3_artillery"), [40_000, 0]);
    // Four T1 generators, a twenty-fifth each, round every T2 installation.
    let world = build("t2_artillery_against_a_t2_army").world;
    assert_eq!(discounts(&world, Team::Blue, "t2_artillery"), [16_000; 6]);
    // Three T1 generators beside each of the coast's installations.
    let world = build("fleet_against_an_artillery_coast").world;
    assert_eq!(discounts(&world, Team::Red, "t2_artillery"), [12_000; 9]);
}

/// The ringed Heavy Artillery Installation fires five shots to the bare one's three.
#[test]
fn the_ringed_heavy_artillery_fires_faster() {
    let built = build("t3_artillery_installations_against_a_base");
    let mut world = built.world;
    let mut installations = units_of(&world, Team::Blue, "t3_artillery");
    installations.sort_by_key(|&id| std::cmp::Reverse(world.snapshot().units.iter().find(|unit| unit.id == id).unwrap().y));
    let mut shots = [0u32; 2];
    let mut last = [0u32; 2];
    world.advance_tick(&built.opening_commands);
    for _ in 0..1_800 {
        world.advance_tick(&[]);
        for (index, &id) in installations.iter().enumerate() {
            let ready = world.ecs.get::<&Combat>(world.unit_entity(id).expect("out of reach of the base")).unwrap().ticks_until_ready;
            if ready > last[index] + 1 {
                shots[index] += 1;
            }
            last[index] = ready;
        }
    }
    assert!(shots[1] >= 10, "the bare installation fired only {} times in three minutes", shots[1]);
    let ratio = f64::from(shots[0]) / f64::from(shots[1]);
    assert!((1.5..=1.8).contains(&ratio), "ringed {} shots to bare {}", shots[0], shots[1]);
}

/// One launcher's missiles are all shot down; the whole bank's volley at the land factory loses
/// only a couple to the two defenses and destroys it.
#[test]
fn the_missile_bank_swamps_the_defenses_one_launcher_does_not() {
    let fire = |launchers: usize, ticks: u32| {
        let built = build("tactical_missiles_against_too_little_defense");
        let mut world = built.world;
        let bank = units_of(&world, Team::Blue, "tactical_missile_launcher");
        assert_eq!(bank.len(), 6);
        let target = units_of(&world, Team::Red, "land_factory_t2")[0];
        let mut opening = built.opening_commands;
        opening.push(SimCommand::Attack { units: bank[..launchers].to_vec(), target });
        world.advance_tick(&opening);
        for _ in 0..ticks {
            world.advance_tick(&[]);
        }
        (world.unit_entity(target).is_some(), units_of(&world, Team::Red, "tactical_missile_defense").len())
    };
    // One launcher fires a missile every 15 seconds: six in 90.
    assert_eq!(fire(1, 900), (true, 2), "one launcher's missiles should all be shot down");
    assert_eq!(fire(6, 200).0, false, "the bank's first volley should destroy its target");
}

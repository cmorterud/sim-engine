//! The scripted opponent: full matches, replays, and playing by the player's rules.

use sim_core::ai::{advance_ai_vs_ai, play_match, replay_match, AiBrain, Difficulty};
use sim_core::sim::commands::SimCommand;
use sim_core::math::fp::{fp_int, Fp, Vec2Fp};
use sim_core::sim::components::{Blueprinted, Position, Team, UnitStats};
use sim_core::sim::scenario;
use sim_core::sim::world::SimWorld;

const MATCH_LIMIT: u32 = 40_000;

fn count_owned(world: &SimWorld, team: Team, key: &str) -> usize {
    let wanted = world.blueprints.id(key);
    world
        .units
        .iter()
        .filter(|(_, entity)| {
            world.ecs.get::<&UnitStats>(*entity).is_ok_and(|stats| stats.team == team)
                && world.ecs.get::<&Blueprinted>(*entity).is_ok_and(|unit| unit.0 == wanted)
        })
        .count()
}

#[test]
fn ai_builds_an_economy_and_an_army() {
    let mut world = scenario::skirmish(11).world;
    let mut brain = AiBrain::new(Team::Blue, 11, world.starts);
    // Five minutes, with nobody playing Red.
    for _ in 0..3_000 {
        let commands = brain.think(&world);
        world.advance_tick(&commands);
    }
    let count = |key: &str| count_owned(&world, Team::Blue, key);
    assert!(count("land_factory_t1") + count("land_factory_t2") >= 1, "no factory");
    assert!(count("mass_extractor") >= 4, "only {} extractors", count("mass_extractor"));
    assert!(count("power_generator") >= 2, "only {} generators", count("power_generator"));
    assert!(count("t1_engineer") >= 2, "only {} engineers", count("t1_engineer"));
    let army = ["t1_light_walker", "t1_medium_tank", "t1_light_artillery", "t1_mobile_aa", "t2_heavy_tank"].iter().map(|key| count(key)).sum::<usize>();
    assert!(army >= 3, "no army: {army}");
    let income = (world.economies[0].mass_income * 10).to_num::<i64>();
    assert!(income >= 8, "materiel income is only {income}/s");
}

#[test]
fn ai_commands_only_its_own_units() {
    let mut world = scenario::skirmish(12).world;
    let mut brains = [AiBrain::new(Team::Blue, 12, world.starts), AiBrain::new(Team::Red, 12, world.starts)];
    for _ in 0..4_000 {
        for brain in &mut brains {
            let commands = brain.think(&world);
            for command in &commands {
                let units: Vec<_> = match command {
                    SimCommand::Build { units, .. }
                    | SimCommand::Assist { units, .. }
                    | SimCommand::Reclaim { units, .. }
                    | SimCommand::AttackMove { units, .. }
                    | SimCommand::Upgrade { units }
                    | SimCommand::Patrol { units, .. }
                    | SimCommand::SetPaused { units, .. }
                    | SimCommand::QueueMove { units, .. }
                    | SimCommand::FormationMove { units, .. }
                    | SimCommand::Attack { units, .. }
                    | SimCommand::AttackGround { units, .. }
                    | SimCommand::Move { units, .. }
                    | SimCommand::Load { units, .. }
                    | SimCommand::Enhance { units, .. } => units.clone(),
                    SimCommand::Unload { transports, .. } => transports.clone(),
                    SimCommand::SetMissileRepeat { silos, .. } => silos.clone(),
                    SimCommand::Discharge { unit, .. } => vec![*unit],
                    SimCommand::QueueUnit { factory, .. } | SimCommand::SetRally { factory, .. } | SimCommand::SetRepeat { factory, .. } => vec![*factory],
                    other => panic!("unexpected command {other:?}"),
                };
                for unit in units {
                    let entity = world.unit_entity(unit).expect("AI commands a living unit");
                    assert_eq!(world.ecs.get::<&UnitStats>(entity).unwrap().team, brain.team());
                }
            }
            world.advance_tick(&commands);
        }
    }
}

#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn ai_matches_finish_and_replay_exactly() {
    for seed in [1, 2, 3] {
        let record = play_match(seed, MATCH_LIMIT, |_| {});
        assert!(record.result.is_some(), "seed {seed} was unfinished after {} ticks", record.ticks);
        assert_eq!(replay_match(seed, &record.log), record.checksums, "seed {seed} did not replay exactly");
    }
}

/// An order with its unit ids left out and its places turned into Blue's side of the map.
fn mirrored_order(world: &SimWorld, team: Team, command: &SimCommand) -> String {
    let map = scenario::SKIRMISH_MAP_UNITS;
    let last = world.terrain.cells_per_side() as i32 - 1;
    let point = |point: Vec2Fp| {
        let (x, y) = (point.x.to_num::<i32>(), point.y.to_num::<i32>());
        if team == Team::Red { (map - x, map - y) } else { (x, y) }
    };
    match command {
        SimCommand::Build { units, blueprint, cell_x, cell_y, .. } => {
            let size = i32::from(world.blueprints.get(*blueprint).footprint);
            let (x, y) = (*cell_x as i32, *cell_y as i32);
            let cell = if team == Team::Red { (last - x - size + 1, last - y - size + 1) } else { (x, y) };
            format!("build {} x{} at {cell:?}", blueprint.0, units.len())
        }
        SimCommand::AttackMove { units, goal } => format!("attack-move x{} to {:?}", units.len(), point(*goal)),
        SimCommand::FormationMove { units, goal, attack, queued } => format!("formation x{} to {:?} {attack} {queued}", units.len(), point(*goal)),
        SimCommand::SetRally { point: rally, .. } => format!("rally {:?}", point(*rally)),
        SimCommand::QueueUnit { blueprint, count, .. } => format!("queue {} x{count}", blueprint.0),
        SimCommand::Assist { units, .. } => format!("assist x{}", units.len()),
        SimCommand::Reclaim { units, .. } => format!("reclaim x{}", units.len()),
        SimCommand::Upgrade { units } => format!("upgrade x{}", units.len()),
        SimCommand::SetPaused { units, paused } => format!("pause {paused} x{}", units.len()),
        SimCommand::Patrol { units, points, .. } => format!("patrol x{} {:?}", units.len(), points.iter().map(|at| point(*at)).collect::<Vec<_>>()),
        SimCommand::QueueMove { units, goal, attack } => format!("queue-move x{} to {:?} {attack}", units.len(), point(*goal)),
        SimCommand::SetRepeat { repeat, .. } => format!("repeat {repeat}"),
        SimCommand::SetMissileRepeat { silos, repeat } => format!("missile repeat {repeat} x{}", silos.len()),
        SimCommand::Attack { units, .. } => format!("attack x{}", units.len()),
        SimCommand::Discharge { .. } => "discharge".to_string(),
        SimCommand::Enhance { units, enhancement } => format!("enhance x{} {}", units.len(), enhancement.0),
        SimCommand::Move { units, goal } => format!("move x{} to {:?}", units.len(), point(*goal)),
        SimCommand::Load { units, .. } => format!("load x{}", units.len()),
        SimCommand::Unload { transports, point: at } => format!("unload x{} at {:?}", transports.len(), point(*at)),
        SimCommand::AttackGround { units, point: at } => format!("attack ground x{} at {:?}", units.len(), point(*at)),
        other => panic!("unexpected command {other:?}"),
    }
}

/// Each unit's blueprint and position in whole units, turned into Blue's side of the map.
fn mirrored_units(world: &SimWorld, team: Team) -> Vec<(u16, i32, i32)> {
    let map = scenario::SKIRMISH_MAP_UNITS;
    let mut units: Vec<_> = world
        .units
        .iter()
        .filter(|(_, entity)| world.ecs.get::<&UnitStats>(*entity).is_ok_and(|stats| stats.team == team))
        .map(|(_, entity)| {
            let mut position = world.ecs.get::<&Position>(*entity).unwrap().0.xy();
            if team == Team::Red {
                position = Vec2Fp::new(fp_int(map) - position.x, fp_int(map) - position.y);
            }
            (world.ecs.get::<&Blueprinted>(*entity).unwrap().0 .0, position.x.to_num::<i32>(), position.y.to_num::<i32>())
        })
        .collect();
    units.sort_unstable();
    units
}

#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn ai_teams_play_mirror_images_until_they_meet() {
    // The map turns into itself about its center, and both AIs think on the same tick. Until
    // the armies meet, Red should play Blue's game turned around. Anything else gives one side
    // a better base, a faster start, or a shorter walk.
    //
    // Fixed-point rounding is not symmetric under negation, so the sides drift apart a little:
    // a unit a fraction of a unit off, or a builder in range a tick sooner.
    const TOLERANCE: i32 = 10;
    let matches = |red: &[(u16, i32, i32)], blue: &[(u16, i32, i32)]| {
        let mut partnered = vec![false; blue.len()];
        red.len() == blue.len()
            && red.iter().all(|unit| {
                let partner = blue.iter().enumerate().position(|(index, other)| {
                    !partnered[index] && other.0 == unit.0 && (other.1 - unit.1).abs() <= TOLERANCE && (other.2 - unit.2).abs() <= TOLERANCE
                });
                partner.inspect(|&index| partnered[index] = true).is_some()
            })
    };
    for seed in [1, 2, 3, 4, 5, 6, 7, 8] {
        let mut world = scenario::skirmish(seed).world;
        let mut brains = [AiBrain::new(Team::Blue, seed, world.starts), AiBrain::new(Team::Red, seed, world.starts)];
        let (mut blue_units, mut red_units) = (Vec::new(), Vec::new());
        // Five minutes, well before the first wave sets out.
        for tick in 0..3_000 {
            let blue = brains[0].think(&world);
            let red = brains[1].think(&world);
            let orders = |team: Team, commands: &[SimCommand]| commands.iter().map(|command| mirrored_order(&world, team, command)).collect::<Vec<_>>();
            assert_eq!(orders(Team::Red, &red), orders(Team::Blue, &blue), "seed {seed}: orders differ at tick {tick}");
            let mut commands = blue;
            commands.extend(red);
            world.advance_tick(&commands);
            blue_units.push(mirrored_units(&world, Team::Blue));
            red_units.push(mirrored_units(&world, Team::Red));
            // Equal-cost paths can bend differently on each side, so walks far from home drift.
            if (2..1_200).contains(&tick) {
                let then = tick - 1;
                let near_in_time = (then - 1..=then + 1).any(|blue| matches(&red_units[then], &blue_units[blue]));
                assert!(near_in_time, "seed {seed}: at tick {then}, Red has {:?}\nwhere Blue has {:?}", red_units[then], blue_units[then]);
            }
        }
    }
}

#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn ai_cannot_see_through_fog() {
    // Red's start is known, but nothing that happens there may change Blue's orders
    // until Blue can see it. Two worlds differ only in a hidden Red structure, far from any Blue sight.
    let run = |extra_structure: bool| {
        let mut world = scenario::skirmish(21).world;
        if extra_structure {
            let generator = world.blueprints.id("power_generator");
            let cells = world.terrain.cells_per_side() as u32;
            world.spawn_finished_structure(generator, Team::Red, cells - 30, cells - 30).unwrap();
        }
        let mut brain = AiBrain::new(Team::Blue, 21, world.starts);
        let mut orders = Vec::new();
        for _ in 0..1_200 {
            let commands = brain.think(&world);
            // Ids shift when anything extra spawns, so compare what was ordered, not which id got it.
            for command in &commands {
                match command {
                    SimCommand::Build { blueprint, cell_x, cell_y, .. } => orders.push((blueprint.0, *cell_x, *cell_y)),
                    SimCommand::QueueUnit { blueprint, .. } => orders.push((blueprint.0, 0, 0)),
                    _ => {}
                }
            }
            world.advance_tick(&commands);
        }
        orders
    };
    assert_eq!(run(false), run(true), "Blue's orders changed because of something it could not see");
}

#[test]
fn late_in_a_long_game_the_commander_joins_a_full_size_wave() {
    let wave_with = |minute: u32| {
        let mut world = scenario::skirmish(41).world;
        let home = scenario::skirmish_start(Team::Blue);
        let tank = world.blueprints.id("t2_heavy_tank");
        for index in 0..50 {
            world.spawn_mobile(tank, Team::Blue, Vec2Fp::new(home.x + fp_int(300 + index % 10 * 20), home.y + fp_int(300 + index / 10 * 20)));
        }
        world.current_tick = minute * 600;
        let orders = AiBrain::new(Team::Blue, 41, world.starts).think(&world);
        let wave = orders.iter().find_map(|command| match command {
            SimCommand::AttackMove { units, .. } => Some(units.clone()),
            _ => None,
        });
        let wave = wave.expect("a full-size wave sets out");
        (wave.len(), wave.contains(&world.commanders[Team::Blue.index()].unwrap()))
    };
    assert_eq!(wave_with(20), (50, false), "the commander stays home early on");
    assert_eq!(wave_with(36), (51, true), "and joins the wave after 35 minutes");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn ai_climbs_the_tech_tree_and_upgrades_its_economy() {
    let mut world = scenario::skirmish(11).world;
    let mut brain = AiBrain::new(Team::Blue, 11, world.starts);
    // 30 minutes, with nobody playing Red, whose commander is kept alive so the match goes on.
    // The inspiration's T3 headquarters, at 5,220 mass and 12,000 build time, comes later than ours
    // did.
    let (mut loaded, mut dropped) = (false, false);
    for _ in 0..18_000 {
        let commands = brain.think(&world);
        loaded |= commands.iter().any(|command| matches!(command, SimCommand::Load { .. }));
        dropped |= commands.iter().any(|command| matches!(command, SimCommand::Unload { .. }));
        world.advance_tick(&commands);
        let red = world.unit_entity(world.commanders[Team::Red.index()].unwrap()).unwrap();
        let mut health = world.ecs.get::<&mut sim_core::sim::components::Health>(red).unwrap();
        health.current = health.max;
    }
    let count = |key: &str| count_owned(&world, Team::Blue, key);
    assert!(count("land_factory_t3") >= 1, "no T3 factory");
    assert!(count("t2_engineer") >= 1 && count("t3_engineer") >= 1, "no higher-tier engineers");
    assert!(count("mass_extractor_t2") + count("mass_extractor_t3") >= 6, "only {} upgraded extractors", count("mass_extractor_t2") + count("mass_extractor_t3"));
    assert!(count("power_generator_t2") + count("power_generator_t3") >= 1, "no higher-tier generators");
    let higher_tier = ["t2_heavy_tank", "t2_grenadier_walker", "t2_assault_hovercraft", "t3_heavy_walker", "t3_siege_walker", "t3_mobile_artillery"].iter().map(|key| count(key)).sum::<usize>();
    let third_tier = ["t3_heavy_walker", "t3_siege_walker", "t3_mobile_artillery"].iter().map(|key| count(key)).sum::<usize>();
    assert!(higher_tier >= 5 && third_tier >= 1, "the army is not keeping up with the tech: {higher_tier} of T2 and up, {third_tier} of T3");
    let income = (world.economies[0].mass_income * 10).to_num::<i64>();
    assert!(income >= 60, "materiel income is only {income}/s");
    // The commander takes its fabrication pack and heavier cannon at home.
    let commander = world.unit_entity(world.commanders[Team::Blue.index()].unwrap()).unwrap();
    let installed = world.ecs.get::<&sim_core::sim::components::Enhancements>(commander).map_or([None; 3], |slots| slots.0);
    let has = |key: &str| installed.contains(&Some(world.blueprints.enhancement_id(key)));
    assert!(has("t2_fabrication") || has("t3_fabrication"), "the commander took no fabrication pack: {installed:?}");
    assert!(has("heavy_cannon"), "the commander took no heavier cannon: {installed:?}");
    // A light transport took raiders aboard and set them down by an outlying deposit.
    assert!(loaded && dropped, "no transport drop: loaded {loaded}, dropped {dropped}");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn ai_takes_to_the_air_and_answers_enemy_aircraft_with_anti_air() {
    let mut world = scenario::skirmish(11).world;
    let mut brain = AiBrain::new(Team::Blue, 11, world.starts);
    let keep_red_alive = |world: &mut SimWorld| {
        let red = world.unit_entity(world.commanders[Team::Red.index()].unwrap()).unwrap();
        let mut health = world.ecs.get::<&mut sim_core::sim::components::Health>(red).unwrap();
        health.current = health.max;
    };
    for _ in 0..9_000 {
        let commands = brain.think(&world);
        world.advance_tick(&commands);
        keep_red_alive(&mut world);
    }
    let count = |world: &SimWorld, key: &str| count_owned(world, Team::Blue, key);
    let air_factories = count(&world, "air_factory") + count(&world, "air_factory_t2") + count(&world, "air_factory_t3");
    assert!(air_factories >= 1, "no air factory after 15 minutes");
    let aircraft = count(&world, "t1_interceptor") + count(&world, "t1_bomber") + count(&world, "t2_gunship");
    assert!(aircraft >= 3, "only {aircraft} aircraft");
    let anti_air = |world: &SimWorld| ["t1_aa_turret", "t2_flak", "t3_sam", "t1_mobile_aa", "t2_mobile_flak"].iter().map(|key| count(world, key)).sum::<usize>();
    assert_eq!(anti_air(&world), 0, "no anti-air before any enemy aircraft are seen");
    // Red bombers circle over Blue's base, where Blue sees them.
    let home = scenario::skirmish_start(Team::Blue);
    let bomber = world.blueprints.id("t1_bomber");
    for index in 0..3 {
        let raider = world.spawn_mobile(bomber, Team::Red, Vec2Fp::new(home.x + fp_int(200 + index * 40), home.y + fp_int(200)));
        world.advance_tick(&[SimCommand::Patrol { units: vec![raider], points: vec![Vec2Fp::new(home.x + fp_int(200), home.y + fp_int(200)), Vec2Fp::new(home.x + fp_int(400), home.y + fp_int(300))], queued: false }]);
    }
    for _ in 0..3_000 {
        let commands = brain.think(&world);
        world.advance_tick(&commands);
        keep_red_alive(&mut world);
    }
    assert!(anti_air(&world) >= 2, "only {} anti-air after enemy aircraft were seen", anti_air(&world));
}

#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn ai_puts_up_radar_shields_and_missiles_and_discharges_what_comes_close() {
    let mut world = scenario::skirmish(11).world;
    let mut brain = AiBrain::new(Team::Blue, 11, world.starts);
    let keep_red_alive = |world: &mut SimWorld| {
        let red = world.unit_entity(world.commanders[Team::Red.index()].unwrap()).unwrap();
        let mut health = world.ecs.get::<&mut sim_core::sim::components::Health>(red).unwrap();
        health.current = health.max;
    };
    // 25 minutes with nobody playing Red, as in the tech tree test.
    for _ in 0..15_000 {
        let commands = brain.think(&world);
        world.advance_tick(&commands);
        keep_red_alive(&mut world);
    }
    let count = |world: &SimWorld, key: &str| count_owned(world, Team::Blue, key);
    assert!(count(&world, "radar") + count(&world, "radar_t2") >= 1, "no radar");
    assert!(count(&world, "shield_generator") >= 1, "no shield generator");
    assert!(count(&world, "tactical_missile_defense") >= 1, "no tactical missile defense");
    assert_eq!(count(&world, "tactical_missile_launcher"), 1, "not one tactical missile launcher");

    // A Red generator in sight of Blue's base draws a missile, and a Red tank by the commander
    // a Discharge.
    let home = scenario::skirmish_start(Team::Blue);
    let home_cell = (home.x.to_num::<i32>() / 20, home.y.to_num::<i32>() / 20);
    let generator = world.blueprints.id("power_generator");
    let target = (0..40)
        .find_map(|step| world.spawn_finished_structure(generator, Team::Red, (home_cell.0 + 25 + step % 8) as u32, (home_cell.1 + 25 + step / 8) as u32))
        .expect("room for a Red generator");
    // Kept standing, like Red's commander, so that the base's other guns do not end it first,
    // and tough enough that no single shot, such as a siege walker's, ends it either.
    {
        let entity = world.unit_entity(target).unwrap();
        let mut health = world.ecs.get::<&mut sim_core::sim::components::Health>(entity).unwrap();
        health.max = fp_int(50_000);
        health.current = health.max;
    }
    let keep_standing = |world: &mut SimWorld| {
        if let Some(entity) = world.unit_entity(target) {
            let mut health = world.ecs.get::<&mut sim_core::sim::components::Health>(entity).unwrap();
            health.current = health.max;
        }
    };
    let commander = world.commanders[Team::Blue.index()].unwrap();
    let at = world.unit_position(commander).unwrap().xy();
    let tank = world.spawn_mobile(world.blueprints.id("t2_heavy_tank"), Team::Red, Vec2Fp::new(at.x + fp_int(300), at.y));
    // Kept standing too, and as tough as the generator: with the Heavy Cannon at its list price the
    // commander has it by now, and it and the base's guns ended the tank in under two seconds,
    // before the AI next looked (2026-11-27).
    {
        let entity = world.unit_entity(tank).unwrap();
        let mut health = world.ecs.get::<&mut sim_core::sim::components::Health>(entity).unwrap();
        health.max = fp_int(50_000);
        health.current = health.max;
    }
    let keep_tank = |world: &mut SimWorld| {
        if let Some(entity) = world.unit_entity(tank) {
            let mut health = world.ecs.get::<&mut sim_core::sim::components::Health>(entity).unwrap();
            health.current = health.max;
        }
    };
    let (mut fired_at, mut discharged) = (false, false);
    let launcher = world.units.iter().find(|(_, entity)| {
        world.ecs.get::<&Blueprinted>(*entity).is_ok_and(|unit| unit.0 == world.blueprints.id("tactical_missile_launcher"))
    }).map(|&(id, _)| id).unwrap();
    for _ in 0..600 {
        let commands = brain.think(&world);
        discharged |= commands.iter().any(|command| matches!(command, SimCommand::Discharge { target, .. } if *target == tank));
        fired_at |= commands.iter().any(|command| matches!(command, SimCommand::Attack { units, target: aimed } if units == &vec![launcher] && *aimed == target));
        world.advance_tick(&commands);
        keep_red_alive(&mut world);
        keep_standing(&mut world);
        keep_tank(&mut world);
        // Discharge needs the energy stored, and whether a big build happens to be emptying
        // the store just now is down to timing that has nothing to do with what is tested here.
        let economy = &mut world.economies[Team::Blue.index()];
        economy.energy = economy.energy_capacity;
    }
    assert!(fired_at, "the missile launcher never fired at the Red generator");
    assert!(discharged, "the commander never discharged the Red tank");
}

#[test]
fn the_commander_never_discharges_the_enemy_commander() {
    // A commander takes only 400 from it, so the shot is better spent on anything else.
    let mut world = scenario::skirmish(5).world;
    let mut brain = AiBrain::new(Team::Blue, 5, world.starts);
    let (blue, red) = (world.commanders[0].unwrap(), world.commanders[1].unwrap());
    let at = world.unit_position(blue).unwrap().xy();
    let red_entity = world.unit_entity(red).unwrap();
    world.ecs.get::<&mut sim_core::sim::components::Position>(red_entity).unwrap().0 = world.unit_position(blue).unwrap() + sim_core::math::fp::Vec3Fp::new(fp_int(350), Fp::ZERO, Fp::ZERO);
    let _ = at;
    let mut offered_something_else = false;
    for tick in 0..300 {
        let economy = &mut world.economies[0];
        economy.energy_capacity = economy.energy_capacity.max(sim_core::sim::blueprints::Res::from_num(10_000));
        economy.energy = economy.energy_capacity;
        let commands = brain.think(&world);
        for command in &commands {
            if let SimCommand::Discharge { target, .. } = command {
                assert_ne!(*target, red, "discharged the enemy commander at tick {tick}");
            }
        }
        // With Red's commander gone home, a Red tank beside it is fair game, which shows the
        // commander was free to discharge all along.
        if tick == 150 {
            let red_entity = world.unit_entity(red).unwrap();
            let start = scenario::skirmish_start(Team::Red);
            world.ecs.get::<&mut sim_core::sim::components::Position>(red_entity).unwrap().0 = sim_core::math::fp::Vec3Fp::new(start.x, start.y, Fp::ZERO);
            let tank = world.blueprints.id("t2_heavy_tank");
            world.spawn_mobile(tank, Team::Red, Vec2Fp::new(at.x - fp_int(300), at.y));
        }
        offered_something_else |= tick > 150 && commands.iter().any(|command| matches!(command, SimCommand::Discharge { .. }));
        world.advance_tick(&commands);
        let health = |id| world.unit_entity(id).map(|entity| { let mut h = world.ecs.get::<&mut sim_core::sim::components::Health>(entity).unwrap(); h.current = h.max; });
        health(red);
        health(blue);
    }
    assert!(offered_something_else, "the commander never discharged the tank either");
}

#[test]
fn the_army_is_never_sent_at_an_enemy_commander_under_the_water() {
    // Tanks cannot hit what is on the seabed. Two commanders that followed their waves there
    // once stalked each other until the match ran out of time.
    let map = scenario::MapSource::Map(std::sync::Arc::new(sim_core::sim::maps::twin_passes()));
    let mut world = map.scenario(3).world;
    let mut brain = AiBrain::new(Team::Blue, 3, world.starts);
    let home = world.starts[0];
    let water = world.terrain.water_level();
    let cells = world.terrain.cells_per_side() as i32;
    let deep = (0..cells * cells)
        .map(|index| Vec2Fp::new(fp_int((index % cells) * 20 + 10), fp_int((index / cells) * 20 + 10)))
        .filter(|&at| world.terrain.height_at(at) + fp_int(40) < water)
        .min_by_key(|at| at.distance_squared(&home))
        .expect("twin passes has a sea");
    let red = world.commanders[1].unwrap();
    let seabed = sim_core::math::fp::Vec3Fp::new(deep.x, deep.y, world.terrain.height_at(deep));
    // A Blue frigate over it sees it, and a dozen tanks at home make a wave.
    world.spawn_mobile(world.blueprints.id("t1_frigate"), Team::Blue, deep);
    let tank = world.blueprints.id("t2_heavy_tank");
    for index in 0..12 {
        world.spawn_mobile(tank, Team::Blue, Vec2Fp::new(home.x + fp_int(200 + 40 * (index % 4)), home.y + fp_int(200 + 40 * (index / 4))));
    }
    let place_red = |world: &mut SimWorld| {
        let entity = world.unit_entity(red).unwrap();
        world.ecs.get::<&mut sim_core::sim::components::Position>(entity).unwrap().0 = seabed;
    };
    // Long enough for the frigate's sight to take in the commander before the AI looks.
    for _ in 0..20 {
        place_red(&mut world);
        world.advance_tick(&[]);
    }
    let mut waves = 0;
    for tick in 0..400 {
        let entity = world.unit_entity(red).unwrap();
        world.ecs.get::<&mut sim_core::sim::components::Position>(entity).unwrap().0 = seabed;
        let commands = brain.think(&world);
        for command in &commands {
            // The tanks' waves: the frigate is the fleet's, and goes where ships go.
            if let SimCommand::AttackMove { units, goal } = command.clone() {
                if units.len() < 10 {
                    continue;
                }
                waves += 1;
                assert!(goal.distance_squared(&deep) > sim_core::math::fp::wide_mul(fp_int(300), fp_int(300)), "a wave was sent at the commander on the seabed at tick {tick}");
            }
        }
        world.advance_tick(&commands);
    }
    assert!(waves >= 1, "no wave set out, so nothing was tested");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn on_a_map_with_a_sea_the_ai_builds_a_navy_and_none_on_a_dry_one() {
    let map = scenario::MapSource::Map(std::sync::Arc::new(sim_core::sim::maps::twin_passes()));
    let mut world = map.scenario(3).world;
    let mut brain = AiBrain::new(Team::Blue, 3, world.starts);
    // 20 minutes, with nobody playing Red.
    for _ in 0..12_000 {
        let commands = brain.think(&world);
        world.advance_tick(&commands);
        let red = world.unit_entity(world.commanders[Team::Red.index()].unwrap()).unwrap();
        let mut health = world.ecs.get::<&mut sim_core::sim::components::Health>(red).unwrap();
        health.current = health.max;
    }
    let count = |world: &SimWorld, keys: &[&str]| keys.iter().map(|key| count_owned(world, Team::Blue, key)).sum::<usize>();
    let yards = ["naval_factory", "naval_factory_t2", "naval_factory_t3", "naval_factory_t2_support", "naval_factory_t3_support"];
    let ships = ["t1_frigate", "t1_attack_sub", "t2_destroyer", "t2_cruiser", "t2_escort_corvette", "t3_battleship", "t3_battlecruiser"];
    assert!(count(&world, &yards) >= 1, "no naval factory on the sea's shore");
    assert!(count(&world, &ships) >= 2, "only {} ships", count(&world, &ships));

    // The skirmish map has no water, so no shipyard is ever planned there.
    let mut world = scenario::skirmish(3).world;
    let mut brain = AiBrain::new(Team::Blue, 3, world.starts);
    for _ in 0..12_000 {
        let commands = brain.think(&world);
        world.advance_tick(&commands);
        let red = world.unit_entity(world.commanders[Team::Red.index()].unwrap()).unwrap();
        let mut health = world.ecs.get::<&mut sim_core::sim::components::Health>(red).unwrap();
        health.current = health.max;
    }
    assert_eq!(count(&world, &yards), 0);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn after_losing_every_generator_the_ai_pauses_its_extractors_and_rebuilds_its_power() {
    let mut world = scenario::skirmish(11).world;
    let mut brain = AiBrain::new(Team::Blue, 11, world.starts);
    let keep_red_alive = |world: &mut SimWorld| {
        let red = world.unit_entity(world.commanders[Team::Red.index()].unwrap()).unwrap();
        let mut health = world.ecs.get::<&mut sim_core::sim::components::Health>(red).unwrap();
        health.current = health.max;
    };
    for _ in 0..9_000 {
        let commands = brain.think(&world);
        world.advance_tick(&commands);
        keep_red_alive(&mut world);
    }
    // Finished ones: a site still being built cannot self-destruct, and makes nothing.
    let generators = |world: &SimWorld| {
        let kinds: Vec<_> = ["power_generator", "power_generator_t2", "power_generator_t3", "geothermal_plant"].iter().map(|key| world.blueprints.id(key)).collect();
        world
            .units
            .iter()
            .filter(|(_, entity)| {
                world.ecs.get::<&UnitStats>(*entity).is_ok_and(|stats| stats.team == Team::Blue)
                    && world.ecs.get::<&Blueprinted>(*entity).is_ok_and(|unit| kinds.contains(&unit.0))
                    && world.ecs.get::<&sim_core::sim::components::Construction>(*entity).is_err()
            })
            .count()
    };
    assert!(generators(&world) >= 4);
    // Raiders take out every generator at once, and the energy in store with them.
    let wanted: Vec<_> = ["power_generator", "power_generator_t2", "power_generator_t3", "geothermal_plant"].iter().map(|key| world.blueprints.id(key)).collect();
    let doomed: Vec<_> = world
        .units
        .iter()
        .filter(|(_, entity)| world.ecs.get::<&UnitStats>(*entity).is_ok_and(|stats| stats.team == Team::Blue) && world.ecs.get::<&Blueprinted>(*entity).is_ok_and(|unit| wanted.contains(&unit.0)))
        .map(|(id, _)| *id)
        .collect();
    world.advance_tick(&[SimCommand::SelfDestruct { units: doomed }]);
    for _ in 0..60 {
        world.advance_tick(&[]);
    }
    assert_eq!(generators(&world), 0);
    world.economies[0].energy = sim_core::sim::blueprints::Res::ZERO;
    let (mut paused, mut resumed) = (false, false);
    for _ in 0..6_000 {
        let commands = brain.think(&world);
        for command in &commands {
            if let SimCommand::SetPaused { paused: on, .. } = command {
                paused |= *on;
                resumed |= paused && !*on;
            }
        }
        world.advance_tick(&commands);
        keep_red_alive(&mut world);
    }
    assert!(paused, "its extractors were paused, so that energy went into generators");
    assert!(resumed, "and started again once energy was back");
    assert!(generators(&world) >= 2, "only {} generators rebuilt", generators(&world));
}

/// Mobile units a team has: its army, aircraft, ships, engineers, and commander.
fn mobile_units(world: &SimWorld, team: Team) -> usize {
    world.snapshot().units.iter().filter(|unit| unit.team == team && !unit.is_structure).count()
}

/// The player's default opponent must be easy to beat: it keeps a small army, so that over the
/// first twenty minutes a normal AI, on either side, fields half as many again at its largest.
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn an_easy_ai_keeps_a_small_army() {
    // 15 land units, 4 aircraft, 3 ships, 3 engineers, and the commander.
    const EASY_MOST: usize = 26;
    for seed in [1, 2, 3] {
        for easy in [Team::Blue, Team::Red] {
            let mut world = scenario::skirmish(seed).world;
            let difficulty = |team: Team| if team == easy { Difficulty::Easy } else { Difficulty::Normal };
            let mut brains = [Team::Blue, Team::Red].map(|team| AiBrain::with_difficulty(team, seed, world.starts, difficulty(team)));
            // The largest army each side fields, sampled each minute: an army counted at one
            // moment depends on whether a wave has just died, which is no measure of difficulty.
            let (mut weak, mut strong) = (0, 0);
            while world.current_tick < 12_000 && world.match_result.is_none() {
                advance_ai_vs_ai(&mut world, &mut brains);
                if world.current_tick.is_multiple_of(600) {
                    assert!(mobile_units(&world, easy) <= EASY_MOST, "seed {seed}: easy {easy:?} has {} units at tick {}", mobile_units(&world, easy), world.current_tick);
                    weak = weak.max(mobile_units(&world, easy));
                    strong = strong.max(mobile_units(&world, easy.enemy()));
                }
            }
            assert!(strong * 2 >= weak * 3, "seed {seed}: normal fielded at most {strong} units to easy {easy:?}'s {weak}");
        }
    }
}

/// Easy is still a game: it builds a base and an army, and attacks, but not in the first
/// twelve minutes.
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn an_easy_ai_builds_and_attacks_but_not_at_once() {
    let mut world = scenario::skirmish(4).world;
    let mut brain = AiBrain::with_difficulty(Team::Blue, 4, world.starts, Difficulty::Easy);
    let mut first_attack = None;
    // Twenty minutes, against nobody, so that nothing calls it to defend.
    for _ in 0..12_000 {
        let commands = brain.think(&world);
        if first_attack.is_none() && commands.iter().any(|command| matches!(command, SimCommand::AttackMove { .. })) {
            first_attack = Some(world.current_tick);
        }
        world.advance_tick(&commands);
    }
    let factories: usize = ["land_factory_t1", "land_factory_t2", "land_factory_t3", "land_factory_t2_support", "land_factory_t3_support"].iter().map(|key| count_owned(&world, Team::Blue, key)).sum();
    assert!(factories >= 1, "it built a factory");
    let extractors: usize = ["mass_extractor", "mass_extractor_t2", "mass_extractor_t3"].iter().map(|key| count_owned(&world, Team::Blue, key)).sum();
    assert!(extractors >= 4, "it took deposits: {extractors}");
    let first_attack = first_attack.expect("it attacked");
    assert!(first_attack >= 7_200, "it attacked at tick {first_attack}, before twelve minutes");
}

/// On islands, where a yard is wanted from the start, the Naval AI takes extractors before its
/// first yard, until it makes the income it builds yards at (2026-11-25): it built the yard first,
/// before any extractor or generator, and its economy stalled at a quarter of Balanced's.
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn a_naval_ai_on_islands_takes_extractors_before_its_first_yard() {
    use std::sync::Arc;
    use sim_core::ai::play_match_with;
    use sim_core::ai_strategy::Strategy;
    use sim_core::sim::components::Factory;
    use sim_core::sim::maps::{generate, Choices, MapSettings};
    use sim_core::sim::scenario::MapSource;
    let choices = Choices { kind: "islands".to_string(), size_km: Some(20), water: Some("lots".to_string()), ..Choices::default() };
    let map = MapSource::Map(Arc::new(generate(&MapSettings::chosen(&choices).expect("settings"))));
    let naval = Strategy::named("naval").expect("naval");
    // Mass a second the Naval AI builds yards at: its naval_income times the base threshold of 20.
    let threshold = 20.0 * naval.naval_income;
    let mut first_yard_income: Option<f64> = None;
    play_match_with(&map, 1, 3_000, [naval, Strategy::balanced()], |world| {
        if first_yard_income.is_some() {
            return;
        }
        let yard = world.units.iter().any(|&(_, entity)| {
            let (Ok(stats), Ok(unit)) = (world.ecs.get::<&UnitStats>(entity), world.ecs.get::<&Blueprinted>(entity)) else { return false };
            stats.team == Team::Blue && world.ecs.get::<&Factory>(entity).is_ok() && world.blueprints.get(unit.0).key.contains("naval")
        });
        if yard {
            first_yard_income = Some((world.economies[Team::Blue.index()].mass_income * 10).to_num::<f64>());
        }
    });
    let income = first_yard_income.expect("a yard within five minutes");
    assert!(income >= threshold, "the first yard went up at {income:.1} mass a second, under the {threshold:.1} it builds yards at");
}

/// Ships on Stillwater's lake near the enemy's start, out on the attack, `distance` from an enemy
/// yard on the water, and, if asked, a torpedo launcher beside the yard. A spotter shows Blue the
/// yard and the launcher, should fog of war hide them, and sails home before the AI looks.
fn fleet_off_an_enemy_yard(ship: &str, ships: usize, distance: i32, launcher: bool) -> (SimWorld, AiBrain, sim_core::sim::components::SimId) {
    use sim_core::math::fp::wide_mul;
    use sim_core::sim::components::MoveClass;
    let map = scenario::MapSource::Map(std::sync::Arc::new(sim_core::sim::maps::stillwater()));
    let mut world = map.scenario(1).world;
    let brain = AiBrain::new(Team::Blue, 1, world.starts);
    let (blue_home, red_home) = (world.starts[Team::Blue.index()], world.starts[Team::Red.index()]);
    let yard_key = world.blueprints.id("naval_factory");
    let cells = world.terrain.cells_per_side() as u32;
    let center = |&(x, y): &(u32, u32)| Vec2Fp::new(fp_int(x as i32 * 20 + 10), fp_int(y as i32 * 20 + 10));
    let mut sites: Vec<(u32, u32)> = (0..cells).flat_map(|y| (0..cells).map(move |x| (x, y))).filter(|&(x, y)| world.terrain.cell_is_navigable(x, y) && world.can_place(yard_key, x, y)).collect();
    sites.sort_by_key(|site| (center(site).distance_squared(&red_home), *site));
    let (x, y) = sites[0];
    let yard = world.spawn_finished_structure(yard_key, Team::Red, x, y).expect("a yard on the lake");
    let yard_at = world.unit_position(yard).unwrap().xy();
    if launcher {
        let key = world.blueprints.id("t1_torpedo_launcher");
        let spot = sites.iter().copied().find(|&(lx, ly)| (lx as i32 - x as i32).abs() >= 7 && center(&(lx, ly)).distance_squared(&yard_at) <= wide_mul(fp_int(400), fp_int(400)) && world.can_place(key, lx, ly)).expect("room for a launcher");
        world.spawn_finished_structure(key, Team::Red, spot.0, spot.1).expect("a launcher on the lake");
    }
    // The nearest water to `at` a ship can float on, toward Blue's side.
    let toward = (blue_home - yard_at).normalized();
    let afloat = |world: &SimWorld, from: i32| (from..from + 200).map(|step| yard_at + toward.scaled(fp_int(step * 10))).find(|&at| world.terrain.passable_for(MoveClass::Naval, at)).expect("water toward Blue");
    let spotter = world.spawn_mobile(world.blueprints.id("t2_cruiser"), Team::Blue, afloat(&world, 20));
    world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(spotter).unwrap()).unwrap().enabled = false;
    for _ in 0..5 {
        world.advance_tick(&[]);
    }
    // Then sails home, as far as it goes: one ship at home sets out on nothing.
    let home_water = (0..1_000).map(|step| blue_home + (yard_at - blue_home).normalized().scaled(fp_int(step * 10))).find(|&at| world.terrain.passable_for(MoveClass::Naval, at)).expect("water on Blue's side");
    let height = world.unit_position(spotter).unwrap().z;
    world.ecs.get::<&mut sim_core::sim::components::Position>(world.unit_entity(spotter).unwrap()).unwrap().0 = sim_core::math::fp::Vec3Fp::new(home_water.x, home_water.y, height);
    for _ in 0..3 {
        world.advance_tick(&[]);
    }

    let key = world.blueprints.id(ship);
    for index in 0..ships {
        let at = afloat(&world, distance / 10 + index as i32 * 6);
        assert!(at.distance_squared(&red_home) < at.distance_squared(&blue_home), "the ships are out on the attack");
        let id = world.spawn_mobile(key, Team::Blue, at);
        // Holding fire, so that they cannot take the yard on their own before the AI looks: only
        // its orders are tested.
        world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(id).unwrap()).unwrap().enabled = false;
    }
    (world, brain, yard)
}

/// A fleet out on the attack goes for an enemy yard it can reach from the sea, rather than anchoring
/// off the water nearest the enemy's start, as fleets once did (2026-11-25).
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn a_fleet_out_on_the_attack_goes_for_an_enemy_yard_it_can_reach() {
    let (mut world, mut brain, yard) = fleet_off_an_enemy_yard("t2_cruiser", 4, 1_500, false);
    let mut attacked = false;
    for _ in 0..400 {
        let commands = brain.think(&world);
        attacked |= commands.iter().any(|command| matches!(command, SimCommand::Attack { target, .. } if *target == yard));
        world.advance_tick(&commands);
    }
    assert!(attacked, "the cruisers were never sent at the yard");
}

/// But not where a defense outranges it: frigates sent at a yard under a torpedo launcher, which
/// outranges their guns, were sunk for nothing (2026-11-25). They are sent somewhere else.
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn a_fleet_does_not_close_on_a_target_whose_defenses_outrange_it() {
    let (mut world, mut brain, yard) = fleet_off_an_enemy_yard("t1_frigate", 4, 1_600, true);
    let mut ordered = false;
    for tick in 0..400 {
        let commands = brain.think(&world);
        assert!(!commands.iter().any(|command| matches!(command, SimCommand::Attack { target, .. } if *target == yard)), "frigates were sent at the yard under the launcher at tick {tick}");
        ordered |= commands.iter().any(|command| matches!(command, SimCommand::AttackMove { units, .. } if units.len() >= 4));
        world.advance_tick(&commands);
    }
    assert!(ordered, "the frigates were given no orders, so nothing was tested");
}

/// A player's order (the user's, 2026-11-25): exposed materiel extractors before the naval
/// headquarters, and that before the base. An extractor on the deposit nearest the yard, in the
/// cruisers' reach, is shelled first.
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn a_fleet_takes_an_exposed_extractor_before_the_naval_headquarters() {
    let (mut world, mut brain, yard) = fleet_off_an_enemy_yard("t2_cruiser", 4, 1_500, false);
    let yard_at = world.unit_position(yard).unwrap().xy();
    let key = world.blueprints.id("mass_extractor");
    let center = |&(x, y): &(u32, u32)| Vec2Fp::new(fp_int(x as i32 * 20 + 10), fp_int(y as i32 * 20 + 10));
    let mut deposits = world.deposits.clone();
    deposits.sort_by_key(|deposit| (center(deposit).distance_squared(&yard_at), *deposit));
    let extractor = deposits.iter().find_map(|&(x, y)| world.spawn_finished_structure(key, Team::Red, x, y)).expect("an extractor on a deposit");
    let mut first = None;
    for _ in 0..400 {
        let commands = brain.think(&world);
        first = first.or_else(|| commands.iter().find_map(|command| if let SimCommand::Attack { target, .. } = command { Some(*target) } else { None }));
        world.advance_tick(&commands);
    }
    assert_eq!(first, Some(extractor), "the cruisers went for {first:?} before the exposed extractor {extractor:?}");
}

/// A badly hurt factory near the AI's builders is mended: no AI ever repaired anything, and raids
/// that each left a Naval AI's yards a little weaker sank them all in the end (2026-11-25).
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn the_ai_repairs_a_badly_hurt_factory() {
    let mut world = scenario::skirmish(11).world;
    let mut brain = AiBrain::new(Team::Blue, 11, world.starts);
    for _ in 0..3_000 {
        let commands = brain.think(&world);
        world.advance_tick(&commands);
    }
    let factory = world
        .units
        .iter()
        .find(|(_, entity)| {
            world.ecs.get::<&UnitStats>(*entity).is_ok_and(|stats| stats.team == Team::Blue)
                && world.ecs.get::<&Blueprinted>(*entity).is_ok_and(|unit| world.blueprints.get(unit.0).key.starts_with("land_factory"))
                && world.ecs.get::<&sim_core::sim::components::Construction>(*entity).is_err()
        })
        .map(|&(id, _)| id)
        .expect("a finished land factory after five minutes");
    let full = {
        let entity = world.unit_entity(factory).unwrap();
        let mut health = world.ecs.get::<&mut sim_core::sim::components::Health>(entity).unwrap();
        health.current = health.max * Fp::from_num(0.3);
        health.max
    };
    let mut ordered = false;
    for _ in 0..1_200 {
        let commands = brain.think(&world);
        ordered |= commands.iter().any(|command| matches!(command, SimCommand::Repair { target, .. } if *target == factory));
        world.advance_tick(&commands);
    }
    assert!(ordered, "no builder was sent to mend the factory");
    let health = world.unit_health(factory).expect("the factory stands");
    assert!(health * 3 >= full * 2, "two minutes on, the factory is at {:.0}%", (health / full).to_num::<f64>() * 100.0);
}

/// Ships at home turn to meet enemy ships in the harbor even when they are busy, as every idle ship
/// once did: those just setting out sailed on past raiders that sank the yards behind them, and the
/// Naval AI on Scattered Isles never reached T2 (2026-11-25).
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn ships_at_home_turn_to_meet_raiders_even_when_busy() {
    use sim_core::sim::components::{Combat, MoveClass, SimId};
    let map = scenario::MapSource::Map(std::sync::Arc::new(sim_core::sim::maps::stillwater()));
    let mut world = map.scenario(1).world;
    let mut brain = AiBrain::new(Team::Blue, 1, world.starts);
    let (blue_home, red_home) = (world.starts[Team::Blue.index()], world.starts[Team::Red.index()]);
    let toward = (red_home - blue_home).normalized();
    let water: Vec<Vec2Fp> = (0..2_000).map(|step| blue_home + toward.scaled(fp_int(step * 10))).filter(|&at| world.terrain.passable_for(MoveClass::Naval, at)).collect();
    assert!(water.len() > 120, "no lake toward Red");
    let frigate = world.blueprints.id("t1_frigate");
    let ships: Vec<SimId> = (0..3).map(|index| world.spawn_mobile(frigate, Team::Blue, water[index * 6])).collect();
    // Raiders a little out into the lake, still on Blue's side, holding fire.
    let raid_at = water[60];
    assert!(raid_at.distance_squared(&blue_home) < raid_at.distance_squared(&red_home), "the raid is in Blue's half");
    for index in 0..3 {
        let raider = world.spawn_mobile(frigate, Team::Red, raid_at + Vec2Fp::new(fp_int(index * 40), Fp::ZERO));
        world.ecs.get::<&mut Combat>(world.unit_entity(raider).unwrap()).unwrap().enabled = false;
    }
    // The ships at home are busy, sailing back toward the shore.
    world.advance_tick(&[SimCommand::Move { units: ships.clone(), goal: water[0] }]);
    let mut met = false;
    for _ in 0..120 {
        let commands = brain.think(&world);
        met |= commands.iter().any(|command| matches!(command, SimCommand::AttackMove { units, goal } if ships.iter().all(|ship| units.contains(ship)) && goal.distance_squared(&raid_at) <= Vec2Fp::new(fp_int(400), Fp::ZERO).distance_squared(&Vec2Fp::ZERO)));
        world.advance_tick(&commands);
    }
    assert!(met, "the busy ships at home were never sent at the raiders");
}

#[test]
fn in_sudden_death_a_commander_with_nothing_left_to_fight_with_goes_for_the_enemy_commander() {
    // Two lone commanders, each at home, once stood there for the last 50 minutes of a match.
    let orders_at = |minute: u32| {
        let mut world = scenario::skirmish(41).world;
        world.current_tick = minute * 600;
        AiBrain::new(Team::Blue, 41, world.starts).think(&world)
    };
    let commander_sent = |orders: &[SimCommand], world: &SimWorld| {
        let blue = world.commanders[Team::Blue.index()].unwrap();
        orders.iter().find_map(|command| match command {
            SimCommand::AttackMove { units, goal } if units.contains(&blue) => Some(*goal),
            _ => None,
        })
    };
    let world = scenario::skirmish(41).world;
    assert_eq!(commander_sent(&orders_at(30), &world), None, "the commander stays home before sudden death");
    let red = world.unit_position(world.commanders[Team::Red.index()].unwrap()).unwrap().xy();
    assert_eq!(commander_sent(&orders_at(51), &world), Some(red), "and goes for the enemy commander in it");
}

#[test]
fn in_sudden_death_with_nothing_left_one_commander_holds_and_the_other_comes_for_it() {
    // On Twin Passes (seed 19, 2026-11-28) two mirror-image commanders, each with nothing left to
    // fight with, crossed the lake between them together and passed each other on its bed, where
    // neither can fire, for the last hour of the match. Now Blue's holds on even seeds and Red's on
    // odd ones, and the other goes for it.
    let goes = |team: Team, seed: u64| {
        let mut world = scenario::skirmish(seed).world;
        world.current_tick = 51 * 600;
        let commander = world.commanders[team.index()].unwrap();
        AiBrain::new(team, seed, world.starts).think(&world).iter().any(|command| matches!(command, SimCommand::AttackMove { units, .. } if units.contains(&commander)))
    };
    for seed in [41, 42] {
        let blue_holds = seed % 2 == 0;
        assert_eq!(goes(Team::Blue, seed), !blue_holds, "seed {seed}: Blue's commander goes only when Red's holds");
        assert_eq!(goes(Team::Red, seed), blue_holds, "seed {seed}: Red's commander goes only when Blue's holds");
    }
    // One already on its way stops where it stands, on land.
    let mut world = scenario::skirmish(42).world;
    let blue = world.commanders[Team::Blue.index()].unwrap();
    world.advance_tick(&[SimCommand::AttackMove { units: vec![blue], goal: Vec2Fp::new(fp_int(5_000), fp_int(5_000)) }]);
    world.current_tick = 51 * 600;
    let orders = AiBrain::new(Team::Blue, 42, world.starts).think(&world);
    assert!(orders.iter().any(|command| matches!(command, SimCommand::Stop { units } if units == &vec![blue])), "the holding commander stops: {orders:?}");
    assert!(!orders.iter().any(|command| matches!(command, SimCommand::AttackMove { units, .. } if units.contains(&blue))), "and is not sent on again");
}

#[test]
fn once_the_nearest_enemy_player_is_out_the_waves_go_for_the_nearest_one_left() {
    // On Scattered Isles (4v4, seed 1, 2026-11-27) the last player of each side kept sending its
    // aircraft and fleet at the empty base of an enemy wiped out at minute 45, until the time ran
    // out at 100.
    let map = scenario::MapSource::Map(std::sync::Arc::new(sim_core::sim::maps::scattered_isles()));
    let wave_goal = |eliminate_nearest: bool| {
        let mut world = map.scenario_teams(1, 2).expect("scattered isles holds 2v2").world;
        let blue = world.players_of(Team::Blue).next().unwrap();
        let home = world.start_of(blue);
        let mut enemies: Vec<_> = world.players_of(Team::Red).collect();
        enemies.sort_by_key(|&enemy| world.start_of(enemy).distance_squared(&home));
        // Made at the start of the match, as it is in one.
        let mut brain = AiBrain::for_player(&world, blue, 1, Difficulty::Normal, sim_core::ai_strategy::Strategy::balanced());
        if eliminate_nearest {
            let doomed = world.commanders[enemies[0].index()].unwrap();
            world.advance_tick(&[SimCommand::SelfDestruct { units: vec![doomed] }]);
            for _ in 0..80 {
                world.advance_tick(&[]);
            }
            assert!(world.eliminated[enemies[0].index()], "the nearest enemy is out");
        }
        // Hovercraft cross the sea between the islands, and enough of them make a full-size wave.
        let hover = world.blueprints.id("t2_assault_hovercraft");
        for index in 0..60 {
            world.spawn_mobile_for(hover, blue, Vec2Fp::new(home.x + fp_int(200 + index % 10 * 30), home.y + fp_int(200 + index / 10 * 30)));
        }
        // Before sudden death, when waves go for the enemy commander wherever it is.
        world.current_tick = 38 * 600;
        let orders = brain.think(&world);
        let goal = orders.iter().find_map(|command| match command {
            SimCommand::AttackMove { units, goal } if units.len() >= 50 => Some(*goal),
            _ => None,
        });
        (goal.expect("a full-size wave sets out"), enemies.iter().map(|&enemy| world.start_of(enemy)).collect::<Vec<_>>())
    };
    let (goal, starts) = wave_goal(false);
    assert_eq!(goal, starts[0], "the wave goes for the nearest enemy's start");
    let (goal, starts) = wave_goal(true);
    assert_eq!(goal, starts[1], "and once that enemy is out, for the other's");
}

#[test]
fn in_sudden_death_an_idle_commander_goes_for_the_enemy_commander_while_its_army_is_out() {
    // On Saddleback (2v2, seed 4, 2026-11-27) both armies were always out attacking, so no wave
    // of idle units formed for the commander to join, and both stood idle at home for 15 minutes.
    let mut world = scenario::skirmish(41).world;
    let home = scenario::skirmish_start(Team::Blue);
    let tank = world.blueprints.id("t2_heavy_tank");
    let army: Vec<_> = (0..10).map(|index| world.spawn_mobile(tank, Team::Blue, Vec2Fp::new(home.x + fp_int(300 + index * 30), home.y + fp_int(300)))).collect();
    let middle = Vec2Fp::new(fp_int(5_000), fp_int(5_000));
    world.advance_tick(&[SimCommand::AttackMove { units: army.clone(), goal: middle }]);
    world.current_tick = 51 * 600;
    let orders = AiBrain::new(Team::Blue, 41, world.starts).think(&world);
    let blue = world.commanders[Team::Blue.index()].unwrap();
    let red = world.unit_position(world.commanders[Team::Red.index()].unwrap()).unwrap().xy();
    let sent = orders.iter().find_map(|command| match command {
        SimCommand::AttackMove { units, goal } if units == &vec![blue] => Some(*goal),
        _ => None,
    });
    assert_eq!(sent, Some(red), "the idle commander goes for the enemy commander");
}

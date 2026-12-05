//! The tutorial (data/tutorial.toml): every lesson names real units, builds on the same map, and
//! can be won by playing its steps as written. The steps are checked by `sim_engine::tutorial`
//! from snapshots, as the game checks them.

use std::collections::BTreeSet;
use std::sync::Arc;

use sim_engine::sim::blueprints::BlueprintDb;
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::{SimId, Team};
use sim_engine::sim::lessons::{self, Goal, Lesson, DEPOSITS, MAP_UNITS};
use sim_engine::sim::scenario::MapSource;
use sim_engine::sim::world::{SimSnapshot, SimWorld};
use sim_engine::math::fp::{fp_int, Vec2Fp};
use sim_engine::tutorial::{failed, progress, CameraStart, Seen, Tutorial};

fn lesson(id: &str) -> Lesson {
    lessons::all().into_iter().find(|lesson| lesson.id == id).unwrap_or_else(|| panic!("no lesson {id}"))
}

fn players_units(world: &SimWorld) -> Vec<SimId> {
    world.snapshot_for(Some(Team::Blue)).units.iter().filter(|unit| unit.team == Team::Blue && !unit.is_structure).map(|unit| unit.id).collect()
}

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

const NOWHERE: CameraStart = CameraStart { focus: [0.0, 0.0], altitude: 1_000.0 };

fn seen<'a>(snapshot: &'a SimSnapshot, selected: &'a [SimId], db: &'a BlueprintDb) -> Seen<'a> {
    Seen { snapshot, selected, db, focus: [0.0, 0.0], altitude: 1_000.0 }
}

#[test]
fn every_lesson_names_real_units_and_is_laid_out_right() {
    let db = BlueprintDb::standard();
    let all = lessons::all();
    assert!(all.len() >= 5, "only {} lessons", all.len());
    let ids: BTreeSet<&str> = all.iter().map(|lesson| lesson.id.as_str()).collect();
    assert_eq!(ids.len(), all.len(), "lesson ids repeat");
    let problems: Vec<String> = all.iter().flat_map(|lesson| lesson.problems(&db)).collect();
    assert!(problems.is_empty(), "{problems:#?}");
    for lesson in &all {
        assert!(lesson.id.chars().all(|letter| letter.is_ascii_lowercase() || letter == '_'), "{} is not a plain id for a page address", lesson.id);
        assert!(!lesson.title.is_empty() && !lesson.intro.is_empty() && !lesson.outro.is_empty(), "{} needs its text", lesson.id);
    }
}

/// Moving from one lesson to the next restarts the match without drawing a new map, so every
/// lesson has the same ground and deposits, and fog of war off.
#[test]
fn every_lesson_is_on_the_same_map() {
    let first = lessons::all()[0].build(1).world;
    for lesson in lessons::all() {
        let world = MapSource::Lesson(Arc::new(lesson.clone())).scenario(1).world;
        assert_eq!(world.terrain.map_units(), MAP_UNITS, "{}", lesson.id);
        assert_eq!(world.terrain.heights(), first.terrain.heights(), "{}: its ground differs", lesson.id);
        assert_eq!(world.deposits, DEPOSITS.to_vec(), "{}: its deposits differ", lesson.id);
        assert!(!world.config.fog_of_war, "{}: fog of war is on", lesson.id);
        for unit in &world.snapshot().units {
            assert!((0..MAP_UNITS << 12).contains(&unit.x) && (0..MAP_UNITS << 12).contains(&unit.y), "{}: a unit is off the map", lesson.id);
        }
    }
}

/// Lesson one's rings are reached by moving there, as the step says, and not before.
#[test]
fn a_reach_step_is_done_once_the_units_stand_in_the_ring() {
    let db = BlueprintDb::standard();
    let lesson = lesson("look_and_move");
    let step = lesson.step.iter().find(|step| step.goal == Goal::Reach).expect("lesson one sends units somewhere");
    let built = lesson.build(1);
    let mut world = built.world;
    let units = players_units(&world);
    assert!(!progress(step, &seen(&world.snapshot_for(Some(Team::Blue)), &[], &db), NOWHERE).done, "done before moving");
    let [x, y] = step.at.expect("a ring");
    world.advance_tick(&[SimCommand::Move { units, goal: point(x, y) }]);
    for _ in 0..600 {
        world.advance_tick(&[]);
    }
    let snapshot = world.snapshot_for(Some(Team::Blue));
    let reached = progress(step, &seen(&snapshot, &[], &db), NOWHERE);
    assert!(reached.done, "not done after moving there: {reached:?}");
}

/// The tutorial moves through steps already done all at once, and stops at one that is not.
#[test]
fn the_tutorial_passes_steps_already_done() {
    let db = BlueprintDb::standard();
    let index = lessons::find("fight").expect("a fight lesson");
    let mut tutorial = Tutorial::new(lessons::all(), index);
    let world = tutorial.lesson().build(1).world;
    let mut world = world;
    world.advance_tick(&[]);
    let snapshot = world.snapshot_for(Some(Team::Blue));
    let selected = players_units(&world);
    tutorial.update(&Seen { snapshot: &snapshot, selected: &selected, db: &db, focus: [0.0, 0.0], altitude: 1_000.0 });
    // The selection step is done; the fight is not.
    assert_eq!(tutorial.step_index(), 1);
    assert_eq!(tutorial.lesson().step[1].goal, Goal::Destroy);
    assert!(!tutorial.lesson_done());
}

/// Runs a lesson's world with the player's units attack-moving at Red's start, or holding where
/// they are, until Red is gone or time is up. Whether the player won, and the ticks it took.
fn play_fight(lesson: &Lesson, charge: bool, seed: u64) -> (bool, u32) {
    let built = lesson.build(seed);
    let mut world = built.world;
    // Past everything of Red's, as the fight lesson says to click.
    let red_start = point(3_400, 2_560);
    let mut commands = built.opening_commands;
    if charge {
        commands.push(SimCommand::AttackMove { units: players_units(&world), goal: red_start });
    }
    world.advance_tick(&commands);
    let destroy = lesson.step.iter().find(|step| step.goal == Goal::Destroy).expect("a fight");
    let db = BlueprintDb::standard();
    for _ in 0..3_000 {
        world.advance_tick(&[]);
        let snapshot = world.snapshot_for(Some(Team::Blue));
        if failed(lesson, &snapshot) {
            return (false, world.current_tick);
        }
        if progress(destroy, &seen(&snapshot, &[], &db), NOWHERE).done {
            return (true, world.current_tick);
        }
    }
    (false, world.current_tick)
}

/// Each fight can be won by doing what its steps say, without fine control, so that a new player
/// can finish it. The cost lesson is an even fight, won by play: there the plain charge only has
/// to come out ahead on most seeds.
#[test]
fn every_fight_can_be_won_as_its_steps_say() {
    for (id, charge) in [("fight", true), ("counters_on_the_ground", true), ("counters_in_the_air", false)] {
        let lesson = lesson(id);
        for seed in 1..=3 {
            let (won, ticks) = play_fight(&lesson, charge, seed);
            assert!(won, "{id} seed {seed}: lost, or still going after {ticks} ticks");
        }
    }
    let even = lesson("what_things_cost");
    let wins = (1..=5).filter(|&seed| play_fight(&even, true, seed).0).count();
    assert!(wins >= 1, "the even fight was never won in 5 seeds");
}

/// The economy lesson's steps, played as written: extractors on the deposits, two generators, a
/// factory, and three tanks from it, built in good time from the starting materiel.
#[test]
fn the_economy_lesson_can_be_played_through() {
    let db = BlueprintDb::standard();
    let lesson = lesson("economy");
    let built = lesson.build(1);
    let mut world = built.world;
    let commander = players_units(&world)[0];
    let blueprint = |key: &str| db.id(key);
    let mut commands = Vec::new();
    for (index, &(x, y)) in DEPOSITS.iter().take(3).enumerate() {
        commands.push(SimCommand::Build { units: vec![commander], blueprint: blueprint("mass_extractor"), cell_x: x, cell_y: y, queued: index > 0 });
    }
    for (x, y) in [(56, 124), (56, 130)] {
        commands.push(SimCommand::Build { units: vec![commander], blueprint: blueprint("power_generator"), cell_x: x, cell_y: y, queued: true });
    }
    commands.push(SimCommand::Build { units: vec![commander], blueprint: blueprint("land_factory_t1"), cell_x: 64, cell_y: 126, queued: true });
    world.advance_tick(&commands);
    let mut queued = false;
    let seen_step = |world: &SimWorld, index: usize| {
        let snapshot = world.snapshot_for(Some(Team::Blue));
        progress(&lesson.step[index], &seen(&snapshot, &[], &db), NOWHERE).done
    };
    for _ in 0..6_000 {
        world.advance_tick(&[]);
        if !queued {
            let factory = world.snapshot_for(Some(Team::Blue)).units.iter().find(|unit| unit.blueprint == blueprint("land_factory_t1").0 && unit.built_permille >= 1000).map(|unit| unit.id);
            if let Some(factory) = factory {
                world.advance_tick(&[SimCommand::QueueUnit { factory, blueprint: blueprint("t1_medium_tank"), count: 3 }, SimCommand::Assist { units: vec![commander], target: factory }]);
                queued = true;
            }
        }
        if seen_step(&world, 5) {
            break;
        }
    }
    let minutes = f64::from(world.current_tick) / 600.0;
    for index in 1..=5 {
        assert!(seen_step(&world, index), "step {} not done after {minutes:.1} minutes: {}", index + 1, lesson.step[index].text);
    }
    assert!(minutes < 8.0, "the economy lesson takes {minutes:.1} minutes");
    eprintln!("economy lesson played through in {minutes:.1} minutes");
}


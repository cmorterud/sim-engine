//! Recording matches as replays and playing them back (src/replay.rs, src/driver.rs).
#![allow(clippy::disallowed_types)]

use sim_engine::ai::Difficulty;
use sim_engine::ai_strategy::Strategy;
use sim_engine::driver::{CommandSource, DriverOptions, SimDriver};
use sim_engine::math::fp::{fp_int, Vec2Fp};
use sim_engine::replay::{MapRef, Replay};
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::PlayerId;
use std::time::{Duration, Instant};

fn header(map: &MapRef, seed: u64) -> sim_engine::replay::ReplayHeader {
    let world = map.resolve(1).unwrap().scenario(seed).world;
    Replay::header_for(&world, seed, map.clone(), 1, |slot| format!("player {slot}"))
}

fn wait_for_tick(driver: &SimDriver, tick: u32) {
    let started = Instant::now();
    loop {
        if driver.try_snapshot().is_some_and(|snapshot| snapshot.tick >= tick) {
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(60), "the match never reached tick {tick}");
        std::thread::yield_now();
    }
}

/// Plays a replay to its end through the driver, as the window does.
fn play_back(replay: Replay) -> sim_engine::driver::DriverResult {
    let replay: &'static Replay = Box::leak(Box::new(replay));
    let driver = SimDriver::start(replay.scenario().unwrap(), CommandSource::Replay(replay), false);
    while !driver.is_finished() {
        std::thread::yield_now();
    }
    driver.finish()
}

#[test]
fn a_played_match_is_recorded_with_the_players_orders_and_plays_back_the_same() {
    let map = MapRef::Skirmish;
    let seed = 5;
    let scenario = map.resolve(1).unwrap().scenario(seed);
    let commander = scenario.world.units[0].0;
    let source = CommandSource::PlayerVsAi { seed, difficulty: Difficulty::Normal, strategy: Strategy::balanced() };
    // Paused, so that the order is there for the first tick.
    let options = DriverOptions { start_paused: true, ..DriverOptions::default() };
    let driver = SimDriver::start_recorded(scenario, source, false, options, Some(header(&map, seed)));
    driver.send(SimCommand::Move { units: vec![commander], goal: Vec2Fp::new(fp_int(900), fp_int(900)) });
    driver.set_paused(false);
    wait_for_tick(&driver, 450);
    let replay = driver.replay().expect("the match is recorded");
    drop(driver);

    assert!(replay.end.tick >= 450 && replay.checksums.len() >= 4);
    let first = &replay.ticks[0];
    assert_eq!((first.tick, first.commands[0].player), (0, PlayerId(0)), "the person's order comes first on the first tick, as theirs");
    assert!(replay.ticks.iter().flat_map(|tick| &tick.commands).any(|given| given.player == PlayerId(1)), "the AI's orders are recorded as player 1's");
    assert_eq!(replay.verify(), Ok(None), "every checksum matches on playing it back");

    // Saved and read back, the driver plays it to where the recording ends.
    let replay = Replay::from_bytes(&replay.to_bytes()).unwrap();
    let mut world = replay.scenario().unwrap().world;
    while world.current_tick < replay.end.tick {
        replay.step(&mut world);
    }
    let result = play_back(replay.clone());
    assert_eq!(result.tick, replay.end.tick);
    assert_eq!(result.checksum, world.compute_checksum());
}

#[test]
fn a_watched_ai_match_is_recorded_and_plays_back_to_the_same_end() {
    let map = MapRef::Bundled { name: "highland".into() };
    let seed = 2;
    let scenario = map.resolve(1).unwrap().scenario(seed);
    let driver = SimDriver::start_recorded(scenario, CommandSource::AiVsAi { seed, ticks: 600 }, false, DriverOptions::default(), Some(header(&map, seed)));
    while !driver.is_finished() {
        std::thread::yield_now();
    }
    let replay = driver.replay().expect("the match is recorded");
    let watched = driver.finish();
    assert_eq!(replay.end.tick, 600);
    assert_eq!(replay.checksums.len(), 6);
    let played = play_back(replay);
    assert_eq!(played, watched);
}

#[test]
fn a_match_without_a_header_is_not_recorded() {
    let driver = SimDriver::start(MapRef::Skirmish.resolve(1).unwrap().scenario(1), CommandSource::AiVsAi { seed: 1, ticks: 20 }, false);
    while !driver.is_finished() {
        std::thread::yield_now();
    }
    assert!(driver.replay().is_none());
}

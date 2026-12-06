//! Recording matches as replays and playing them back (crates/sim-core/src/replay.rs, src/driver.rs).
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

/// Records an AI match headless, as `--headless --record` does.
fn record_ai_match(map: MapRef, per_team: usize, seed: u64, ticks: u32) -> Replay {
    let mut world = map.resolve(per_team).unwrap().scenario(seed).world;
    let mut brains: Vec<sim_engine::ai::AiBrain> =
        (0..world.players.len()).map(|player| sim_engine::ai::AiBrain::for_player(&world, PlayerId(player as u8), seed, Difficulty::Normal, Strategy::balanced())).collect();
    let mut replay = Replay::new(Replay::header_for(&world, seed, map, per_team, |slot| format!("AI {slot}")));
    while world.current_tick < ticks && world.match_result.is_none() {
        let commands = sim_engine::ai::ai_commands(&world, &mut brains);
        replay.record(world.current_tick, &commands);
        world.advance_tick(&commands.into_iter().map(|given| given.command).collect::<Vec<_>>());
        replay.after_tick(&world);
    }
    replay.finish(&world);
    replay
}

/// A copy of the world, taken anywhere in a match, plays on exactly as the world does: what the
/// replay timeline's seeking stands on (`ecs_copy`).
#[test]
fn a_copied_world_plays_on_exactly_as_the_original() {
    for (map, per_team, ticks, copies) in [(MapRef::Bundled { name: "scattered_isles".into() }, 4, 2_400, [300, 1_200, 2_000]), (MapRef::Skirmish, 1, 9_000, [1_000, 4_000, 7_500])] {
        let replay = record_ai_match(map, per_team, 3, ticks);
        let mut world = replay.scenario().unwrap().world;
        let mut copies_taken = Vec::new();
        while world.current_tick < replay.end.tick {
            if copies.contains(&world.current_tick) {
                copies_taken.push(world.clone());
            }
            replay.step(&mut world);
        }
        let end = world.compute_checksum();
        assert_eq!(Some(end), replay.end.checksum);
        for mut copy in copies_taken {
            let from = copy.current_tick;
            while copy.current_tick < replay.end.tick {
                replay.step(&mut copy);
                if let Some(expected) = replay.checksum_after(copy.current_tick) {
                    assert_eq!(copy.compute_checksum(), expected, "a copy taken at tick {from} parted ways by tick {}", copy.current_tick);
                }
            }
            assert_eq!(copy.compute_checksum(), end);
        }
    }
}

/// A paused replay seeks forwards and back, and lands on the world it had at that tick.
#[test]
fn a_replay_seeks_back_and_forth_while_paused() {
    let replay: &'static Replay = Box::leak(Box::new(record_ai_match(MapRef::Skirmish, 1, 6, 1_200)));
    let checksum_at = |tick: u32| {
        let mut world = replay.scenario().unwrap().world;
        while world.current_tick < tick {
            replay.step(&mut world);
        }
        world.compute_checksum()
    };
    let options = DriverOptions { start_paused: true, linger: true, ..DriverOptions::default() };
    let seek_and_finish = |targets: &[u32]| {
        let driver = SimDriver::start_with(replay.scenario().unwrap(), CommandSource::Replay(replay), false, options);
        for &target in targets {
            driver.seek(target);
            assert!(driver.seeking());
            let started = Instant::now();
            loop {
                let snapshot = driver.try_snapshot();
                if !driver.seeking() && snapshot.is_none_or(|snapshot| snapshot.tick == target.min(1_200)) {
                    break;
                }
                assert!(started.elapsed() < Duration::from_secs(60), "the seek to {target} never finished");
                std::thread::yield_now();
            }
        }
        driver.finish()
    };
    let forward = seek_and_finish(&[900]);
    assert_eq!((forward.tick, forward.checksum), (900, checksum_at(900)));
    let back = seek_and_finish(&[1_100, 250]);
    assert_eq!((back.tick, back.checksum), (250, checksum_at(250)));
    let past_the_end = seek_and_finish(&[5_000]);
    assert_eq!(past_the_end.tick, 1_200);
}

/// The observer's figures: every kill is some enemy's loss, and a long enough match has both.
#[test]
fn kills_and_losses_are_tallied_for_watchers() {
    let replay = record_ai_match(MapRef::Bundled { name: "stillwater".into() }, 2, 2, 9_000);
    let mut world = replay.scenario().unwrap().world;
    while world.current_tick < replay.end.tick {
        replay.step(&mut world);
    }
    let stats = world.player_stats();
    assert_eq!(stats.len(), 4);
    assert_eq!(world.snapshot_for(Some(sim_engine::sim::components::Team::Blue)).player_stats, stats, "the same whoever's sight");
    for team in [sim_engine::sim::components::Team::Blue, sim_engine::sim::components::Team::Red] {
        let of = |wanted: sim_engine::sim::components::Team| stats.iter().zip(&world.players).filter(move |(_, &team)| team == wanted).map(|(stats, _)| stats);
        let kills: u32 = of(team).map(|stats| stats.tally.kills).sum();
        let enemy_losses: u32 = of(team.enemy()).map(|stats| stats.tally.losses).sum();
        assert!(kills > 0, "{team:?} destroyed something in 15 minutes");
        assert!(kills <= enemy_losses, "{team:?}: {kills} kills, but the enemy lost {enemy_losses}");
        let killed: i64 = of(team).map(|stats| stats.tally.mass_killed).sum();
        let lost: i64 = of(team.enemy()).map(|stats| stats.tally.mass_lost).sum();
        assert!(killed <= lost && killed > 0);
        assert!(of(team).all(|stats| stats.units > 0 && stats.army >= 0));
        // The world tally's counts: every side built more than it has standing now, as some
        // were destroyed, and no commander has fallen in a match still being played.
        let built: u32 = of(team).map(|stats| stats.tally.built).sum();
        let standing: u32 = of(team).map(|stats| stats.units).sum();
        let lost: u32 = of(team).map(|stats| stats.tally.losses).sum();
        assert!(built > 0 && built + 2 >= standing && built + 2 >= lost, "{team:?}: built {built}, standing {standing}, lost {lost}");
    }
}

/// A campaign level is recorded with its script's orders as the enemy's, and plays back from
/// the recording alone, with no script running.
#[test]
fn a_campaign_level_is_recorded_and_plays_back_the_same() {
    let map = MapRef::Campaign { id: "the_narrows".into() };
    let seed = 3;
    let scenario = map.resolve(1).unwrap().scenario(seed);
    let driver = SimDriver::start_recorded(scenario, CommandSource::Campaign(0), false, DriverOptions::default(), Some(header(&map, seed)));
    wait_for_tick(&driver, 700);
    let replay = driver.replay().expect("the level is recorded");
    drop(driver);
    assert!(replay.ticks.iter().flat_map(|tick| &tick.commands).any(|given| given.player == PlayerId(1)), "the script's orders are recorded as the enemy's");
    assert_eq!(replay.verify(), Ok(None), "every checksum matches on playing it back");
    let replay = Replay::from_bytes(&replay.to_bytes()).unwrap();
    assert_eq!(replay.header.map, map);
}

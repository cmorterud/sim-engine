//! Two players of an online match, in one process, through a real relay: one hosts, the other
//! joins, both give orders (one also tries to order the other's commander), and after 25
//! seconds of play both worlds must be the same and the relay must have seen no desync.
//!
//! Needs a relay: start `npx wrangler dev` in server/ and run with
//! `RELAY_URL=http://127.0.0.1:8787 cargo test --release --test online_test`. Without
//! RELAY_URL it does nothing.
#![allow(clippy::disallowed_types)]

use std::time::{Duration, Instant};

use sim_engine::math::fp::{Fp, Vec2Fp};
use sim_engine::net::protocol::{build_version, MatchSettings};
use sim_engine::net::{Connecting, Join, OnlineMatch, Step, Waiting};
use sim_engine::replay::MapRef;
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::scenario::Scenario;
use sim_engine::sim::world::SimWorld;

const TICKS: u32 = 250;

struct Player {
    online: OnlineMatch,
    world: SimWorld,
    opening: Vec<SimCommand>,
}

fn wait(mut connecting: Connecting, mut news: impl FnMut(Waiting)) -> OnlineMatch {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        connecting = match connecting.poll().expect("the wait goes on") {
            Step::Started(online) => return *online,
            Step::Waiting(connecting, seen) => {
                seen.into_iter().for_each(&mut news);
                connecting
            }
        };
        assert!(Instant::now() < deadline, "the match did not start");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn two_players_stay_in_step_through_the_relay() {
    let Ok(server) = std::env::var("RELAY_URL") else {
        eprintln!("RELAY_URL is not set: skipping the online test");
        return;
    };
    let (host, guest) = start_pair(&server, 11);
    assert_eq!((host.player.0, guest.player.0), (0, 1));
    assert_eq!(host.settings, guest.settings);

    let mut players: Vec<Player> = [host, guest]
        .into_iter()
        .map(|online| {
            let Scenario { world, opening_commands } = online.scenario().expect("the map builds");
            Player { online, world, opening: opening_commands }
        })
        .collect();
    let commander = |world: &SimWorld, player| world.units.iter().map(|&(id, _)| id).find(|&id| world.owns(player, id)).expect("a unit");
    let (blue, red) = (commander(&players[0].world, players[0].online.player), commander(&players[1].world, players[1].online.player));
    let mut sent = [false, false];
    let deadline = Instant::now() + Duration::from_secs(60);
    while players.iter().any(|player| player.world.current_tick < TICKS) {
        assert!(Instant::now() < deadline, "the match did not reach {TICKS} ticks");
        for (index, player) in players.iter_mut().enumerate() {
            if player.world.current_tick >= 20 && !sent[index] {
                sent[index] = true;
                let east = |id| {
                    let at = player.world.unit_position(id).unwrap();
                    Vec2Fp::new(at.x + Fp::from_num(300), at.y)
                };
                let west = |id| {
                    let at = player.world.unit_position(id).unwrap();
                    Vec2Fp::new(at.x - Fp::from_num(300), at.y)
                };
                // Each sends their own commander east; the guest also tries to send the host's
                // west, which must not move it.
                let orders = if index == 0 { vec![SimCommand::Move { units: vec![blue], goal: east(blue) }] } else { vec![SimCommand::Move { units: vec![red], goal: east(red) }, SimCommand::Move { units: vec![blue], goal: west(blue) }] };
                player.online.send(orders);
            }
            player.online.poll(player.world.current_tick);
            while player.world.current_tick < TICKS {
                let Some(commands) = player.online.next_tick(&player.world, &player.opening) else { break };
                player.world.advance_tick(&commands);
                player.online.ran(&player.world);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    // Give the relay time to compare the last checksums.
    let settle = Instant::now();
    while settle.elapsed() < Duration::from_millis(500) {
        for player in &mut players {
            player.online.poll(player.world.current_tick);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let [a, b] = [&players[0], &players[1]];
    assert_eq!(a.world.compute_checksum(), b.world.compute_checksum(), "both machines play the same match");
    for player in &players {
        let status = player.online.status();
        let status = status.lock().unwrap();
        assert_eq!(status.desync, None, "the relay saw no desync");
        assert_eq!(status.error, None);
    }
    // Both commanders went east: the host's only by the host's order.
    let start = sim_engine::sim::scenario::skirmish(11).world;
    let x = |world: &SimWorld, id| world.unit_position(id).unwrap().x;
    assert!(x(&a.world, blue) > x(&start, blue) + Fp::from_num(100), "the host's commander went where the host sent it");
    assert!(x(&a.world, red) > x(&start, red) + Fp::from_num(100), "the guest's commander went where the guest sent it");
    for player in &mut players {
        player.online.leave();
        player.online.poll(TICKS);
    }
}

/// Hosts a match and joins it as a second player, returning both once it has started.
fn start_pair(server: &str, seed: u64) -> (OnlineMatch, OnlineMatch) {
    let units_hash = sim_engine::sim::blueprints::BlueprintDb::standard().content_hash();
    let settings = MatchSettings { seed, map: MapRef::Skirmish, per_team: 1, fog: true, version: build_version(units_hash) };
    let mut host = Connecting::start(server, &Join::Host(settings), "Host", units_hash, None).expect("host connects");
    host.set_ready(true);
    loop {
        host = match host.poll().expect("hosting works") {
            Step::Waiting(host, Some(Waiting::Joined { match_id, .. })) => {
                let mut guest = Connecting::start(server, &Join::Match(match_id), "Guest", units_hash, None).expect("guest connects");
                guest.set_ready(true);
                let guest = std::thread::spawn(move || wait(guest, |_| {}));
                let host = wait(host, |_| {});
                return (host, guest.join().expect("guest waits"));
            }
            Step::Waiting(host, _) => {
                std::thread::sleep(Duration::from_millis(10));
                host
            }
            Step::Started(_) => panic!("a match of two cannot start with one"),
        };
    }
}

/// Polls both players and runs every tick that has come, until `done` says so or time is up.
fn play_until(players: &mut [Player], seconds: u64, mut done: impl FnMut(&[Player]) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    while !done(players) {
        assert!(Instant::now() < deadline, "timed out at ticks {:?}", players.iter().map(|p| p.world.current_tick).collect::<Vec<_>>());
        for player in players.iter_mut() {
            player.online.poll(player.world.current_tick);
            while let Some(commands) = player.online.next_tick(&player.world, &player.opening) {
                player.world.advance_tick(&commands);
                player.online.ran(&player.world);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_player_who_drops_comes_back_and_the_match_waits_for_them() {
    let Ok(server) = std::env::var("RELAY_URL") else {
        eprintln!("RELAY_URL is not set: skipping the online test");
        return;
    };
    let (host, guest) = start_pair(&server, 12);
    let mut players: Vec<Player> = [host, guest]
        .into_iter()
        .map(|online| {
            let Scenario { world, opening_commands } = online.scenario().expect("the map builds");
            Player { online, world, opening: opening_commands }
        })
        .collect();
    play_until(&mut players, 20, |p| p.iter().all(|player| player.world.current_tick >= 40));

    // The guest's connection drops for 3 s, longer than the relay's 2 s grace: the relay pauses
    // the match for the host, the guest gets back in by itself and the match resumes.
    players[1].online.drop_connection_for(Duration::from_secs(3));
    let mut paused = false;
    play_until(&mut players, 20, |p| {
        let status = p[0].online.status();
        let status = status.lock().unwrap();
        paused |= !status.paused_for.is_empty();
        paused && status.paused_for.is_empty()
    });
    assert!(paused, "the host saw the match paused for the guest");
    let tick_after_pause = players[0].world.current_tick;
    play_until(&mut players, 60, |p| p.iter().all(|player| player.world.current_tick >= tick_after_pause + 150));
    play_until(&mut players, 10, |p| p[0].world.current_tick == p[1].world.current_tick);
    assert_eq!(players[0].world.compute_checksum(), players[1].world.compute_checksum(), "the guest caught up to the same match");
    for player in &players {
        let status = player.online.status();
        let status = status.lock().unwrap();
        assert_eq!(status.reconnecting, None);
        assert_eq!(status.ended, None);
        assert_eq!(status.desync, None);
    }
    for player in &mut players {
        player.online.leave();
        let tick = player.world.current_tick;
        player.online.poll(tick);
    }
}

/// A match's last report reaches the world tally over the desktop's WebSocket, and the answer
/// carries the world's totals for the summary.
#[test]
fn a_match_reports_to_the_world_tally() {
    use sim_engine::sim::world::{MatchResult, PlayerStatsView, PlayerTally, SimSnapshot};
    use sim_engine::world_tally::Reporter;
    let Ok(server) = std::env::var("RELAY_URL") else {
        eprintln!("RELAY_URL is not set: skipping the world tally test");
        return;
    };
    let tally = PlayerTally { built: 30, losses: 12, commanders_lost: 1, ..PlayerTally::default() };
    let snapshot = SimSnapshot { tick: 2_000, match_result: Some(MatchResult::Draw), player_stats: vec![PlayerStatsView { tally, ..PlayerStatsView::default() }; 2], ..SimSnapshot::default() };
    let mut reporter = Reporter::local(&server);
    reporter.note(&snapshot);
    let started = Instant::now();
    loop {
        let line = reporter.line.lock().unwrap().clone();
        if let Some((world, _)) = line.world {
            assert_eq!(line.added.map(|added| (added.built, added.destroyed, added.commanders)), Some((60, 24, 2)));
            assert!(world.built >= 60 && world.commanders >= 2, "the world's totals include this match: {world:?}");
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "no answer from the world tally");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn the_desktop_shares_a_replay_and_gets_its_link() {
    let Ok(server) = std::env::var("RELAY_URL") else {
        eprintln!("RELAY_URL is not set: skipping the online test");
        return;
    };
    use sim_engine::replay::{MapRef, Replay};
    let map = MapRef::Bundled { name: "highland".into() };
    let mut world = map.resolve(1).expect("highland builds").scenario(5).world;
    let mut replay = Replay::new(Replay::header_for(&world, 5, map, 1, |slot| format!("Player {slot}")));
    while world.current_tick < 50 {
        replay.step(&mut world);
        replay.after_tick(&world);
    }
    replay.finish(&world);
    let bytes = replay.to_bytes();
    let link = sim_engine::replay_vault::disk::share(&server, &bytes).expect("the relay keeps it");
    let id = link.rsplit('/').next().expect("a link ends with its id").to_string();
    assert!(link.contains("/r/") && id.len() == 10, "{link}");
    // The same replay shared again is the same link.
    assert_eq!(sim_engine::replay_vault::disk::share(&server, &bytes).expect("shared again"), link);
}

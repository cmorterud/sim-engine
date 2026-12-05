//! The campaign (data/campaign.toml): every level is well formed and builds with both bases
//! standing, and its script (`sim_engine::campaign::Director`) plays the enemy through ordinary
//! commands only, so that a level plays the same every time and its commands, played back with
//! no script at all, give the same match: what a replay does.

use std::collections::BTreeSet;

use sim_engine::campaign::{Director, ALERT_TICKS};
use sim_engine::sim::blueprints::BlueprintDb;
use sim_engine::sim::campaign::{self, ObjectiveState, Outcome};
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::Team;
use sim_engine::sim::scenario::MapSource;
use sim_engine::sim::world::SimWorld;

const SEED: u64 = 7;

fn first_level() -> (SimWorld, Director) {
    let world = MapSource::campaign(0).scenario(SEED).world;
    let director = Director::new(0, &world);
    (world, director)
}

/// Plays the level with an idle player for `ticks`, returning the enemy's commands, tick by tick.
fn play(world: &mut SimWorld, director: &mut Director, ticks: u32) -> Vec<Vec<SimCommand>> {
    let mut log = Vec::new();
    while world.current_tick < ticks && world.match_result.is_none() {
        let commands = director.think(world);
        world.advance_tick(&commands);
        director.update(world);
        log.push(commands);
    }
    log
}

#[test]
fn every_level_is_well_formed() {
    let db = BlueprintDb::standard();
    let all = campaign::all();
    assert!(!all.is_empty());
    let ids: BTreeSet<&str> = all.iter().map(|level| level.id.as_str()).collect();
    assert_eq!(ids.len(), all.len(), "level ids repeat");
    let problems: Vec<String> = all.iter().flat_map(|level| level.problems(&db)).collect();
    assert!(problems.is_empty(), "{problems:#?}");
    for level in all {
        assert!(level.id.chars().all(|letter| letter.is_ascii_lowercase() || letter == '_'), "{} is not a plain id for a page address", level.id);
        assert!(!level.briefing.is_empty() && !level.victory.is_empty() && !level.defeat.is_empty(), "{} needs its text", level.id);
    }
}

/// Every structure fits where the level puts it, and every tag names the units it should.
#[test]
fn every_level_builds_with_both_bases_standing() {
    for (index, level) in campaign::all().iter().enumerate() {
        let world = MapSource::campaign(index).scenario(SEED).world;
        let director = Director::new(index, &world);
        assert!(world.config.fog_of_war, "{}: a level is played in the fog", level.id);
        let snapshot = world.snapshot_for(None);
        for (team, side) in [(Team::Blue, &level.blue), (Team::Red, &level.red)] {
            let wanted: u32 = side.units.iter().map(|group| group.count).sum::<u32>() + u32::from(side.commander.is_some());
            let have = snapshot.units.iter().filter(|unit| unit.team == team).count();
            assert_eq!(have, wanted as usize, "{}: {team:?} starts with {have} units, not {wanted}", level.id);
            for group in &side.units {
                for tag in group.all_tags() {
                    let named: u32 = side.units.iter().filter(|other| other.all_tags().any(|other| other == tag)).map(|other| other.count).sum();
                    assert_eq!(director.tagged(tag), named as usize, "{}: {tag}", level.id);
                }
            }
        }
        assert_eq!(director.tagged("commander"), usize::from(level.red.commander.is_some()), "{}", level.id);
    }
}

/// The level plays the same every time, and the enemy's commands alone, given to a fresh world
/// with no script, play the same match: so a replay of a level plays back as it was played.
#[test]
fn the_script_plays_through_commands_alone() {
    const TICKS: u32 = 4_000;
    let (mut world, mut director) = first_level();
    let log = play(&mut world, &mut director, TICKS);
    let (mut again, mut director_again) = first_level();
    assert_eq!(play(&mut again, &mut director_again, TICKS), log, "the script gave other commands the second time");
    assert_eq!(again.compute_checksum(), world.compute_checksum());
    assert!(log.iter().flatten().count() > 10, "the script hardly did anything");

    let (mut replayed, _) = first_level();
    for commands in &log {
        replayed.advance_tick(commands);
    }
    assert_eq!(replayed.current_tick, world.current_tick);
    assert_eq!(replayed.compute_checksum(), world.compute_checksum(), "the commands alone played a different match");
}

/// The first level's opening, against a player who does nothing: the probe is sent over the
/// south crossing at a minute, with a warning and a flashing marker; the garrison builds and
/// sends waves; and the undefended base falls.
#[test]
fn the_first_level_opens_and_an_idle_player_loses() {
    let level = &campaign::all()[0];
    let (mut world, mut director) = first_level();
    let objective = |id: &str| level.objective.iter().position(|objective| objective.id == id).expect("objective");
    let status = director.status();
    assert_eq!(status.objectives[objective("hold_south")], (ObjectiveState::Active, Some("9 left".to_string())));
    assert_eq!(status.objectives[objective("take_outpost")].0, ObjectiveState::Hidden);

    play(&mut world, &mut director, 610);
    let status = director.status();
    let crossing = level.area.iter().position(|area| area.id == "south_crossing").expect("area");
    assert!(status.alerts.contains(&(crossing, 600 + ALERT_TICKS)), "{:?}", status.alerts);
    let said: Vec<&str> = status.radio.iter().map(|(_, _, text)| text.as_str()).collect();
    assert!(said.iter().any(|text| text.contains("closed")), "{said:?}");
    play(&mut world, &mut director, 900);
    assert!(world.snapshot_for(None).units.iter().any(|unit| unit.team == Team::Red && !unit.is_structure && unit.x / 4096 < 12_400), "the probe did not set off");

    play(&mut world, &mut director, 20 * 600);
    let status = director.status();
    assert!(matches!(status.outcome, Some((Outcome::Lost, _))), "an idle player held out: {:?}", status.outcome);
    assert!(status.radio.iter().any(|(_, _, text)| text.contains("Another wave")), "no wave came");
}

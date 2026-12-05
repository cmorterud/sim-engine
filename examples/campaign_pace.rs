//! Plays a campaign level headless, to tune its pace without playing it: the enemy's script
//! against an idle player, or against the skirmish AI playing the player's side. Prints the
//! radio, each objective as it is given and done, and each side's units every minute.
//!
//! `cargo run --release --example campaign_pace -- the_narrows idle 20`
//! `cargo run --release --example campaign_pace -- the_narrows ai 30`
use sim_engine::ai::{AiBrain, Difficulty};
use sim_engine::ai_strategy::Strategy;
use sim_engine::campaign::Director;
use sim_engine::sim::campaign::{self, ObjectiveState};
use sim_engine::sim::components::{PlayerId, Team};
use sim_engine::sim::scenario::MapSource;

fn main() {
    let id = std::env::args().nth(1).unwrap_or_else(|| campaign::all()[0].id.clone());
    let index = campaign::position(&id).unwrap_or_else(|| panic!("no level {id}"));
    let with_ai = std::env::args().nth(2).as_deref() == Some("ai");
    let minutes: u32 = std::env::args().nth(3).and_then(|text| text.parse().ok()).unwrap_or(20);
    let level = &campaign::all()[index];
    let mut world = MapSource::campaign(index).scenario(1).world;
    let mut director = Director::new(index, &world);
    let mut player = AiBrain::for_player(&world, PlayerId(0), 1, Difficulty::Easy, Strategy::balanced());
    let (mut said, mut states) = (0, Vec::new());
    while world.current_tick < minutes * 600 && world.match_result.is_none() {
        let mut commands = director.think(&world);
        if with_ai {
            commands.extend(player.think(&world));
        }
        world.advance_tick(&commands);
        director.update(&world);
        let status = director.status();
        let time = format!("{:>2}:{:02}", world.current_tick / 600, world.current_tick / 10 % 60);
        for (_, who, text) in &status.radio[said..] {
            println!("{time}  {}: {text}", level.speaker[*who].name);
        }
        said = status.radio.len();
        let now: Vec<ObjectiveState> = status.objectives.iter().map(|(state, _)| *state).collect();
        for (index, state) in now.iter().enumerate() {
            if states.get(index) != Some(state) && *state != ObjectiveState::Hidden {
                println!("{time}  objective {}: {}", level.objective[index].id, if *state == ObjectiveState::Active { "given" } else { "done" });
            }
        }
        states = now;
        if world.current_tick.is_multiple_of(600) {
            let snapshot = world.snapshot_for(None);
            let count = |team: Team| snapshot.units.iter().filter(|unit| unit.team == team && !unit.is_structure).count();
            println!("{time}  -- units: yours {}, the enemy's {}", count(Team::Blue), count(Team::Red));
        }
    }
    println!("ended at {}:{:02}: {:?}", world.current_tick / 600, world.current_tick / 10 % 60, director.status().outcome.map(|(outcome, _)| outcome));
}

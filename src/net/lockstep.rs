//! Lockstep bookkeeping, with no network in it: which turns have arrived, which tick may run
//! next and with what, when to report a checksum, and what the relay has said about the
//! match. `OnlineMatch` feeds it messages from the socket; the driver asks it for ticks.

#![allow(clippy::disallowed_types)]

use std::collections::BTreeMap;
use std::time::Duration;

use web_time::Instant;

use super::protocol::{ClientMessage, PlayerInfo, ServerMessage};
use crate::sim::commands::{PlayerCommand, SimCommand};
use crate::sim::world::SimWorld;

/// What the player is shown about the connection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnlineStatus {
    pub players: Vec<PlayerInfo>,
    /// The first tick whose checksums disagreed, if any did: from there the machines are
    /// playing different matches.
    pub desync: Option<u32>,
    /// Turns that have arrived and not yet run: more than a few means this machine is behind.
    pub backlog: u32,
    /// Why the match ended, or the connection did.
    pub ended: Option<String>,
    /// The last thing the relay complained about.
    pub error: Option<String>,
    /// While the relay has paused the match for players who dropped out: who, and until when
    /// it waits for each before carrying on without them.
    pub paused_for: Vec<(String, Instant)>,
    /// While this machine has lost the relay and is trying to get back: since when.
    pub reconnecting: Option<Instant>,
    /// Once someone has asked for a rematch: its match id, and the players who want it.
    pub rematch: Option<(String, Vec<u8>)>,
}

pub struct Lockstep {
    /// Turns that have arrived and not run, by tick. Turns with no commands are absent.
    turns: BTreeMap<u32, Vec<PlayerCommand>>,
    /// Every turn before this one has arrived.
    known_until: u32,
    hash_every: u32,
    outbox: Vec<ClientMessage>,
    pub status: OnlineStatus,
}

impl Lockstep {
    pub fn new(hash_every: u32) -> Self {
        Self { turns: BTreeMap::new(), known_until: 0, hash_every: hash_every.max(1), outbox: Vec::new(), status: OnlineStatus::default() }
    }

    /// Takes in one message from the relay.
    pub fn receive(&mut self, message: ServerMessage) {
        match message {
            ServerMessage::Turn(turn) => self.arrived(turn.turn, turn.read()),
            ServerMessage::Catchup { turns, next_turn } => {
                // Coming back mid-match, the log repeats turns this machine already has (and
                // may have run): only the ones it missed are new.
                let known = self.known_until;
                for turn in turns.into_iter().filter(|turn| turn.turn >= known) {
                    self.arrived(turn.turn, turn.read());
                }
                self.known_until = self.known_until.max(next_turn);
            }
            ServerMessage::Players { players } | ServerMessage::Welcome { players, .. } | ServerMessage::Start { players, .. } => self.status.players = players,
            ServerMessage::Desync { tick, .. } => {
                self.status.desync = Some(self.status.desync.map_or(tick, |first| first.min(tick)));
            }
            ServerMessage::Ended { reason } => self.status.ended = Some(reason),
            ServerMessage::Error { message } => self.status.error = Some(message),
            ServerMessage::Paused { waiting } => {
                let now = Instant::now();
                self.status.paused_for = waiting.into_iter().map(|player| (player.name, now + Duration::from_secs(player.seconds_left.into()))).collect();
            }
            ServerMessage::Resumed => self.status.paused_for.clear(),
            ServerMessage::Rematch { match_id, asked } => self.status.rematch = Some((match_id, asked)),
            ServerMessage::Countdown { .. } => {}
            ServerMessage::Pong { .. } => {}
        }
    }

    fn arrived(&mut self, turn: u32, commands: Vec<PlayerCommand>) {
        if !commands.is_empty() {
            self.turns.insert(turn, commands);
        }
        self.known_until = self.known_until.max(turn + 1);
    }

    /// Turns that have arrived and not yet run, with the world at `tick`.
    pub fn backlog(&self, tick: u32) -> u32 {
        self.known_until.saturating_sub(tick)
    }

    /// The commands for the world's next tick, each cut down to its sender's own units, or
    /// `None` if its turn has not arrived. `opening` is the scenario's, given on tick 0.
    pub fn next_tick(&mut self, world: &SimWorld, opening: &[SimCommand]) -> Option<Vec<SimCommand>> {
        let tick = world.current_tick;
        if tick >= self.known_until {
            return None;
        }
        let mut commands = if tick == 0 { opening.to_vec() } else { Vec::new() };
        if let Some(given) = self.turns.remove(&tick) {
            commands.extend(world.owned_commands(&given));
        }
        Some(commands)
    }

    /// After a tick has run: reports the world's checksum when one is due.
    pub fn ran(&mut self, world: &SimWorld) {
        let tick = world.current_tick;
        if tick > 0 && tick.is_multiple_of(self.hash_every) {
            self.outbox.push(ClientMessage::Hash { tick, checksum: world.compute_checksum().to_string() });
        }
        self.status.backlog = self.backlog(tick);
    }

    pub fn send(&mut self, message: ClientMessage) {
        self.outbox.push(message);
    }

    /// What is waiting to go to the relay.
    pub fn take_outbox(&mut self) -> Vec<ClientMessage> {
        std::mem::take(&mut self.outbox)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::protocol::RawTurn;
    use crate::sim::components::{PlayerId, SimId};

    fn turn(turn: u32, commands: &[PlayerCommand]) -> ServerMessage {
        ServerMessage::Turn(RawTurn { turn, commands: commands.iter().map(|command| serde_json::to_value(command).unwrap()).collect() })
    }

    #[test]
    fn a_tick_waits_for_its_turn_and_runs_its_commands_in_order() {
        let mut world = crate::sim::scenario::skirmish(1).world;
        let blue = world.players_of(crate::sim::components::Team::Blue).next().unwrap();
        let red = world.players_of(crate::sim::components::Team::Red).next().unwrap();
        let own = |player: PlayerId| world.units.iter().map(|&(id, _)| id).find(|&id| world.owns(player, id)).unwrap();
        let (blue_unit, red_unit) = (own(blue), own(red));
        let mut lockstep = Lockstep::new(100);
        assert_eq!(lockstep.next_tick(&world, &[]), None, "no turn yet, no tick");

        lockstep.receive(turn(0, &[]));
        assert_eq!(lockstep.next_tick(&world, &[]), Some(vec![]));
        world.advance_tick(&[]);
        assert_eq!(lockstep.next_tick(&world, &[]), None);

        // Red tries to stop Blue's unit along with its own: only its own is kept.
        let stop = |units| SimCommand::Stop { units };
        lockstep.receive(turn(1, &[PlayerCommand { player: blue, command: stop(vec![blue_unit]) }, PlayerCommand { player: red, command: stop(vec![blue_unit, red_unit]) }, PlayerCommand { player: red, command: stop(vec![blue_unit]) }]));
        assert_eq!(lockstep.next_tick(&world, &[]), Some(vec![stop(vec![blue_unit]), stop(vec![red_unit])]));
    }

    #[test]
    fn catching_up_knows_the_empty_turns_too() {
        let world = crate::sim::scenario::skirmish(1).world;
        let mut lockstep = Lockstep::new(100);
        let command = PlayerCommand { player: PlayerId(0), command: SimCommand::Stop { units: vec![SimId(999_999)] } };
        let ServerMessage::Turn(raw) = turn(40, &[command]) else { unreachable!() };
        lockstep.receive(ServerMessage::Catchup { turns: vec![raw], next_turn: 120 });
        assert_eq!(lockstep.backlog(0), 120);
        assert_eq!(lockstep.next_tick(&world, &[]), Some(vec![]));
    }

    #[test]
    fn coming_back_takes_only_the_turns_it_missed() {
        let mut world = crate::sim::scenario::skirmish(1).world;
        let mut lockstep = Lockstep::new(100);
        let stop = |turn_at| {
            let ServerMessage::Turn(raw) = turn(turn_at, &[PlayerCommand { player: PlayerId(0), command: SimCommand::Stop { units: vec![SimId(999_999)] } }]) else { unreachable!() };
            raw
        };
        lockstep.receive(ServerMessage::Turn(stop(0)));
        lockstep.receive(turn(1, &[]));
        for _ in 0..2 {
            let commands = lockstep.next_tick(&world, &[]).unwrap();
            world.advance_tick(&commands);
        }
        // Back after a drop: the log has turn 0 again, which already ran, and turn 5, missed.
        lockstep.receive(ServerMessage::Catchup { turns: vec![stop(0), stop(5)], next_turn: 8 });
        assert_eq!(lockstep.turns.keys().copied().collect::<Vec<_>>(), vec![5], "turn 0 is not queued again");
        assert_eq!(lockstep.backlog(world.current_tick), 6);
    }

    #[test]
    fn the_relay_pausing_and_resuming_shows_in_the_status() {
        let mut lockstep = Lockstep::new(100);
        lockstep.receive(serde_json::from_str(r#"{"t":"paused","waiting":[{"slot":1,"name":"Ben","seconds_left":42}]}"#).unwrap());
        let (name, until) = &lockstep.status.paused_for[0];
        assert_eq!(name, "Ben");
        assert!(until.saturating_duration_since(Instant::now()) > Duration::from_secs(40));
        lockstep.receive(serde_json::from_str(r#"{"t":"resumed"}"#).unwrap());
        assert!(lockstep.status.paused_for.is_empty());
    }

    #[test]
    fn checksums_go_out_every_hundred_ticks() {
        let mut world = crate::sim::scenario::skirmish(1).world;
        let mut lockstep = Lockstep::new(100);
        for _ in 0..200 {
            world.advance_tick(&[]);
            lockstep.ran(&world);
        }
        let hashes: Vec<u32> = lockstep.take_outbox().into_iter().filter_map(|message| if let ClientMessage::Hash { tick, .. } = message { Some(tick) } else { None }).collect();
        assert_eq!(hashes, vec![100, 200]);
    }
}

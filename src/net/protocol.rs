//! The messages between the game and the online relay (server/), as JSON text over one
//! WebSocket a player. server/src/protocol.ts is the other half: keep the two in step, and
//! bump `PROTOCOL` on both sides when they change.

use serde::{Deserialize, Serialize};

use crate::replay::MapRef;
use crate::sim::commands::{PlayerCommand, SimCommand};

pub const PROTOCOL: u32 = 3;

/// What a match is played on, chosen by whoever hosts it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchSettings {
    /// At most 2^53, so that the relay, which reads it as a JavaScript number, keeps it exact.
    pub seed: u64,
    pub map: MapRef,
    pub per_team: usize,
    pub fog: bool,
    /// The build every player must run (`build_version`): another build would play another match.
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub slot: u8,
    pub name: String,
    pub connected: bool,
    /// Ready to start: the match starts once every seat is taken and every player is ready.
    #[serde(default)]
    pub ready: bool,
}

/// A player the match is paused for, and how long it will still wait for them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwaitedPlayer {
    pub slot: u8,
    pub name: String,
    pub seconds_left: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotChecksum {
    pub slot: u8,
    pub checksum: String,
}

/// A turn as the relay sends it: the commands each stay raw JSON until they are read, so that
/// one a client cannot read (a newer build's, a broken one) is dropped on its own, the same way
/// on every machine, rather than losing the whole turn.
#[derive(Clone, Debug, Deserialize)]
pub struct RawTurn {
    pub turn: u32,
    pub commands: Vec<serde_json::Value>,
}

impl RawTurn {
    pub fn read(&self) -> Vec<PlayerCommand> {
        self.commands.iter().filter_map(|value| PlayerCommand::deserialize(value).ok()).collect()
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum ClientMessage {
    Hello {
        protocol: u32,
        version: String,
        name: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        token: Option<String>,
    },
    Orders {
        commands: Vec<SimCommand>,
    },
    /// The world's checksum after `tick`, as text, since JavaScript numbers cannot hold a u64.
    Hash {
        tick: u32,
        checksum: String,
    },
    /// Ready to start, or not after all.
    Ready {
        ready: bool,
    },
    /// Asks for a rematch: the same players and map, sides swapped, a new seed.
    Rematch,
    Leave,
    Ping {
        id: u32,
    },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum ServerMessage {
    Welcome { match_id: String, slot: u8, token: String, settings: MatchSettings, players: Vec<PlayerInfo> },
    Players { players: Vec<PlayerInfo> },
    Start { settings: MatchSettings, players: Vec<PlayerInfo>, turn_ms: u32, hash_every: u32 },
    Turn(RawTurn),
    /// Every turn so far that had commands, for a player who joins late or comes back; every
    /// turn before `next_turn` that is not here had none.
    Catchup { turns: Vec<RawTurn>, next_turn: u32 },
    Desync { tick: u32, checksums: Vec<SlotChecksum> },
    Ended { reason: String },
    Error { message: String },
    Pong { id: u32 },
    /// The relay holds the turn clock until these players come back or their wait runs out.
    Paused { waiting: Vec<AwaitedPlayer> },
    /// The turn clock runs again.
    Resumed,
    /// The match starts in this many seconds, or (`None`) the countdown stopped.
    Countdown { seconds: Option<u32> },
    /// A rematch exists, with this match's seats and tokens; `asked` are the players who want it.
    Rematch { match_id: String, asked: Vec<u8> },
}

/// This build, as far as playing the same match goes: the unit data and the game's version.
/// Two builds that differ only in code the version does not catch are caught by the checksums.
pub fn build_version(units_hash: u64) -> String {
    format!("{}-{units_hash:016x}", env!("CARGO_PKG_VERSION"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::fp::{Fp, Vec2Fp};
    use crate::sim::components::{PlayerId, SimId};

    #[test]
    fn messages_read_as_the_relay_writes_them() {
        let turn: ServerMessage = serde_json::from_str(r#"{"t":"turn","turn":7,"commands":[{"player":1,"command":{"Stop":{"units":[4]}}},{"player":0,"command":{"Nonsense":{}}}]}"#).unwrap();
        let ServerMessage::Turn(turn) = turn else { panic!("a turn") };
        assert_eq!(turn.turn, 7);
        // The command this build cannot read is dropped; the other stays.
        assert_eq!(turn.read(), vec![PlayerCommand { player: PlayerId(1), command: SimCommand::Stop { units: vec![SimId(4)] } }]);

        let start: ServerMessage = serde_json::from_str(r#"{"t":"start","settings":{"seed":9,"map":"Skirmish","per_team":1,"fog":true,"version":"v"},"players":[{"slot":0,"name":"Ann","connected":true}],"turn_ms":100,"hash_every":100}"#).unwrap();
        assert!(matches!(start, ServerMessage::Start { settings: MatchSettings { seed: 9, map: MapRef::Skirmish, .. }, .. }));
    }

    #[test]
    fn orders_go_out_tagged_and_exact() {
        let goal = Vec2Fp::new(Fp::from_bits(123_457), Fp::from_bits(-5));
        let text = serde_json::to_string(&ClientMessage::Orders { commands: vec![SimCommand::Move { units: vec![SimId(3)], goal }] }).unwrap();
        assert_eq!(text, r#"{"t":"orders","commands":[{"Move":{"units":[3],"goal":[123457,-5]}}]}"#);
        let hello = serde_json::to_string(&ClientMessage::Hello { protocol: 1, version: "v".into(), name: "Ann".into(), token: None }).unwrap();
        assert_eq!(hello, r#"{"t":"hello","protocol":1,"version":"v","name":"Ann"}"#);
    }
}

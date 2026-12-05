//! Online play: lockstep through a relay (server/, a Cloudflare Worker). Every player's
//! machine runs the whole match; the relay only gathers each 100 ms turn's commands and sends
//! them to everyone, who all apply them on the same tick. The plan is in docs/online-play.md.
//!
//! This is presentation code, like the driver: it handles sockets and wall-clock waits, and
//! hands the simulation nothing but whole turns of commands.

pub mod lockstep;
pub mod protocol;
pub mod socket;

use std::sync::{Arc, Mutex};

use lockstep::{Lockstep, OnlineStatus};
use protocol::{build_version, ClientMessage, MatchSettings, ServerMessage, PROTOCOL};
use socket::{Incoming, Socket};

use crate::sim::commands::SimCommand;
use crate::sim::components::{PlayerId, Team};
use crate::sim::scenario::Scenario;
use crate::sim::world::SimWorld;

/// How to get into a match.
#[derive(Clone, Debug)]
pub enum Join {
    /// Make a new one with these settings, and wait for someone to join it.
    Host(MatchSettings),
    /// Join the match with this id.
    Match(String),
}

/// A match that has started: the socket, the lockstep state, and who this player is.
pub struct OnlineMatch {
    socket: Socket,
    lockstep: Lockstep,
    pub settings: MatchSettings,
    pub match_id: String,
    pub player: PlayerId,
    /// Shared with whoever shows the connection's state to the player.
    status: Arc<Mutex<OnlineStatus>>,
}

/// What a connection reports while it waits for a match to start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Waiting {
    /// The match exists and has this id, for others to join with, and this many of its seats
    /// are taken.
    Joined { match_id: String, players: usize, capacity: usize },
}

/// A connection that has not yet seen the match start.
pub struct Connecting {
    socket: Socket,
    match_id: Option<String>,
    slot: Option<u8>,
    early: Vec<ServerMessage>,
    capacity: usize,
}

/// The relay's WebSocket address for a join, from its base address (`https://…` or `http://…`).
fn socket_url(server: &str, join: &Join) -> String {
    let base = server.trim_end_matches('/').replacen("https://", "wss://", 1).replacen("http://", "ws://", 1);
    match join {
        Join::Host(settings) => {
            let settings = serde_json::to_string(settings).expect("settings serialize");
            format!("{base}/api/host?settings={}", percent_encode(&settings))
        }
        Join::Match(id) => format!("{base}/api/matches/{}/ws", id.trim().to_lowercase()),
    }
}

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

impl Connecting {
    /// Opens the connection and says hello. `units_hash` is this build's unit data.
    pub fn start(server: &str, join: &Join, name: &str, units_hash: u64) -> Result<Self, String> {
        let socket = Socket::connect(&socket_url(server, join))?;
        let hello = ClientMessage::Hello { protocol: PROTOCOL, version: build_version(units_hash), name: name.to_string(), token: None };
        socket.send(serde_json::to_string(&hello).expect("hello serializes"));
        let capacity = match join {
            Join::Host(settings) => settings.per_team.max(1) * 2,
            Join::Match(_) => 2,
        };
        Ok(Self { socket, match_id: None, slot: None, early: Vec::new(), capacity })
    }

    /// Reads what has come in: the started match once it starts, or this connection back
    /// with how the wait is going. An error ends the wait.
    pub fn poll(mut self) -> Result<Step, String> {
        let mut progress = None;
        let mut incoming = self.socket.poll().into_iter();
        while let Some(next) = incoming.next() {
            let text = match next {
                Incoming::Text(text) => text,
                Incoming::Closed(why) => return Err(why),
            };
            let Ok(message) = serde_json::from_str::<ServerMessage>(&text) else { continue };
            match message {
                ServerMessage::Error { message } => return Err(message),
                ServerMessage::Ended { reason } => return Err(format!("the match ended: {reason}")),
                ServerMessage::Welcome { match_id, slot, settings, players, .. } => {
                    self.capacity = settings.per_team.max(1) * 2;
                    progress = Some(Waiting::Joined { match_id: match_id.clone(), players: players.len(), capacity: self.capacity });
                    self.match_id = Some(match_id);
                    self.slot = Some(slot);
                }
                ServerMessage::Players { players } => {
                    if let Some(match_id) = &self.match_id {
                        progress = Some(Waiting::Joined { match_id: match_id.clone(), players: players.len(), capacity: self.capacity });
                    }
                }
                ServerMessage::Start { settings, players, hash_every, .. } => {
                    let (Some(match_id), Some(slot)) = (self.match_id.take(), self.slot) else { return Err("the match started before it said who this player is".into()) };
                    let mut lockstep = Lockstep::new(hash_every);
                    lockstep.receive(ServerMessage::Players { players });
                    for message in self.early.drain(..) {
                        lockstep.receive(message);
                    }
                    // Turns can follow the start in the same read.
                    for rest in incoming {
                        match rest {
                            Incoming::Text(text) => {
                                if let Ok(message) = serde_json::from_str::<ServerMessage>(&text) {
                                    lockstep.receive(message);
                                }
                            }
                            Incoming::Closed(why) => lockstep.status.ended = Some(format!("disconnected: {why}")),
                        }
                    }
                    return Ok(Step::Started(Box::new(OnlineMatch { socket: self.socket, lockstep, settings, match_id, player: PlayerId(slot), status: Arc::default() })));
                }
                other => self.early.push(other),
            }
        }
        Ok(Step::Waiting(self, progress))
    }
}

/// Where a wait for a match to start has got to.
pub enum Step {
    Started(Box<OnlineMatch>),
    /// Still waiting; with news, if there is any.
    Waiting(Connecting, Option<Waiting>),
}

impl OnlineMatch {
    /// The match's world, as every player builds it from the same settings.
    pub fn scenario(&self) -> Result<Scenario, String> {
        let source = self.settings.map.resolve(self.settings.per_team)?;
        Ok(source.scenario(self.settings.seed).with_fog_of_war(self.settings.fog))
    }

    /// This player's team in `world`.
    pub fn team(&self, world: &SimWorld) -> Team {
        world.players.get(self.player.index()).copied().unwrap_or(Team::Blue)
    }

    /// A handle on the connection's state, for showing it.
    pub fn status(&self) -> Arc<Mutex<OnlineStatus>> {
        Arc::clone(&self.status)
    }

    /// Reads what has come in and sends what is waiting.
    pub fn poll(&mut self, tick: u32) {
        for incoming in self.socket.poll() {
            match incoming {
                Incoming::Text(text) => {
                    if let Ok(message) = serde_json::from_str::<ServerMessage>(&text) {
                        self.lockstep.receive(message);
                    }
                }
                Incoming::Closed(why) => {
                    if self.lockstep.status.ended.is_none() {
                        self.lockstep.status.ended = Some(format!("disconnected: {why}"));
                    }
                }
            }
        }
        for message in self.lockstep.take_outbox() {
            self.socket.send(serde_json::to_string(&message).expect("messages serialize"));
        }
        self.lockstep.status.backlog = self.lockstep.backlog(tick);
        if let Ok(mut status) = self.status.lock() {
            if *status != self.lockstep.status {
                status.clone_from(&self.lockstep.status);
            }
        }
    }

    /// Sends this player's orders, for the next turn the relay closes.
    pub fn send(&mut self, commands: Vec<SimCommand>) {
        if !commands.is_empty() {
            self.lockstep.send(ClientMessage::Orders { commands });
        }
    }

    /// The next tick's commands, if its turn has come (`Lockstep::next_tick`).
    pub fn next_tick(&mut self, world: &SimWorld, opening: &[SimCommand]) -> Option<Vec<SimCommand>> {
        self.lockstep.next_tick(world, opening)
    }

    /// After each tick.
    pub fn ran(&mut self, world: &SimWorld) {
        self.lockstep.ran(world);
    }

    /// Turns waiting to run, with the world at `tick`.
    pub fn backlog(&self, tick: u32) -> u32 {
        self.lockstep.backlog(tick)
    }

    pub fn is_over(&self) -> bool {
        self.lockstep.status.ended.is_some()
    }

    /// Tells the relay this player is leaving for good.
    pub fn leave(&mut self) {
        self.socket.send(serde_json::to_string(&ClientMessage::Leave).expect("serializes"));
    }
}

/// Waits, blocking, for a match to start, printing how it goes. For the desktop, before the
/// window opens.
#[cfg(not(target_arch = "wasm32"))]
pub fn connect_and_wait(server: &str, join: &Join, name: &str, units_hash: u64) -> Result<OnlineMatch, String> {
    let mut connecting = Connecting::start(server, join, name, units_hash)?;
    let mut last = None;
    loop {
        connecting = match connecting.poll()? {
            Step::Started(online) => return Ok(*online),
            Step::Waiting(connecting, Some(news)) => {
                if last.as_ref() != Some(&news) {
                    let Waiting::Joined { match_id, players, capacity } = &news;
                    println!("online match {match_id}: {players} of {capacity} players; others join with --online {server} --join {match_id}");
                    last = Some(news);
                }
                connecting
            }
            Step::Waiting(connecting, None) => {
                std::thread::sleep(std::time::Duration::from_millis(20));
                connecting
            }
        };
    }
}

//! Online play: lockstep through a relay (server/, a Cloudflare Worker). Every player's
//! machine runs the whole match; the relay only gathers each 100 ms turn's commands and sends
//! them to everyone, who all apply them on the same tick. The plan is in docs/online-play.md.
//!
//! This is presentation code, like the driver: it handles sockets and wall-clock waits, and
//! hands the simulation nothing but whole turns of commands.
#![allow(clippy::disallowed_types)]

pub mod lockstep;
pub mod protocol;
pub mod socket;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use web_time::Instant;

use lockstep::{Lockstep, OnlineStatus};
use protocol::{build_version, ClientMessage, MatchSettings, PlayerInfo, ServerMessage, PROTOCOL};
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

/// What it takes to sit in this player's seat again: from a new connection after a drop, or
/// after the game restarts, if whoever runs it saves this (the relay hands out the token).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    pub server: String,
    pub match_id: String,
    pub token: String,
}

/// A match that has started: the socket, the lockstep state, and who this player is.
pub struct OnlineMatch {
    /// None while the connection is lost and a new one is not yet open.
    socket: Option<Socket>,
    lockstep: Lockstep,
    pub settings: MatchSettings,
    pub match_id: String,
    pub player: PlayerId,
    /// Shared with whoever shows the connection's state to the player.
    status: Arc<Mutex<OnlineStatus>>,
    server: String,
    name: String,
    version: String,
    token: String,
    /// Set once this player has said they are leaving: a closed connection is then the end.
    leaving: bool,
    /// While the connection is lost: how getting it back is going.
    reconnect: Option<Reconnect>,
    /// Set by whoever shows the match's end, to ask the relay for a rematch.
    rematch_wanted: Arc<AtomicBool>,
}

/// Getting a lost connection back.
struct Reconnect {
    since: Instant,
    attempts: u32,
    next_try: Instant,
    /// A new connection is open and has said hello; waiting for the relay's welcome.
    hello_sent: bool,
}

/// How long a lost connection is tried again before the match is given up for lost. The relay
/// pauses the match for a minute and then plays on, so coming back later still catches up.
const RECONNECT_FOR: Duration = Duration::from_secs(180);

/// The wait before each new try: quick at first, then every few seconds.
fn reconnect_delay(attempts: u32) -> Duration {
    Duration::from_millis((500u64 << attempts.min(4)).min(5_000))
}

/// What a connection reports while it waits for a match to start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Waiting {
    /// The match exists and has this id, for others to join with: who is in it so far (this
    /// player in `slot`), how many seats it has, and the countdown to the start, if one runs.
    Joined { match_id: String, slot: u8, players: Vec<PlayerInfo>, capacity: usize, countdown: Option<u32> },
}

/// A connection that has not yet seen the match start.
pub struct Connecting {
    socket: Socket,
    match_id: Option<String>,
    slot: Option<u8>,
    early: Vec<ServerMessage>,
    capacity: usize,
    server: String,
    name: String,
    version: String,
    token: Option<String>,
    players: Vec<PlayerInfo>,
    countdown: Option<u32>,
    /// Ready or not, to tell the relay once it has seated this player.
    ready: Option<bool>,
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
    /// Opens the connection and says hello. `units_hash` is this build's unit data; `token`,
    /// from a saved `Seat`, takes that seat in a match again instead of a new one.
    pub fn start(server: &str, join: &Join, name: &str, units_hash: u64, token: Option<String>) -> Result<Self, String> {
        let socket = Socket::connect(&socket_url(server, join))?;
        let version = build_version(units_hash);
        let hello = ClientMessage::Hello { protocol: PROTOCOL, version: version.clone(), name: name.to_string(), token: token.clone() };
        socket.send(serde_json::to_string(&hello).expect("hello serializes"));
        let capacity = match join {
            Join::Host(settings) => settings.per_team.max(1) * 2,
            Join::Match(_) => 2,
        };
        Ok(Self { socket, match_id: None, slot: None, early: Vec::new(), capacity, server: server.to_string(), name: name.to_string(), version, token, players: Vec::new(), countdown: None, ready: None })
    }

    /// Tells the relay this player is ready to start, or no longer is: now, or as soon as it
    /// has given them a seat.
    pub fn set_ready(&mut self, ready: bool) {
        self.ready = Some(ready);
        if self.slot.is_some() {
            self.socket.send(serde_json::to_string(&ClientMessage::Ready { ready }).expect("serializes"));
        }
    }

    fn news(&self) -> Option<Waiting> {
        Some(Waiting::Joined { match_id: self.match_id.clone()?, slot: self.slot?, players: self.players.clone(), capacity: self.capacity, countdown: self.countdown })
    }

    /// This player's seat, once the relay has given them one.
    pub fn seat(&self) -> Option<Seat> {
        Some(Seat { server: self.server.clone(), match_id: self.match_id.clone()?, token: self.token.clone()? })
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
                ServerMessage::Welcome { match_id, slot, settings, players, token } => {
                    self.token = Some(token);
                    self.capacity = settings.per_team.max(1) * 2;
                    self.match_id = Some(match_id);
                    self.slot = Some(slot);
                    self.players = players;
                    progress = self.news();
                    if let Some(ready) = self.ready {
                        self.socket.send(serde_json::to_string(&ClientMessage::Ready { ready }).expect("serializes"));
                    }
                }
                ServerMessage::Players { players } => {
                    self.players = players;
                    progress = self.news();
                }
                ServerMessage::Countdown { seconds } => {
                    self.countdown = seconds;
                    progress = self.news();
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
                    let online = OnlineMatch {
                        socket: Some(self.socket),
                        lockstep,
                        settings,
                        match_id,
                        player: PlayerId(slot),
                        status: Arc::default(),
                        server: self.server,
                        name: self.name,
                        version: self.version,
                        token: self.token.unwrap_or_default(),
                        leaving: false,
                        reconnect: None,
                        rematch_wanted: Arc::default(),
                    };
                    return Ok(Step::Started(Box::new(online)));
                }
                other => self.early.push(other),
            }
        }
        Ok(Step::Waiting(self, progress))
    }
}

/// Where a wait for a match to start has got to.
// Waiting is the common case, handed back by value every poll; the match itself is boxed.
#[allow(clippy::large_enum_variant)]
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

    /// The name this player plays under.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// This player's seat, to come back to the match after the game restarts.
    pub fn seat(&self) -> Seat {
        Seat { server: self.server.clone(), match_id: self.match_id.clone(), token: self.token.clone() }
    }

    /// A switch that asks the relay for a rematch when set: the same players and map, sides
    /// swapped. The relay's answer shows in the status (`OnlineStatus::rematch`).
    pub fn rematch_switch(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.rematch_wanted)
    }

    /// Reads what has come in and sends what is waiting. A lost connection is opened again
    /// here, a few times a second at first; the relay then sends the turns missed meanwhile.
    pub fn poll(&mut self, tick: u32) {
        self.try_reconnect();
        let incoming = self.socket.as_ref().map(Socket::poll).unwrap_or_default();
        for incoming in incoming {
            match incoming {
                Incoming::Text(text) => {
                    let Ok(message) = serde_json::from_str::<ServerMessage>(&text) else { continue };
                    if self.reconnect.is_some() {
                        match &message {
                            ServerMessage::Welcome { .. } => {
                                self.reconnect = None;
                                self.lockstep.status.reconnecting = None;
                            }
                            // Turned away (the match is over, say): no use trying again.
                            ServerMessage::Error { message } => self.lockstep.status.ended = Some(format!("cannot rejoin the match: {message}")),
                            _ => {}
                        }
                    }
                    self.lockstep.receive(message);
                }
                Incoming::Closed(why) => self.lost(why),
            }
        }
        if self.rematch_wanted.swap(false, Ordering::Relaxed) {
            self.lockstep.send(ClientMessage::Rematch);
        }
        let outbox = self.lockstep.take_outbox();
        // Orders given while the connection is down are dropped rather than sent late.
        if let (Some(socket), None) = (&self.socket, &self.reconnect) {
            for message in outbox {
                socket.send(serde_json::to_string(&message).expect("messages serialize"));
            }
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
        self.leaving = true;
        if let Some(socket) = &self.socket {
            socket.send(serde_json::to_string(&ClientMessage::Leave).expect("serializes"));
        }
    }

    /// The connection has closed: try again, unless the match is over, this player left, or
    /// the seat is now played from somewhere else.
    fn lost(&mut self, why: String) {
        self.socket = None;
        let status = &mut self.lockstep.status;
        if status.ended.is_some() {
            return;
        }
        if self.leaving || why.contains("replaced") {
            status.ended = Some(if self.leaving { format!("disconnected: {why}") } else { "this seat is now played from another window".to_string() });
            self.reconnect = None;
            status.reconnecting = None;
            return;
        }
        let now = Instant::now();
        let reconnect = self.reconnect.get_or_insert(Reconnect { since: now, attempts: 0, next_try: now, hello_sent: false });
        if now.duration_since(reconnect.since) > RECONNECT_FOR {
            status.ended = Some(format!("lost the connection to the relay: {why}"));
            self.reconnect = None;
            status.reconnecting = None;
            return;
        }
        reconnect.next_try = now + reconnect_delay(reconnect.attempts);
        reconnect.attempts += 1;
        reconnect.hello_sent = false;
        status.reconnecting = Some(reconnect.since);
    }

    /// Opens a new connection when the next try is due, and asks for this player's seat back.
    fn try_reconnect(&mut self) {
        let Some(reconnect) = &mut self.reconnect else { return };
        if reconnect.hello_sent || Instant::now() < reconnect.next_try {
            return;
        }
        match Socket::connect(&socket_url(&self.server, &Join::Match(self.match_id.clone()))) {
            Ok(socket) => {
                let hello = ClientMessage::Hello { protocol: PROTOCOL, version: self.version.clone(), name: self.name.clone(), token: Some(self.token.clone()) };
                socket.send(serde_json::to_string(&hello).expect("hello serializes"));
                self.socket = Some(socket);
                reconnect.hello_sent = true;
            }
            Err(why) => self.lost(why),
        }
    }

    /// Drops the connection as a network failure would, and tries again only after `away`.
    /// For tests of coming back.
    #[doc(hidden)]
    pub fn drop_connection_for(&mut self, away: Duration) {
        self.lost("dropped by a test".into());
        if let Some(reconnect) = &mut self.reconnect {
            reconnect.next_try = Instant::now() + away;
        }
    }
}

/// Waits, blocking, for a match to start, printing how it goes. For the desktop, before the
/// window opens.
#[cfg(not(target_arch = "wasm32"))]
pub fn connect_and_wait(server: &str, join: &Join, name: &str, units_hash: u64, token: Option<String>) -> Result<OnlineMatch, String> {
    let mut connecting = Connecting::start(server, join, name, units_hash, token)?;
    // Starting the game from the command line is being ready.
    connecting.set_ready(true);
    let mut last = None;
    loop {
        connecting = match connecting.poll()? {
            Step::Started(online) => return Ok(*online),
            Step::Waiting(connecting, Some(news)) => {
                if last.as_ref() != Some(&news) {
                    let Waiting::Joined { match_id, players, capacity, countdown, .. } = &news;
                    let names: Vec<&str> = players.iter().map(|player| player.name.as_str()).collect();
                    let starting = countdown.map(|seconds| format!("; starting in {seconds} s")).unwrap_or_default();
                    println!("online match {match_id}: {} of {capacity} players ({}){starting}; others join with --online {server} --join {match_id}", players.len(), names.join(", "));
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

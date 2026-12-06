//! The world tally: every match adds what it built and destroyed to four totals across every
//! match anyone has played (server/src/world.rs). A match reports its running totals every 5
//! minutes of play and once at the end, to the relay's `/api/world/report`; the answer carries
//! the world's totals, which the match summary shows with this match landing in them.
//!
//! Presentation only: the totals come from the snapshots' tallies (`PlayerTally`), which the
//! simulation keeps beside the match and never reads, so reporting cannot change a match. Off
//! with the "Add my matches to the world tally" setting.

#![allow(clippy::disallowed_types)]

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use web_time::Instant;

use crate::sim::world::{PlayerStatsView, SimSnapshot};

/// How often a match reports, in ticks: every 5 minutes of play.
pub const REPORT_EVERY_TICKS: u32 = 3000;
/// How long the summary takes to roll the world's totals up by this match's.
pub const ROLL_SECONDS: f32 = 2.0;

/// The four totals, for one match or for the world.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub built: u64,
    pub destroyed: u64,
    pub commanders: u64,
    pub missiles: u64,
}

impl Counts {
    /// A match's totals so far, over every player in it.
    pub fn of(stats: &[PlayerStatsView]) -> Self {
        stats.iter().fold(Self::default(), |sum, player| Self {
            built: sum.built + u64::from(player.tally.built),
            destroyed: sum.destroyed + u64::from(player.tally.losses),
            commanders: sum.commanders + u64::from(player.tally.commanders_lost),
            missiles: sum.missiles + u64::from(player.tally.missiles),
        })
    }

    pub fn is_empty(self) -> bool {
        self == Self::default()
    }

    /// Part way from `self` to `to`, by `share` from 0 to 1, each total rounded down.
    pub fn toward(self, to: Self, share: f32) -> Self {
        let share = f64::from(share.clamp(0.0, 1.0));
        let step = |from: u64, to: u64| from + ((to.saturating_sub(from)) as f64 * share) as u64;
        Self { built: step(self.built, to.built), destroyed: step(self.destroyed, to.destroyed), commanders: step(self.commanders, to.commanders), missiles: step(self.missiles, to.missiles) }
    }

    pub fn saturating_sub(self, other: Self) -> Self {
        Self {
            built: self.built.saturating_sub(other.built),
            destroyed: self.destroyed.saturating_sub(other.destroyed),
            commanders: self.commanders.saturating_sub(other.commanders),
            missiles: self.missiles.saturating_sub(other.missiles),
        }
    }
}

/// "412 units built, 300 destroyed, 1 commander and 2 strategic missiles": the totals that
/// are not zero, units first.
pub fn describe(counts: Counts) -> String {
    let plural = |n: u64, one: &str, many: &str| format!("{} {}", group_digits(n), if n == 1 { one } else { many });
    let mut parts = Vec::new();
    if counts.built > 0 {
        parts.push(plural(counts.built, "unit built", "units built"));
    }
    if counts.destroyed > 0 {
        parts.push(if counts.built > 0 { format!("{} destroyed", group_digits(counts.destroyed)) } else { plural(counts.destroyed, "unit destroyed", "units destroyed") });
    }
    if counts.commanders > 0 {
        parts.push(plural(counts.commanders, "commander", "commanders"));
    }
    if counts.missiles > 0 {
        parts.push(plural(counts.missiles, "strategic missile", "strategic missiles"));
    }
    match parts.len() {
        0 => "nothing".to_string(),
        1 => parts.remove(0),
        _ => {
            let last = parts.pop().expect("more than one");
            format!("{} and {last}", parts.join(", "))
        }
    }
}

/// 1234567 as "1,234,567".
pub fn group_digits(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// What the summary shows: this match's totals once its last report has gone, and the world's
/// once the relay has answered it.
#[derive(Clone, Debug, Default)]
pub struct WorldLine {
    pub added: Option<Counts>,
    /// The world's totals after this match's last report, and when they arrived.
    pub world: Option<(Counts, Instant)>,
}

#[derive(Serialize)]
struct Report<'a> {
    #[serde(rename = "match")]
    key: &'a str,
    tick: u32,
    totals: Counts,
}

#[derive(Deserialize)]
struct Answer {
    totals: Option<Counts>,
}

/// Sends a match's reports as it is played.
pub struct Reporter {
    /// The relay, such as https://calculusbelli.com.
    server: String,
    /// "m:<id>" for an online match, which each of its players reports and the tally counts
    /// once; "l:<random>" for a match on this machine.
    key: String,
    next_tick: u32,
    sent: Counts,
    done: bool,
    pub line: Arc<Mutex<WorldLine>>,
}

impl Reporter {
    /// For an online match, by its id on the relay.
    pub fn online(server: &str, match_id: &str) -> Self {
        Self::new(server, format!("m:{match_id}"))
    }

    /// For a match on this machine, under a key made up for it.
    pub fn local(server: &str) -> Self {
        Self::new(server, format!("l:{}", random_key()))
    }

    fn new(server: &str, key: String) -> Self {
        Self { server: server.trim_end_matches('/').to_string(), key, next_tick: REPORT_EVERY_TICKS, sent: Counts::default(), done: false, line: Arc::default() }
    }

    /// Looks at each snapshot as it arrives, and reports when one is due: every
    /// `REPORT_EVERY_TICKS`, and when the match ends. Reports on the same ticks for every player
    /// of an online match, so that theirs agree.
    pub fn note(&mut self, snapshot: &SimSnapshot) {
        if self.done || snapshot.player_stats.is_empty() {
            return;
        }
        let ended = snapshot.match_result.is_some();
        if snapshot.tick < self.next_tick && !ended {
            return;
        }
        self.next_tick = (snapshot.tick / REPORT_EVERY_TICKS + 1) * REPORT_EVERY_TICKS;
        let totals = Counts::of(&snapshot.player_stats);
        if ended {
            self.done = true;
            if let Ok(mut line) = self.line.lock() {
                line.added = Some(totals);
            }
        } else if totals == self.sent {
            return;
        }
        self.sent = totals;
        let body = serde_json::to_string(&Report { key: &self.key, tick: snapshot.tick, totals }).expect("reports serialize");
        // Only the last report's answer is shown.
        let line = ended.then(|| Arc::clone(&self.line));
        send(&self.server, body, line);
    }
}

fn arrived(line: Option<Arc<Mutex<WorldLine>>>, text: &str) {
    let Some(line) = line else { return };
    let Some(totals) = serde_json::from_str::<Answer>(text).ok().and_then(|answer| answer.totals) else { return };
    if let Ok(mut shown) = line.lock() {
        shown.world = Some((totals, Instant::now()));
    };
}

/// On the desktop, as the one message of a short WebSocket (the game has no HTTP client), on a
/// thread of its own so that the frame never waits.
#[cfg(not(target_arch = "wasm32"))]
fn send(server: &str, body: String, line: Option<Arc<Mutex<WorldLine>>>) {
    let address = format!("{}/api/world/report", server.replacen("https://", "wss://", 1).replacen("http://", "ws://", 1));
    std::thread::spawn(move || {
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            let (mut socket, _) = tungstenite::connect(address.as_str())?;
            socket.send(tungstenite::Message::text(body))?;
            loop {
                match socket.read()? {
                    tungstenite::Message::Text(text) => {
                        arrived(line, text.as_str());
                        let _ = socket.close(None);
                        return Ok(());
                    }
                    tungstenite::Message::Close(_) => return Ok(()),
                    _ => {}
                }
            }
        })();
        if let Err(error) = result {
            log::debug!("world tally report not sent: {error}");
        }
    });
}

/// In the browser, a POST that outlives the page (`keepalive`), for a report sent as the
/// player leaves.
#[cfg(target_arch = "wasm32")]
fn send(server: &str, body: String, line: Option<Arc<Mutex<WorldLine>>>) {
    use wasm_bindgen::{JsCast, JsValue};
    let address = format!("{server}/api/world/report");
    wasm_bindgen_futures::spawn_local(async move {
        let result = async {
            let window = web_sys::window().ok_or(JsValue::NULL)?;
            let fetch: js_sys::Function = js_sys::Reflect::get(&window, &"fetch".into())?.dyn_into()?;
            let init = js_sys::Object::new();
            js_sys::Reflect::set(&init, &"method".into(), &"POST".into())?;
            js_sys::Reflect::set(&init, &"body".into(), &body.into())?;
            js_sys::Reflect::set(&init, &"keepalive".into(), &true.into())?;
            let promise: js_sys::Promise = fetch.call2(&window, &address.into(), &init)?.dyn_into()?;
            let response = wasm_bindgen_futures::JsFuture::from(promise).await?;
            let text: js_sys::Function = js_sys::Reflect::get(&response, &"text".into())?.dyn_into()?;
            let promise: js_sys::Promise = text.call0(&response)?.dyn_into()?;
            let text = wasm_bindgen_futures::JsFuture::from(promise).await?;
            arrived(line, &text.as_string().unwrap_or_default());
            Ok::<(), JsValue>(())
        }
        .await;
        if let Err(error) = result {
            log::debug!("world tally report not sent: {error:?}");
        }
    });
}

/// A key for a match on this machine: random enough that two never meet.
fn random_key() -> String {
    #[cfg(target_arch = "wasm32")]
    let seed = (js_sys::Math::random() * 2f64.powi(52)) as u64 ^ (js_sys::Date::now() as u64).rotate_left(20);
    #[cfg(not(target_arch = "wasm32"))]
    let seed = {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_nanos() as u64);
        nanos ^ u64::from(std::process::id()).rotate_left(40) ^ (&nanos as *const u64 as u64).rotate_left(17)
    };
    let mut hasher = twox_hash::XxHash64::with_seed(0x7a11);
    std::hash::Hasher::write_u64(&mut hasher, seed);
    let first = std::hash::Hasher::finish(&hasher);
    std::hash::Hasher::write_u64(&mut hasher, first);
    format!("{first:016x}{:016x}", std::hash::Hasher::finish(&hasher))[..24].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::world::{MatchResult, PlayerTally};

    fn snapshot(tick: u32, built: u32, ended: bool) -> SimSnapshot {
        let tally = PlayerTally { built, losses: built / 2, ..PlayerTally::default() };
        SimSnapshot { tick, player_stats: vec![PlayerStatsView { tally, ..PlayerStatsView::default() }; 2], match_result: ended.then_some(MatchResult::Draw), ..SimSnapshot::default() }
    }

    #[test]
    fn a_match_adds_up_every_players_tally() {
        let stats = [
            PlayerStatsView { tally: PlayerTally { built: 10, losses: 4, commanders_lost: 1, missiles: 2, ..PlayerTally::default() }, ..PlayerStatsView::default() },
            PlayerStatsView { tally: PlayerTally { built: 7, losses: 9, ..PlayerTally::default() }, ..PlayerStatsView::default() },
        ];
        assert_eq!(Counts::of(&stats), Counts { built: 17, destroyed: 13, commanders: 1, missiles: 2 });
    }

    #[test]
    fn the_line_names_only_what_happened() {
        assert_eq!(describe(Counts { built: 412, destroyed: 1300, commanders: 1, missiles: 0 }), "412 units built, 1,300 destroyed and 1 commander");
        assert_eq!(describe(Counts { built: 0, destroyed: 1, commanders: 0, missiles: 2 }), "1 unit destroyed and 2 strategic missiles");
        assert_eq!(describe(Counts::default()), "nothing");
        assert_eq!(group_digits(1_234_567), "1,234,567");
        assert_eq!(group_digits(999), "999");
    }

    #[test]
    fn the_world_rolls_up_by_the_match() {
        let from = Counts { built: 100, ..Counts::default() };
        let to = Counts { built: 300, destroyed: 10, ..Counts::default() };
        assert_eq!(from.toward(to, 0.5), Counts { built: 200, destroyed: 5, ..Counts::default() });
        assert_eq!(from.toward(to, 2.0), to);
    }

    #[test]
    fn reports_fall_on_the_same_ticks_for_everyone_and_once_at_the_end() {
        // Nothing listens on this address: the reports go nowhere, which is all this needs.
        let mut reporter = Reporter::local("http://127.0.0.1:9");
        reporter.note(&snapshot(10, 5, false));
        assert_eq!(reporter.next_tick, REPORT_EVERY_TICKS, "nothing is due before the first 5 minutes");
        reporter.note(&snapshot(REPORT_EVERY_TICKS + 3, 50, false));
        assert_eq!(reporter.next_tick, 2 * REPORT_EVERY_TICKS);
        assert_eq!(reporter.sent.built, 100);
        reporter.note(&snapshot(4000, 60, true));
        assert!(reporter.done);
        assert_eq!(reporter.line.lock().unwrap().added, Some(Counts { built: 120, destroyed: 60, ..Counts::default() }));
        reporter.note(&snapshot(4001, 70, true));
        assert_eq!(reporter.sent.built, 120, "nothing more after the end");
    }
}

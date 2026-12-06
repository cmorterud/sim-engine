//! The replay vault: every match the person plays is kept as a replay, in a list they can
//! browse, search, filter, star and prune. On the desktop the replays are files in `replays/`
//! with an index beside them (`vault.json`); in the browser the page keeps them in IndexedDB
//! (index.html, `simVaultPut`), and lists them on the front page.
//!
//! A replay only plays with the unit data it was recorded with (`ReplayHeader::units_hash`), so
//! the vault marks the ones a newer game no longer plays, and can clear them out together.
//! Starred replays are never pruned; past `Vault::keep` unstarred ones, the oldest go.
//!
//! Share uploads a replay to the site (server/src/replays.ts) and gives a link, `/r/<id>`, whose
//! page shows a preview and plays it in the browser.
//!
//! Presentation and storage only: it never reaches the simulation.

// Wall-clock time names and paces the saves; the simulation never sees it.
#![allow(clippy::disallowed_types)]

use egui::{Color32, RichText, Vec2};
use serde::{Deserialize, Serialize};

use crate::hud;
use crate::replay::{MapRef, Replay, FORMAT};
use crate::sim::components::Team;
use crate::sim::world::MatchResult;

/// The index's file name, in the replays folder.
pub const INDEX_FILE: &str = "vault.json";
/// Unstarred replays kept at first: the oldest past this many go.
pub const DEFAULT_KEEP: usize = 100;
/// The choices for how many unstarred replays to keep.
pub const KEEP_CHOICES: [usize; 5] = [20, 50, 100, 250, 1000];
/// A match is kept once it has run this many ticks (30 s): a match left at once is not.
pub const SHORTEST_TICKS: u32 = 300;
/// Seconds between saves of a match under way, so that one left without a word, or a crash,
/// still leaves its replay up to the last save.
pub const SAVE_EVERY_SECONDS: u64 = 30;

/// One player of a kept match.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryPlayer {
    pub name: String,
    pub team: Team,
}

/// A kept replay, as the list shows it, without its commands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Unique, and the file's name without its extension on the desktop.
    pub id: String,
    /// The file's name in the replays folder.
    pub file: String,
    /// When the match started, in seconds since 1970 (UTC).
    pub saved_at: u64,
    /// The map's name, as the match showed it.
    pub map: String,
    pub per_team: usize,
    pub seed: u64,
    pub players: Vec<EntryPlayer>,
    /// The person's team, or none for an AI match they watched.
    pub you: Option<Team>,
    /// How far the recording goes.
    pub ticks: u32,
    pub result: Option<MatchResult>,
    pub game_version: String,
    /// The unit data's hash (`ReplayHeader::units_hash`), in hex: JSON numbers in the page would
    /// lose its last bits.
    pub units: String,
    pub format: u32,
    #[serde(default)]
    pub starred: bool,
    /// The file's size in bytes.
    pub size: u64,
    /// Its link, once shared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<String>,
}

/// How a kept match went for the person.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Won,
    Lost,
    Draw,
    /// Left, or saved, before it ended.
    Unfinished,
    /// An AI match they watched.
    Watched,
}

impl Outcome {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Won => "Won",
            Self::Lost => "Lost",
            Self::Draw => "Draw",
            Self::Unfinished => "Unfinished",
            Self::Watched => "Watched",
        }
    }

    fn color(self) -> Color32 {
        match self {
            Self::Won => Color32::from_rgb(130, 210, 140),
            Self::Lost => Color32::from_rgb(235, 130, 115),
            Self::Draw | Self::Unfinished | Self::Watched => hud::DIM_TEXT,
        }
    }
}

/// The unit data's hash as the vault writes it.
pub fn units_hex(hash: u64) -> String {
    format!("{hash:016x}")
}

/// This game's unit data hash, in hex.
pub fn current_units() -> &'static str {
    static UNITS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    UNITS.get_or_init(|| units_hex(crate::sim::blueprints::BlueprintDb::standard().content_hash()))
}

impl Entry {
    /// The entry for `replay`, kept as `file`.
    pub fn of(replay: &Replay, id: String, file: String, saved_at: u64, map: String, you: Option<Team>, size: u64) -> Self {
        Self {
            id,
            file,
            saved_at,
            map,
            per_team: replay.header.per_team,
            seed: replay.header.seed,
            players: replay.header.players.iter().map(|player| EntryPlayer { name: player.name.clone(), team: player.team }).collect(),
            you,
            ticks: replay.end.tick,
            result: replay.end.result,
            game_version: replay.header.game_version.clone(),
            units: units_hex(replay.header.units_hash),
            format: replay.header.format,
            starred: false,
            size,
            shared: None,
        }
    }

    pub fn outcome(&self) -> Outcome {
        match (self.you, self.result) {
            (None, _) => Outcome::Watched,
            (Some(_), None) => Outcome::Unfinished,
            (Some(_), Some(MatchResult::Draw)) => Outcome::Draw,
            (Some(you), Some(MatchResult::Winner(team))) if team == you => Outcome::Won,
            (Some(_), Some(MatchResult::Winner(_))) => Outcome::Lost,
        }
    }

    /// Why this game cannot play it, if it cannot: it was recorded with other unit data, or
    /// written in another file layout.
    pub fn unplayable(&self, units: &str) -> Option<String> {
        if self.format != FORMAT {
            Some(format!("Written by game version {} in a file layout this version cannot read.", self.game_version))
        } else if self.units != units {
            Some(format!("Recorded with game version {}'s unit data, so it would no longer play out the same.", self.game_version))
        } else {
            None
        }
    }

    /// The match's sides, as "1v1".
    pub fn mode(&self) -> String {
        format!("{0}v{0}", self.per_team.max(1))
    }

    /// Whether every word of `text` is in its map, a player's name, its sides, its outcome or
    /// its seed, in any case.
    pub fn matches(&self, text: &str) -> bool {
        let haystack = format!("{} {} {} seed {} {}", self.map, self.players.iter().map(|player| player.name.as_str()).collect::<Vec<_>>().join(" "), self.mode(), self.seed, self.outcome().name()).to_lowercase();
        text.split_whitespace().all(|word| haystack.contains(&word.to_lowercase()))
    }
}

/// Which kept matches the list shows.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum Show {
    #[default]
    All,
    Starred,
    Won,
    Lost,
    Watched,
}

impl Show {
    pub const ALL: [Self; 5] = [Self::All, Self::Starred, Self::Won, Self::Lost, Self::Watched];

    pub const fn name(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Starred => "Starred",
            Self::Won => "Won",
            Self::Lost => "Lost",
            Self::Watched => "Watched",
        }
    }

    fn admits(self, entry: &Entry) -> bool {
        match self {
            Self::All => true,
            Self::Starred => entry.starred,
            Self::Won => entry.outcome() == Outcome::Won,
            Self::Lost => entry.outcome() == Outcome::Lost,
            Self::Watched => entry.outcome() == Outcome::Watched,
        }
    }
}

/// The list's search and filters.
#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub text: String,
    pub show: Show,
    /// Leave out the ones this game no longer plays.
    pub playable_only: bool,
}

/// The kept replays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vault {
    pub entries: Vec<Entry>,
    /// Unstarred replays kept: past this many, the oldest go.
    #[serde(default = "default_keep")]
    pub keep: usize,
}

const fn default_keep() -> usize {
    DEFAULT_KEEP
}

impl Default for Vault {
    fn default() -> Self {
        Self { entries: Vec::new(), keep: DEFAULT_KEEP }
    }
}

impl Vault {
    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    /// Adds the entry, or brings an entry with its id up to date, keeping its star (or starring
    /// it, if the new one is starred).
    pub fn put(&mut self, mut entry: Entry) {
        match self.entries.iter_mut().find(|kept| kept.id == entry.id) {
            Some(kept) => {
                entry.starred |= kept.starred;
                // A replay saved again since it was shared keeps the link to what was shared.
                entry.shared = entry.shared.or_else(|| kept.shared.take());
                *kept = entry;
            }
            None => self.entries.push(entry),
        }
    }

    pub fn star(&mut self, id: &str, starred: bool) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) {
            entry.starred = starred;
        }
    }

    pub fn set_shared(&mut self, id: &str, link: &str) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) {
            entry.shared = Some(link.to_string());
        }
    }

    pub fn remove(&mut self, id: &str) -> Option<Entry> {
        let index = self.entries.iter().position(|entry| entry.id == id)?;
        Some(self.entries.remove(index))
    }

    /// Takes out the oldest unstarred entries past `keep`, never `protect` (the match being
    /// saved). Returns those taken out.
    pub fn prune(&mut self, protect: Option<&str>) -> Vec<Entry> {
        let mut unstarred: Vec<(u64, String)> = self.entries.iter().filter(|entry| !entry.starred && Some(entry.id.as_str()) != protect).map(|entry| (entry.saved_at, entry.id.clone())).collect();
        // Room for the protected one among those kept.
        let keep = self.keep.saturating_sub(usize::from(protect.is_some_and(|id| self.get(id).is_some_and(|entry| !entry.starred))));
        if unstarred.len() <= keep {
            return Vec::new();
        }
        unstarred.sort();
        let going: Vec<String> = unstarred[..unstarred.len() - keep].iter().map(|(_, id)| id.clone()).collect();
        going.iter().filter_map(|id| self.remove(id)).collect()
    }

    /// Takes out every unstarred entry this game cannot play. Returns those taken out.
    pub fn remove_unplayable(&mut self, units: &str) -> Vec<Entry> {
        let going: Vec<String> = self.entries.iter().filter(|entry| !entry.starred && entry.unplayable(units).is_some()).map(|entry| entry.id.clone()).collect();
        going.iter().filter_map(|id| self.remove(id)).collect()
    }

    /// The entries the filter lets through, newest first.
    pub fn shown(&self, filter: &Filter, units: &str) -> Vec<&Entry> {
        let mut shown: Vec<&Entry> = self.entries.iter().filter(|entry| filter.show.admits(entry) && entry.matches(&filter.text) && !(filter.playable_only && entry.unplayable(units).is_some())).collect();
        shown.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then_with(|| b.id.cmp(&a.id)));
        shown
    }
}

/// Seconds since 1970, now.
pub fn now_seconds() -> u64 {
    web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs())
}

/// The UTC calendar date and time of `seconds` since 1970: year, month, day, hour, minute,
/// second.
pub fn utc(seconds: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    // Days to a civil date (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * shifted_month + 2) / 5 + 1) as u32;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day, (rest / 3600) as u32, (rest / 60 % 60) as u32, (rest % 60) as u32)
}

/// A new match's id: when it started, its map and sides, as `2026-12-06_2014_highland_1v1`.
pub fn new_id(saved_at: u64, map: &str, per_team: usize) -> String {
    let (year, month, day, hour, minute, second) = utc(saved_at);
    let map: String = map.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    let per_team = per_team.max(1);
    format!("{year:04}-{month:02}-{day:02}_{hour:02}{minute:02}{second:02}_{map}_{per_team}v{per_team}")
}

/// When a match was kept, for the list: how long ago, or the date past a week.
pub fn when(saved_at: u64, now: u64) -> String {
    let ago = now.saturating_sub(saved_at);
    match ago {
        0..60 => "Just now".to_string(),
        60..3_600 => format!("{} min ago", ago / 60),
        3_600..86_400 => format!("{} h ago", ago / 3_600),
        86_400..172_800 => "Yesterday".to_string(),
        172_800..604_800 => format!("{} days ago", ago / 86_400),
        _ => {
            let (year, month, day, ..) = utc(saved_at);
            const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
            format!("{day} {} {year}", MONTHS[(month as usize).clamp(1, 12) - 1])
        }
    }
}

/// A map's name from the settings that make it, for a replay found without an index entry.
pub fn map_label(map: &MapRef) -> String {
    let title_case = |name: &str| name.split('_').map(|word| {
        let mut letters = word.chars();
        letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
    }).collect::<Vec<_>>().join(" ");
    match map {
        MapRef::Skirmish => "Skirmish".to_string(),
        MapRef::Playtest => "Playtest".to_string(),
        MapRef::Bundled { name } => title_case(name),
        MapRef::Generated { choices } => format!("Generated {}", title_case(&choices.kind)),
        MapRef::Custom { .. } => "Custom map".to_string(),
        MapRef::Campaign { id } => crate::sim::campaign::find(id).map_or_else(|| title_case(id), |level| level.title.clone()),
        MapRef::Scenario { id } => crate::sim::playtest_scenarios::find(id).map_or_else(|| title_case(id), |scenario| scenario.title),
    }
}

/// A match being kept as it is played: when to save it, and what as.
#[derive(Clone, Debug)]
pub struct Recorder {
    pub id: String,
    pub saved_at: u64,
    pub map: String,
    pub you: Option<Team>,
    /// Kept without asking: a match the person plays. A watched AI match is kept only once they
    /// save it.
    pub automatic: bool,
    /// The person saved it: it is starred, and kept from then on.
    pub starred: bool,
    /// The tick the last save went up to, and when it was.
    saved_tick: Option<u32>,
    saved_when: Option<web_time::Instant>,
    /// The ended match has been saved, with its result.
    ended: bool,
}

impl Recorder {
    pub fn new(map: &str, per_team: usize, you: Option<Team>) -> Self {
        let saved_at = now_seconds();
        Self { id: new_id(saved_at, map, per_team), saved_at, map: map.to_string(), you, automatic: you.is_some(), starred: false, saved_tick: None, saved_when: None, ended: false }
    }

    /// Whether to save now, the match at `tick` and ended or not. `force` for a save that must
    /// not wait: leaving, starting again, or the person asking.
    pub fn due(&self, tick: u32, ended: bool, force: bool) -> bool {
        if !(self.automatic || self.starred) || tick < SHORTEST_TICKS || self.ended || self.saved_tick == Some(tick) {
            return false;
        }
        force || ended || self.saved_when.is_none_or(|when| when.elapsed().as_secs() >= SAVE_EVERY_SECONDS)
    }

    /// Notes a save up to `tick`.
    pub fn saved(&mut self, tick: u32, ended: bool) {
        self.saved_tick = Some(tick);
        self.saved_when = Some(web_time::Instant::now());
        self.ended |= ended;
    }

    pub fn file(&self) -> String {
        format!("{}.{}", self.id, crate::replay::EXTENSION)
    }

    /// The entry for its replay as it is now, `size` bytes.
    pub fn entry(&self, replay: &Replay, size: u64) -> Entry {
        let mut entry = Entry::of(replay, self.id.clone(), self.file(), self.saved_at, self.map.clone(), self.you, size);
        entry.starred = self.starred;
        entry
    }
}

/// The vault on the desktop: replay files in a folder, and the index beside them.
#[cfg(not(target_arch = "wasm32"))]
pub mod disk {
    use std::path::{Path, PathBuf};

    use super::{Entry, Vault, INDEX_FILE};
    use crate::replay::{Replay, EXTENSION};

    /// The folder replays go in, beside where the game runs, as Save replay always used.
    pub fn folder() -> PathBuf {
        PathBuf::from("replays")
    }

    /// The vault in `dir`: its index, without entries whose files have gone, and with any
    /// replay file put there by hand added (starred, so that pruning leaves it alone).
    pub fn open(dir: &Path) -> Vault {
        let mut vault: Vault = std::fs::read(dir.join(INDEX_FILE)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        vault.entries.retain(|entry| dir.join(&entry.file).is_file());
        let Ok(files) = std::fs::read_dir(dir) else { return vault };
        for file in files.flatten() {
            let path = file.path();
            let Some(name) = path.file_name().and_then(|name| name.to_str()).map(str::to_string) else { continue };
            if path.extension().and_then(|extension| extension.to_str()) != Some(EXTENSION) || vault.entries.iter().any(|entry| entry.file == name) {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else { continue };
            let Ok(replay) = Replay::from_bytes(&bytes) else { continue };
            let saved_at = file.metadata().ok().and_then(|metadata| metadata.modified().ok()).and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |elapsed| elapsed.as_secs());
            // A match the person played names them Player; another is one they watched.
            let you = replay.header.players.iter().find(|player| player.name == "Player").map(|player| player.team);
            let id = name.trim_end_matches(&format!(".{EXTENSION}")).to_string();
            let mut entry = Entry::of(&replay, id, name, saved_at, super::map_label(&replay.header.map), you, bytes.len() as u64);
            entry.starred = true;
            vault.put(entry);
        }
        vault
    }

    /// Writes the index.
    pub fn write_index(dir: &Path, vault: &Vault) -> Result<(), String> {
        let json = serde_json::to_vec_pretty(vault).map_err(|error| error.to_string())?;
        write_whole(&dir.join(INDEX_FILE), &json)
    }

    /// Writes a file whole or not at all: to a temporary file first, then into place.
    fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), String> {
        let temporary = path.with_extension("partial");
        std::fs::write(&temporary, bytes).map_err(|error| format!("cannot write {}: {error}", temporary.display()))?;
        std::fs::rename(&temporary, path).map_err(|error| format!("cannot write {}: {error}", path.display()))
    }

    /// Keeps a replay: writes its file, adds it to the index, and prunes the oldest unstarred
    /// replays past the vault's limit. Returns the file's path.
    pub fn save(dir: &Path, entry: Entry, bytes: &[u8]) -> Result<PathBuf, String> {
        std::fs::create_dir_all(dir).map_err(|error| format!("cannot make {}: {error}", dir.display()))?;
        // The index read before the file is written, so that a new file is not taken for one
        // put there by hand.
        let mut vault = open(dir);
        let path = dir.join(&entry.file);
        write_whole(&path, bytes)?;
        let id = entry.id.clone();
        vault.put(entry);
        let pruned = vault.prune(Some(&id));
        delete_files(dir, &pruned);
        write_index(dir, &vault)?;
        Ok(path)
    }

    fn delete_files(dir: &Path, entries: &[Entry]) {
        for entry in entries {
            let _ = std::fs::remove_file(dir.join(&entry.file));
        }
    }

    /// Shares a replay's bytes through the site at `server` (such as https://calculusbelli.com),
    /// as the one message of a short WebSocket (the game has no HTTP client). Its link.
    pub fn share(server: &str, bytes: &[u8]) -> Result<String, String> {
        #[derive(serde::Deserialize)]
        struct Answer {
            url: Option<String>,
            error: Option<String>,
        }
        let address = format!("{}/api/replays/upload", server.trim_end_matches('/').replacen("https://", "wss://", 1).replacen("http://", "ws://", 1));
        let (mut socket, _) = tungstenite::connect(address.as_str()).map_err(|error| format!("cannot reach {server}: {error}"))?;
        socket.send(tungstenite::Message::binary(bytes.to_vec())).map_err(|error| error.to_string())?;
        loop {
            match socket.read().map_err(|error| error.to_string())? {
                tungstenite::Message::Text(text) => {
                    let _ = socket.close(None);
                    let answer: Answer = serde_json::from_str(text.as_str()).map_err(|error| error.to_string())?;
                    return answer.url.ok_or_else(|| answer.error.unwrap_or_else(|| "the site gave no link".to_string()));
                }
                tungstenite::Message::Close(_) => return Err("the site closed the connection".to_string()),
                _ => {}
            }
        }
    }

    /// Changes the vault in `dir` with `change`, deleting the files of the entries it returns.
    pub fn update(dir: &Path, change: impl FnOnce(&mut Vault) -> Vec<Entry>) -> Result<Vault, String> {
        let mut vault = open(dir);
        let gone = change(&mut vault);
        delete_files(dir, &gone);
        if dir.is_dir() {
            write_index(dir, &vault)?;
        }
        Ok(vault)
    }
}

/// The vault in the browser: the page keeps it (index.html, `simVaultPut`).
#[cfg(target_arch = "wasm32")]
pub mod web {
    use wasm_bindgen::prelude::*;

    use super::Entry;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = simVaultPut, catch)]
        fn sim_vault_put(entry: &str, bytes: &[u8]) -> Result<(), JsValue>;
        #[wasm_bindgen(js_namespace = window, js_name = simVaultThen, catch)]
        fn sim_vault_then(href: &str) -> Result<(), JsValue>;
    }

    /// Keeps a replay in the page's store, which prunes the oldest unstarred past its limit.
    pub fn save(entry: &Entry, bytes: &[u8]) -> Result<(), String> {
        let json = serde_json::to_string(entry).map_err(|error| error.to_string())?;
        sim_vault_put(&json, bytes).map_err(|error| error.as_string().unwrap_or_else(|| "this page cannot keep replays".to_string()))
    }

    /// Goes to `href` once the page has finished keeping what it was given. False if the page
    /// cannot.
    pub fn then_go(href: &str) -> bool {
        sim_vault_then(href).is_ok()
    }
}

/// What the person did in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserAction {
    Watch(String),
    Star(String, bool),
    Delete(String),
    DeleteUnplayable,
    Keep(usize),
    /// Upload it and copy its link.
    Share(String),
}

/// A share under way or done, which the game fills in from the thread that uploads it: the
/// replay's id, and its link or why not.
pub type ShareSlot = std::sync::Arc<std::sync::Mutex<Option<(String, Result<String, String>)>>>;

/// The list's state between frames: the search and filters, and a delete waiting for a yes.
#[derive(Debug, Default)]
pub struct Browser {
    pub filter: Filter,
    confirm_delete: Option<String>,
    /// The replay being shared, and what came of the last share.
    sharing: Option<String>,
    pub share_note: Option<(String, Result<String, String>)>,
}

impl Browser {
    /// A share started: the row shows it under way.
    pub fn sharing(&mut self, id: &str) {
        self.sharing = Some(id.to_string());
        self.share_note = None;
    }

    pub fn is_sharing(&self) -> bool {
        self.sharing.is_some()
    }

    /// A share finished.
    pub fn shared(&mut self, id: String, result: Result<String, String>) {
        self.sharing = None;
        self.share_note = Some((id, result));
    }

    /// Draws the list of `vault`, `units` being this game's unit data hash. What the person did.
    pub fn show(&mut self, ui: &mut egui::Ui, vault: &Vault, units: &str, now: u64) -> Vec<BrowserAction> {
        let mut actions = Vec::new();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.filter.text).hint_text("Search maps, players, seeds").desired_width(220.0));
            for show in Show::ALL {
                ui.selectable_value(&mut self.filter.show, show, show.name());
            }
        });
        ui.checkbox(&mut self.filter.playable_only, "Only replays this version plays");
        let shown = vault.shown(&self.filter, units);
        let unplayable = vault.entries.iter().filter(|entry| entry.unplayable(units).is_some()).count();
        ui.label(RichText::new(format!("{} of {} kept, {} starred.", shown.len(), vault.entries.len(), vault.entries.iter().filter(|entry| entry.starred).count())).color(hud::DIM_TEXT));
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(340.0).min_scrolled_height(340.0).show(ui, |ui| {
            if shown.is_empty() {
                ui.label(RichText::new(if vault.entries.is_empty() { "No replays yet. Every match you play is kept here once it has run 30 seconds." } else { "Nothing matches." }).color(hud::DIM_TEXT));
            }
            for entry in shown {
                self.row(ui, entry, units, now, &mut actions);
                ui.separator();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Keep");
            let mut keep = vault.keep;
            egui::ComboBox::from_id_source("vault keep").selected_text(keep.to_string()).width(64.0).show_ui(ui, |ui| {
                for choice in KEEP_CHOICES {
                    ui.selectable_value(&mut keep, choice, choice.to_string());
                }
            });
            ui.label("unstarred replays");
            if keep != vault.keep {
                actions.push(BrowserAction::Keep(keep));
            }
            if unplayable > 0 && ui.button(format!("Delete {unplayable} that no longer play")).on_hover_text("Unstarred replays recorded with other unit data. Starred ones stay.").clicked() {
                actions.push(BrowserAction::DeleteUnplayable);
            }
        });
        actions
    }

    fn row(&mut self, ui: &mut egui::Ui, entry: &Entry, units: &str, now: u64, actions: &mut Vec<BrowserAction>) {
        let unplayable = entry.unplayable(units);
        ui.horizontal(|ui| {
            let star = if entry.starred { RichText::new("★").color(hud::GLOW) } else { RichText::new("☆").color(hud::DIM_TEXT) };
            if ui.add(egui::Button::new(star.size(16.0)).frame(false)).on_hover_text(if entry.starred { "Starred: never deleted to make room. Click to unstar." } else { "Star it to keep it for good." }).clicked() {
                actions.push(BrowserAction::Star(entry.id.clone(), !entry.starred));
            }
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&entry.map).strong());
                    ui.label(RichText::new(entry.mode()).color(hud::DIM_TEXT));
                    let outcome = entry.outcome();
                    ui.label(RichText::new(outcome.name()).color(outcome.color()));
                    ui.label(RichText::new(crate::match_summary::match_length(entry.ticks)).monospace());
                });
                let players = entry.players.iter().map(|player| player.name.as_str()).collect::<Vec<_>>().join(", ");
                ui.label(RichText::new(format!("{} · {players} · seed {}", when(entry.saved_at, now), entry.seed)).color(hud::DIM_TEXT).size(12.0));
                if let Some(why) = &unplayable {
                    ui.label(RichText::new(format!("No longer plays. {why}")).color(Color32::from_rgb(235, 170, 100)).size(12.0));
                }
                match self.share_note.as_ref().filter(|(id, _)| *id == entry.id) {
                    Some((_, Ok(link))) => {
                        ui.label(RichText::new(format!("Link copied: {link}")).color(hud::GLOW).size(12.0));
                    }
                    Some((_, Err(why))) => {
                        ui.label(RichText::new(format!("Not shared: {why}")).color(Color32::from_rgb(235, 130, 115)).size(12.0));
                    }
                    None => {}
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.confirm_delete.as_deref() == Some(entry.id.as_str()) {
                    if ui.button("Keep").clicked() {
                        self.confirm_delete = None;
                    }
                    if ui.button(RichText::new("Delete").color(Color32::from_rgb(235, 130, 115))).clicked() {
                        actions.push(BrowserAction::Delete(entry.id.clone()));
                        self.confirm_delete = None;
                    }
                } else {
                    if ui.small_button("🗑").on_hover_text("Delete this replay").clicked() {
                        self.confirm_delete = Some(entry.id.clone());
                    }
                    if self.sharing.as_deref() == Some(entry.id.as_str()) {
                        ui.add_enabled(false, egui::Button::new("Sharing…"));
                    } else if let Some(link) = &entry.shared {
                        if ui.small_button("Copy link").on_hover_text(link.as_str()).clicked() {
                            ui.ctx().output_mut(|output| output.copied_text = link.clone());
                            self.share_note = Some((entry.id.clone(), Ok(link.clone())));
                        }
                    } else if ui.small_button("Share").on_hover_text("Upload it to the site and copy a link that plays it in any browser.").clicked() {
                        actions.push(BrowserAction::Share(entry.id.clone()));
                    }
                    let watch = ui.add_enabled(unplayable.is_none(), egui::Button::new("Watch").min_size(Vec2::new(64.0, 0.0)));
                    if watch.on_disabled_hover_text("This version of the game cannot play it.").clicked() {
                        actions.push(BrowserAction::Watch(entry.id.clone()));
                    }
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, saved_at: u64, starred: bool) -> Entry {
        Entry {
            id: id.to_string(),
            file: format!("{id}.simreplay"),
            saved_at,
            map: "Highland".to_string(),
            per_team: 1,
            seed: 7,
            players: vec![EntryPlayer { name: "Player".into(), team: Team::Blue }, EntryPlayer { name: "AI (Normal)".into(), team: Team::Red }],
            you: Some(Team::Blue),
            ticks: 6_000,
            result: Some(MatchResult::Winner(Team::Blue)),
            game_version: "0.1.0".into(),
            units: current_units().to_string(),
            format: FORMAT,
            starred,
            size: 1_000,
            shared: None,
        }
    }

    #[test]
    fn dates_come_out_right() {
        assert_eq!(utc(0), (1970, 1, 1, 0, 0, 0));
        // 2026-12-06 20:14:05 UTC.
        assert_eq!(utc(1_796_588_045), (2026, 12, 6, 20, 14, 5));
        // A leap day.
        assert_eq!(utc(951_782_400), (2000, 2, 29, 0, 0, 0));
        assert_eq!(new_id(1_796_588_045, "Twin Passes", 2), "2026-12-06_201405_twin_passes_2v2");
        assert_eq!(when(1_000, 1_030), "Just now");
        assert_eq!(when(1_000, 1_000 + 7_200), "2 h ago");
        assert_eq!(when(0, 30 * 86_400), "1 Jan 1970");
    }

    #[test]
    fn outcomes_follow_the_persons_team() {
        let mut kept = entry("a", 0, false);
        assert_eq!(kept.outcome(), Outcome::Won);
        kept.result = Some(MatchResult::Winner(Team::Red));
        assert_eq!(kept.outcome(), Outcome::Lost);
        kept.result = None;
        assert_eq!(kept.outcome(), Outcome::Unfinished);
        kept.you = None;
        assert_eq!(kept.outcome(), Outcome::Watched);
    }

    #[test]
    fn pruning_keeps_stars_and_the_newest() {
        let mut vault = Vault { keep: 2, ..Vault::default() };
        for (index, starred) in [false, true, false, false, false].into_iter().enumerate() {
            vault.put(entry(&format!("m{index}"), index as u64, starred));
        }
        let gone: Vec<String> = vault.prune(None).into_iter().map(|entry| entry.id).collect();
        assert_eq!(gone, ["m0", "m2"], "the two oldest unstarred go");
        let left: Vec<&str> = vault.entries.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(left, ["m1", "m3", "m4"]);
        // The match being saved is never the one to go, even when it is the oldest.
        vault.put(entry("old", 0, false));
        let gone: Vec<String> = vault.prune(Some("old")).into_iter().map(|entry| entry.id).collect();
        assert_eq!(gone, ["m3"]);
        assert!(vault.get("old").is_some());
    }

    #[test]
    fn putting_again_updates_and_keeps_the_star() {
        let mut vault = Vault::default();
        vault.put(entry("a", 0, true));
        let mut later = entry("a", 0, false);
        later.ticks = 9_000;
        vault.put(later);
        assert_eq!(vault.entries.len(), 1);
        assert!(vault.entries[0].starred);
        assert_eq!(vault.entries[0].ticks, 9_000);
        vault.set_shared("a", "https://example.com/r/abc");
        vault.put(entry("a", 0, false));
        assert_eq!(vault.entries[0].shared.as_deref(), Some("https://example.com/r/abc"), "a shared replay keeps its link");
    }

    #[test]
    fn replays_from_other_unit_data_are_flagged_and_cleared() {
        let mut vault = Vault::default();
        vault.put(entry("now", 2, false));
        let mut old = entry("old", 1, false);
        old.units = "0000000000000001".into();
        old.game_version = "0.0.9".into();
        vault.put(old.clone());
        old.id = "old starred".into();
        old.starred = true;
        vault.put(old);
        let units = current_units();
        assert!(vault.get("now").unwrap().unplayable(units).is_none());
        assert!(vault.get("old").unwrap().unplayable(units).unwrap().contains("0.0.9"));
        let playable = Filter { playable_only: true, ..Filter::default() };
        assert_eq!(vault.shown(&playable, units).len(), 1);
        let gone: Vec<String> = vault.remove_unplayable(units).into_iter().map(|entry| entry.id).collect();
        assert_eq!(gone, ["old"], "a starred one stays");
    }

    #[test]
    fn the_filter_searches_and_sorts_newest_first() {
        let mut vault = Vault::default();
        vault.put(entry("a", 1, false));
        let mut lost = entry("b", 3, true);
        lost.map = "Scattered Isles".into();
        lost.result = Some(MatchResult::Winner(Team::Red));
        vault.put(lost);
        let mut watched = entry("c", 2, false);
        watched.you = None;
        vault.put(watched);
        let ids = |filter: &Filter| vault.shown(filter, current_units()).iter().map(|entry| entry.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&Filter::default()), ["b", "c", "a"]);
        assert_eq!(ids(&Filter { text: "isles".into(), ..Filter::default() }), ["b"]);
        assert_eq!(ids(&Filter { text: "highland won".into(), ..Filter::default() }), ["a"]);
        assert_eq!(ids(&Filter { show: Show::Starred, ..Filter::default() }), ["b"]);
        assert_eq!(ids(&Filter { show: Show::Lost, ..Filter::default() }), ["b"]);
        assert_eq!(ids(&Filter { show: Show::Watched, ..Filter::default() }), ["c"]);
        assert_eq!(ids(&Filter { text: "seed 7 1v1".into(), ..Filter::default() }).len(), 3);
    }

    #[test]
    fn the_recorder_saves_after_30_seconds_then_every_so_often_and_once_ended() {
        let mut recorder = Recorder::new("Highland", 1, Some(Team::Blue));
        assert!(!recorder.due(SHORTEST_TICKS - 1, false, true), "too short to keep");
        assert!(recorder.due(SHORTEST_TICKS, false, false), "the first save comes as soon as it is long enough");
        recorder.saved(SHORTEST_TICKS, false);
        assert!(!recorder.due(SHORTEST_TICKS + 10, false, false), "not again so soon");
        assert!(recorder.due(SHORTEST_TICKS + 10, false, true), "unless leaving");
        assert!(recorder.due(SHORTEST_TICKS + 10, true, false), "or it ended");
        recorder.saved(SHORTEST_TICKS + 10, true);
        assert!(!recorder.due(SHORTEST_TICKS + 20, true, true), "an ended match is saved once");

        let mut watched = Recorder::new("Highland", 1, None);
        assert!(!watched.due(1_000, true, true), "a watched match is kept only when asked");
        watched.starred = true;
        assert!(watched.due(1_000, false, true));
    }

    #[test]
    fn the_list_draws() {
        let ctx = egui::Context::default();
        let mut browser = Browser::default();
        let mut vault = Vault::default();
        vault.put(entry("a", 1, false));
        let mut old = entry("b", 2, true);
        old.units = "1".into();
        vault.put(old);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                assert!(browser.show(ui, &vault, current_units(), 100).is_empty());
                assert!(browser.show(ui, &Vault::default(), current_units(), 100).is_empty());
            });
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_desktop_vault_keeps_files_and_its_index_together() {
        let dir = std::env::temp_dir().join(format!("replay-vault-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let map = MapRef::Skirmish;
        let mut world = map.resolve(1).unwrap().scenario(1).world;
        let mut replay = Replay::new(Replay::header_for(&world, 1, map, 1, |slot| if slot == 0 { "Player".into() } else { "AI".into() }));
        while world.current_tick < SHORTEST_TICKS {
            replay.step(&mut world);
            replay.after_tick(&world);
        }
        replay.finish(&world);
        let bytes = replay.to_bytes();

        let mut recorder = Recorder::new("Skirmish", 1, Some(Team::Blue));
        let path = disk::save(&dir, recorder.entry(&replay, bytes.len() as u64), &bytes).unwrap();
        assert_eq!(Replay::from_bytes(&std::fs::read(&path).unwrap()).unwrap(), replay);
        let vault = disk::open(&dir);
        assert_eq!(vault.entries.len(), 1);
        assert_eq!(vault.entries[0].ticks, SHORTEST_TICKS);
        assert!(!vault.entries[0].starred);
        // Saved again, starred: still one entry.
        recorder.starred = true;
        disk::save(&dir, recorder.entry(&replay, bytes.len() as u64), &bytes).unwrap();
        let vault = disk::open(&dir);
        assert_eq!(vault.entries.len(), 1);
        assert!(vault.entries[0].starred);

        // A replay file put in the folder by hand joins the list, starred, as one the person played.
        std::fs::write(dir.join("by-hand.simreplay"), &bytes).unwrap();
        let vault = disk::open(&dir);
        let by_hand = vault.get("by-hand").expect("found in the folder");
        assert!(by_hand.starred);
        assert_eq!(by_hand.you, Some(Team::Blue));
        assert_eq!(by_hand.map, "Skirmish");

        // Deleting takes the file too, and a file deleted by hand leaves the list.
        disk::update(&dir, |vault| vault.remove("by-hand").into_iter().collect()).unwrap();
        assert!(!dir.join("by-hand.simreplay").exists());
        std::fs::remove_file(&path).unwrap();
        assert!(disk::open(&dir).entries.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

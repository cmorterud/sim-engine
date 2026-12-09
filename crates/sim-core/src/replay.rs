//! Saved replays: the match's starting settings and every command each tick, which is all it
//! takes to play a match again, since the simulation always does the same thing with the same
//! commands. The same commands go between players online (`PlayerCommand`).
//!
//! A replay file is gzip'd JSON, ending `.simreplay`. Plain JSON reads too, so a replay can be
//! unpacked, looked at, and packed again. A replay only plays with the same unit data it was
//! recorded with, which `ReplayHeader::units_hash` checks, and the checksums every
//! `CHECKSUM_INTERVAL` ticks show where a replay played by changed code parts ways with it.

use std::io::{Read, Write};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::sim::commands::{PlayerCommand, SimCommand};
use crate::sim::components::{PlayerId, Team};
use crate::sim::maps::Choices;
use crate::sim::scenario::{MapSource, Scenario};
use crate::sim::world::{MatchResult, SimWorld};

/// The version of the file layout. A file of another version does not load.
pub const FORMAT: u32 = 1;
/// The file name extension, without its dot.
pub const EXTENSION: &str = "simreplay";
/// Ticks between the checksums a replay keeps, the same as the soak's and online play's.
pub const CHECKSUM_INTERVAL: u32 = crate::ai::CHECKSUM_INTERVAL;

/// Where a match is played, as settings that make the same map again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapRef {
    /// The generated skirmish map.
    Skirmish,
    /// A map that comes with the game, by name (`maps::BUNDLED`).
    Bundled { name: String },
    /// A map made for the match from these choices (`maps::MapSettings::chosen`).
    Generated { choices: Choices },
    /// The playtest sandbox.
    Playtest,
    /// A playtest scenario, by id (`playtest_scenarios::find`).
    Scenario { id: String },
    /// A map file of the player's own, its whole text (`maps::MapSettings::from_file`).
    Custom { toml: String },
    /// A campaign level, by id (`campaign::find`). The recording holds its script's commands.
    Campaign { id: String },
}

impl MapRef {
    /// The map, with `per_team` players a side.
    pub fn resolve(&self, per_team: usize) -> Result<MapSource, String> {
        let source = match self {
            Self::Skirmish => MapSource::Skirmish,
            Self::Playtest => MapSource::Playtest,
            Self::Bundled { name } => MapSource::Map(Arc::new(crate::sim::maps::bundled(name).ok_or_else(|| format!("this game has no map called {name}"))?)),
            Self::Generated { choices } => {
                let settings = crate::sim::maps::MapSettings::chosen(choices)?;
                MapSource::Map(Arc::new(crate::sim::maps::generate(&settings)))
            }
            Self::Custom { toml } => MapSource::Map(Arc::new(crate::sim::maps::generate(&crate::sim::maps::MapSettings::from_file(toml)?))),
            Self::Campaign { id } => MapSource::campaign(crate::sim::campaign::position(id).ok_or_else(|| format!("this game has no campaign level called {id}"))?),
            Self::Scenario { id } => MapSource::Scenario(Arc::new(crate::sim::playtest_scenarios::find(id).ok_or_else(|| format!("this game has no scenario called {id}"))?)),
        };
        source.teams(per_team.max(1)).ok_or_else(|| format!("the map has no starts for {per_team}v{per_team}"))
    }
}

/// One player of a recorded match.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayPlayer {
    /// The player's index in the match (`PlayerId`).
    pub slot: u8,
    pub name: String,
    pub team: Team,
    /// Their faction (`data/factions.toml`): the Garrison Corps in a file from before factions.
    #[serde(default)]
    pub faction: crate::sim::blueprints::FactionId,
}

/// Everything needed to set up the match again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayHeader {
    /// `FORMAT` when it was written.
    pub format: u32,
    /// The game's version, for telling people which version plays it.
    pub game_version: String,
    /// The unit data's hash (`BlueprintDb::content_hash`): other unit data plays another match.
    pub units_hash: u64,
    pub seed: u64,
    pub map: MapRef,
    pub per_team: usize,
    pub fog: bool,
    pub players: Vec<ReplayPlayer>,
}

/// The commands applied on one tick, in the order they were applied.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TickCommands {
    pub tick: u32,
    pub commands: Vec<PlayerCommand>,
}

/// How the recording ended.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayEnd {
    /// The tick the world had reached: the replay plays up to here.
    pub tick: u32,
    /// The world's checksum there, when the recording was finished with the world at hand
    /// (`Replay::finish`). A replay saved from a running match may not have one.
    pub checksum: Option<u64>,
    pub result: Option<MatchResult>,
}

/// A recorded match.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replay {
    pub header: ReplayHeader,
    /// Only the ticks that had commands, in order.
    pub ticks: Vec<TickCommands>,
    /// The world's checksum after every `CHECKSUM_INTERVAL`th tick: the first after tick
    /// `CHECKSUM_INTERVAL`.
    pub checksums: Vec<u64>,
    pub end: ReplayEnd,
}

/// Why a replay could not be read or played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplayError {
    /// Not a replay file, or a damaged one.
    Unreadable(String),
    /// Written by a version of the game whose files this one cannot read.
    Format(u32),
    /// Recorded with other unit data, so it would play another match.
    OtherUnits { recorded_with: String },
    /// Its map cannot be made.
    Map(String),
}

impl std::fmt::Display for ReplayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(why) => write!(f, "this is not a replay file this game can read ({why})"),
            Self::Format(format) => write!(f, "this replay file is format {format}, and this game reads format {FORMAT}"),
            Self::OtherUnits { recorded_with } => write!(f, "this replay was recorded with other unit data (game version {recorded_with}), so it would not play out the same"),
            Self::Map(why) => write!(f, "this replay's map cannot be made: {why}"),
        }
    }
}

impl Replay {
    /// An empty recording of a match about to start.
    pub fn new(header: ReplayHeader) -> Self {
        Self { header, ticks: Vec::new(), checksums: Vec::new(), end: ReplayEnd { tick: 0, checksum: None, result: None } }
    }

    /// A header for a match in `world`, with each player named by `name`.
    pub fn header_for(world: &SimWorld, seed: u64, map: MapRef, per_team: usize, name: impl Fn(usize) -> String) -> ReplayHeader {
        ReplayHeader {
            format: FORMAT,
            game_version: env!("CARGO_PKG_VERSION").to_string(),
            units_hash: world.blueprints.content_hash(),
            seed,
            map,
            per_team,
            fog: world.config.fog_of_war,
            players: world.players.iter().enumerate().map(|(slot, &team)| ReplayPlayer { slot: slot as u8, name: name(slot), team, faction: world.faction_of(PlayerId(slot as u8)) }).collect(),
        }
    }

    /// Records the commands about to be applied on `world`'s next tick. Call before the tick.
    pub fn record(&mut self, tick: u32, commands: &[PlayerCommand]) {
        if !commands.is_empty() {
            debug_assert!(self.ticks.last().is_none_or(|last| last.tick < tick), "ticks are recorded in order");
            self.ticks.push(TickCommands { tick, commands: commands.to_vec() });
        }
    }

    /// Notes the world after a tick: its checksum when one is due, and where the match got to.
    pub fn after_tick(&mut self, world: &SimWorld) {
        let tick = world.current_tick;
        if tick > self.end.tick && tick.is_multiple_of(CHECKSUM_INTERVAL) {
            self.checksums.push(world.compute_checksum());
        }
        self.end = ReplayEnd { tick, checksum: None, result: world.match_result };
    }

    /// `after_tick` for a world kept elsewhere, as in the browser's simulation worker: the
    /// tick it reached, its checksum there when one is due, and its result.
    pub fn after_tick_at(&mut self, tick: u32, checksum: Option<u64>, result: Option<MatchResult>) {
        if let Some(checksum) = checksum.filter(|_| tick > self.end.tick && tick.is_multiple_of(CHECKSUM_INTERVAL)) {
            self.checksums.push(checksum);
        }
        self.end = ReplayEnd { tick, checksum: None, result };
    }

    /// Finishes the recording at `world`'s state, for saving.
    pub fn finish(&mut self, world: &SimWorld) {
        self.end = ReplayEnd { tick: world.current_tick, checksum: Some(world.compute_checksum()), result: world.match_result };
    }

    /// The commands applied on `tick`, if any.
    pub fn commands_at(&self, tick: u32) -> &[PlayerCommand] {
        self.ticks.binary_search_by_key(&tick, |entry| entry.tick).map_or(&[], |index| &self.ticks[index].commands)
    }

    /// The bare commands for `tick`, in order, as `SimWorld::advance_tick` takes them.
    pub fn sim_commands_at(&self, tick: u32) -> Vec<SimCommand> {
        self.commands_at(tick).iter().map(|given| given.command.clone()).collect()
    }

    /// The match's world at its start, if this game can play the replay.
    pub fn scenario(&self) -> Result<Scenario, ReplayError> {
        if self.header.format != FORMAT {
            return Err(ReplayError::Format(self.header.format));
        }
        let source = self.header.map.resolve(self.header.per_team).map_err(ReplayError::Map)?;
        let mut scenario = source.scenario(self.header.seed).with_fog_of_war(self.header.fog);
        if scenario.world.blueprints.content_hash() != self.header.units_hash {
            return Err(ReplayError::OtherUnits { recorded_with: self.header.game_version.clone() });
        }
        for player in &self.header.players {
            if usize::from(player.slot) < scenario.world.players.len() && player.faction.index() < scenario.world.blueprints.factions().len() {
                scenario.world.set_faction(PlayerId(player.slot), player.faction);
            }
        }
        Ok(scenario)
    }

    /// Advances `world` one tick with the recorded commands.
    pub fn step(&self, world: &mut SimWorld) {
        let commands = self.sim_commands_at(world.current_tick);
        world.advance_tick(&commands);
    }

    /// The checksum recorded after `tick`, if one was.
    pub fn checksum_after(&self, tick: u32) -> Option<u64> {
        if tick == 0 || !tick.is_multiple_of(CHECKSUM_INTERVAL) {
            return None;
        }
        self.checksums.get((tick / CHECKSUM_INTERVAL - 1) as usize).copied()
    }

    /// Plays the whole replay without drawing it and checks every checksum. Returns the first
    /// tick whose checksum differs, if any.
    pub fn verify(&self) -> Result<Option<u32>, ReplayError> {
        let mut world = self.scenario()?.world;
        while world.current_tick < self.end.tick {
            self.step(&mut world);
            if let Some(expected) = self.checksum_after(world.current_tick) {
                if world.compute_checksum() != expected {
                    return Ok(Some(world.current_tick));
                }
            }
        }
        Ok(self.end.checksum.is_some_and(|expected| world.compute_checksum() != expected).then_some(world.current_tick))
    }

    /// The file's bytes: gzip'd JSON.
    pub fn to_bytes(&self) -> Vec<u8> {
        let json = serde_json::to_vec(self).expect("a replay always turns into JSON");
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(&json).expect("writing to memory cannot fail");
        encoder.finish().expect("writing to memory cannot fail")
    }

    /// Reads a replay file, gzip'd or plain JSON.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ReplayError> {
        let unreadable = |why: String| ReplayError::Unreadable(why);
        let json = if bytes.starts_with(&[0x1f, 0x8b]) {
            let mut json = Vec::new();
            flate2::read::GzDecoder::new(bytes).read_to_end(&mut json).map_err(|error| unreadable(error.to_string()))?;
            json
        } else {
            bytes.to_vec()
        };
        // The format first, so that a newer file says so instead of failing on a field.
        #[derive(Deserialize)]
        struct Peek {
            header: PeekHeader,
        }
        #[derive(Deserialize)]
        struct PeekHeader {
            format: u32,
        }
        let peek: Peek = serde_json::from_slice(&json).map_err(|error| unreadable(error.to_string()))?;
        if peek.header.format != FORMAT {
            return Err(ReplayError::Format(peek.header.format));
        }
        serde_json::from_slice(&json).map_err(|error| unreadable(error.to_string()))
    }

    /// A file name for the replay: the map, the players a side, the seed and the length.
    pub fn file_name(&self, map_name: &str) -> String {
        let minutes = self.end.tick / 600;
        let seconds = self.end.tick / 10 % 60;
        let map: String = map_name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
        let per_team = self.header.per_team;
        format!("{map}-{per_team}v{per_team}-seed{}-{minutes:02}m{seconds:02}s.{EXTENSION}", self.header.seed)
    }
}

/// Copies of a replay's world kept along its timeline, for seeking: going to a tick starts from
/// the last copy at or before it, or from the world as it is when that is nearer, and plays the
/// recorded commands from there. Copies are kept every `interval` ticks as the replay plays
/// through them; when there would be more than the most allowed, every other one goes and the
/// interval doubles, so a long match keeps as many, further apart.
pub struct Timeline {
    replay: &'static Replay,
    /// Sorted by tick, the start first.
    copies: Vec<SimWorld>,
    interval: u32,
    most: usize,
}

impl Timeline {
    /// Ticks between copies to begin with: ten seconds.
    pub const FIRST_INTERVAL: u32 = 100;

    /// A timeline for `replay` starting from `start`, its world at the beginning, keeping at most
    /// `most` copies besides that one.
    pub fn new(replay: &'static Replay, start: &SimWorld, most: usize) -> Self {
        Self { replay, copies: vec![start.clone()], interval: Self::FIRST_INTERVAL, most: most.max(2) }
    }

    /// The replay's last tick, where the timeline ends.
    pub fn end(&self) -> u32 {
        self.replay.end.tick
    }

    /// Ticks between copies now.
    pub fn interval(&self) -> u32 {
        self.interval
    }

    /// The ticks with copies kept.
    pub fn copy_ticks(&self) -> Vec<u32> {
        self.copies.iter().map(|copy| copy.current_tick).collect()
    }

    /// Keeps a copy of `world` if one is due at its tick and not yet kept. Call after each tick.
    pub fn note(&mut self, world: &SimWorld) {
        let tick = world.current_tick;
        if tick == 0 || !tick.is_multiple_of(self.interval) {
            return;
        }
        let Err(at) = self.copies.binary_search_by_key(&tick, |copy| copy.current_tick) else {
            return;
        };
        self.copies.insert(at, world.clone());
        if self.copies.len() > self.most + 1 {
            self.interval *= 2;
            let interval = self.interval;
            self.copies.retain(|copy| copy.current_tick.is_multiple_of(interval));
        }
    }

    /// Sets `world` up to play on to `target`: from itself, if it is at or before `target` and
    /// no copy is nearer, or else from the nearest copy before. Returns the tick it is aimed at,
    /// `target` kept within the replay.
    pub fn begin_seek(&self, world: &mut SimWorld, target: u32) -> u32 {
        let target = target.min(self.end());
        let index = self.copies.partition_point(|copy| copy.current_tick <= target).saturating_sub(1);
        let nearest = &self.copies[index];
        if !(nearest.current_tick..=target).contains(&world.current_tick) {
            *world = nearest.clone();
        }
        target
    }

    /// Plays `world` on towards `target`, at most `most_ticks` ticks, keeping copies as it goes.
    /// Returns whether it got there.
    pub fn advance_towards(&mut self, world: &mut SimWorld, target: u32, most_ticks: u32) -> bool {
        for _ in 0..most_ticks {
            if world.current_tick >= target {
                break;
            }
            self.replay.step(world);
            self.note(world);
        }
        world.current_tick >= target
    }

    /// Goes straight to `target`, however long that takes.
    pub fn seek(&mut self, world: &mut SimWorld, target: u32) {
        let target = self.begin_seek(world, target);
        while !self.advance_towards(world, target, u32::MAX) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::fp::{fp_int, Vec2Fp};
    use crate::sim::blueprints::{BlueprintId, EnhancementId};
    use crate::sim::components::{BuildTask, PlayerId, SimId};

    #[test]
    fn commands_round_trip_through_json_bit_for_bit() {
        let point = Vec2Fp::new(crate::math::fp::Fp::from_bits(123_457), fp_int(-3));
        let commands = vec![
            SimCommand::Move { units: vec![SimId(1), SimId(7)], goal: point },
            SimCommand::Faced { facing: point, order: Box::new(SimCommand::FormationMove { units: vec![SimId(2)], goal: point, attack: true, queued: false }) },
            SimCommand::QueueTask { units: vec![SimId(3)], task: BuildTask::Build { blueprint: BlueprintId(4), cell_x: 5, cell_y: 6, site: Some(SimId(9)) } },
            SimCommand::Patrol { units: vec![], points: vec![point, Vec2Fp::ZERO], queued: true },
            SimCommand::Enhance { units: vec![SimId(1)], enhancement: EnhancementId(2) },
        ];
        let given: Vec<PlayerCommand> = commands.into_iter().map(|command| PlayerCommand { player: PlayerId(1), command }).collect();
        let json = serde_json::to_string(&given).unwrap();
        assert!(json.contains("[123457,-12288]"), "points are raw bits: {json}");
        let back: Vec<PlayerCommand> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, given);
    }

    #[test]
    fn a_recorded_ai_match_plays_back_the_same_from_its_file() {
        let map = MapRef::Skirmish;
        let seed = 3;
        let mut world = map.resolve(1).unwrap().scenario(seed).world;
        let mut brains: Vec<crate::ai::AiBrain> = (0..world.players.len())
            .map(|player| crate::ai::AiBrain::for_player(&world, PlayerId(player as u8), seed, crate::ai::Difficulty::Normal, crate::ai_strategy::Strategy::balanced()))
            .collect();
        let mut replay = Replay::new(Replay::header_for(&world, seed, map, 1, |slot| format!("AI {}", slot + 1)));
        while world.current_tick < 1_500 {
            let commands = crate::ai::ai_commands(&world, &mut brains);
            replay.record(world.current_tick, &commands);
            world.advance_tick(&commands.into_iter().map(|given| given.command).collect::<Vec<_>>());
            replay.after_tick(&world);
        }
        replay.finish(&world);
        assert!(!replay.ticks.is_empty());
        assert_eq!(replay.checksums.len(), 15);

        let bytes = replay.to_bytes();
        let back = Replay::from_bytes(&bytes).unwrap();
        assert_eq!(back, replay);
        assert_eq!(back.verify(), Ok(None));
        assert_eq!(back.end.checksum, Some(world.compute_checksum()));
        // Plain JSON reads too.
        assert_eq!(Replay::from_bytes(&serde_json::to_vec(&replay).unwrap()).unwrap(), replay);
    }

    #[test]
    fn a_changed_command_is_caught_at_the_next_checksum() {
        let map = MapRef::Skirmish;
        let world = map.resolve(1).unwrap().scenario(1).world;
        let mut replay = Replay::new(Replay::header_for(&world, 1, map, 1, |_| String::new()));
        let mut world = world;
        let commander = world.units[0].0;
        let goal = Vec2Fp::new(fp_int(500), fp_int(500));
        replay.record(0, &[PlayerCommand { player: PlayerId(0), command: SimCommand::Move { units: vec![commander], goal } }]);
        world.advance_tick(&replay.sim_commands_at(0));
        replay.after_tick(&world);
        while world.current_tick < 300 {
            replay.step(&mut world);
            replay.after_tick(&world);
        }
        replay.finish(&world);
        assert_eq!(replay.verify(), Ok(None));
        replay.ticks[0].commands.clear();
        assert_eq!(replay.verify(), Ok(Some(100)));
    }

    #[test]
    fn other_formats_and_other_unit_data_are_refused() {
        let map = MapRef::Bundled { name: "highland".into() };
        let world = map.resolve(1).unwrap().scenario(1).world;
        let mut replay = Replay::new(Replay::header_for(&world, 1, map, 1, |_| String::new()));
        assert!(replay.scenario().is_ok());
        replay.header.units_hash ^= 1;
        assert!(matches!(replay.scenario(), Err(ReplayError::OtherUnits { .. })));
        replay.header.format = FORMAT + 1;
        assert_eq!(Replay::from_bytes(&replay.to_bytes()), Err(ReplayError::Format(FORMAT + 1)));
        assert!(matches!(Replay::from_bytes(b"not a replay"), Err(ReplayError::Unreadable(_))));
    }

    #[test]
    fn every_map_kind_resolves() {
        assert!(MapRef::Skirmish.resolve(1).is_ok());
        assert!(MapRef::Playtest.resolve(1).is_ok());
        assert!(MapRef::Campaign { id: "the_narrows".into() }.resolve(1).is_ok());
        assert!(MapRef::Campaign { id: "nowhere".into() }.resolve(1).is_err());
        assert!(MapRef::Bundled { name: "scattered_isles".into() }.resolve(4).is_ok());
        assert!(MapRef::Bundled { name: "highland".into() }.resolve(4).is_err());
        assert!(MapRef::Generated { choices: Choices { kind: "passes".into(), size_km: Some(5), ..Choices::default() } }.resolve(1).is_ok());
        assert!(MapRef::Bundled { name: "nowhere".into() }.resolve(1).is_err());
        let custom = MapRef::Custom { toml: include_str!("../../../data/maps/stillwater.toml").to_owned() };
        assert!(custom.resolve(2).is_ok());
        assert!(MapRef::Custom { toml: "kind = 3".into() }.resolve(1).is_err());
    }

    #[test]
    fn seeking_anywhere_on_the_timeline_lands_on_the_same_world_as_playing_there() {
        let map = MapRef::Skirmish;
        let seed = 4;
        let mut world = map.resolve(1).unwrap().scenario(seed).world;
        let mut brains: Vec<crate::ai::AiBrain> = (0..world.players.len())
            .map(|player| crate::ai::AiBrain::for_player(&world, PlayerId(player as u8), seed, crate::ai::Difficulty::Normal, crate::ai_strategy::Strategy::balanced()))
            .collect();
        let mut replay = Replay::new(Replay::header_for(&world, seed, map, 1, |_| String::new()));
        let mut checksums = vec![world.compute_checksum()];
        while world.current_tick < 2_000 {
            let commands = crate::ai::ai_commands(&world, &mut brains);
            replay.record(world.current_tick, &commands);
            world.advance_tick(&commands.into_iter().map(|given| given.command).collect::<Vec<_>>());
            replay.after_tick(&world);
            checksums.push(world.compute_checksum());
        }
        replay.finish(&world);
        let replay: &'static Replay = Box::leak(Box::new(replay));
        let start = replay.scenario().unwrap().world;
        let mut timeline = Timeline::new(replay, &start, 4);
        let mut world = start;
        for target in [1_500, 300, 301, 1_999, 0, 2_500, 950, 100] {
            timeline.seek(&mut world, target);
            let landed = target.min(2_000);
            assert_eq!(world.current_tick, landed);
            assert_eq!(world.compute_checksum(), checksums[landed as usize], "seeking to {target}");
        }
        assert!(timeline.copy_ticks().len() <= 5, "at most 4 copies and the start: {:?}", timeline.copy_ticks());
        assert!(timeline.interval() >= 400, "the interval doubled as copies were thinned: {}", timeline.interval());
        assert!(timeline.copy_ticks().iter().all(|tick| tick.is_multiple_of(timeline.interval())));
    }
}

//! The campaign's levels (`data/campaign.toml`): staged missions against a scripted enemy, each
//! on a map that comes with the game, with a base already standing on both sides. A level lists
//! what each side starts with, the named places its script talks about, the objectives the player
//! is guided through, and the beats of the enemy's script: when each happens, and what it does.
//!
//! This module reads a level and builds its world. The script itself runs in
//! `crate::campaign::Director`, which turns the beats into ordinary commands for the enemy, given
//! through the same door as every player's, so a level plays the same on every machine and its
//! replay plays it back. What the director knows of how the level stands, the player's
//! objectives and the radio, it reports as a `CampaignStatus`, which travels with each snapshot.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::math::fp::{fp_int, Vec2Fp};

use super::blueprints::{BlueprintDb, Res};
use super::components::Team;
use super::config::{SimConfig, TERRAIN_CELL_UNITS};
use super::scenario::{spawn_map_scenery, MapData, Scenario};
use super::world::SimWorld;

/// The levels, as the game is built with them.
const SOURCE: &str = include_str!("../../../../data/campaign.toml");
/// How far out from where it is asked for a structure may be put, in cells, to find open ground.
const PLACE_SEARCH_CELLS: i32 = 30;
/// Room between the units of a block, in their radii.
const SPACING_RADII: i32 = 3;
/// Units a block of mobile units has across, if the level does not say.
const COLUMNS: u32 = 5;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub id: String,
    pub title: String,
    /// One line for the menu.
    pub summary: String,
    /// The map it is fought on: one that comes with the game (`maps::BUNDLED`).
    pub map: String,
    /// What the player reads before it starts, a paragraph each.
    pub briefing: Vec<String>,
    /// Shown when the player wins, and when they lose.
    pub victory: String,
    pub defeat: String,
    /// Where the camera starts: over the point, at the altitude.
    pub camera: [i32; 3],
    /// Materiel deposits the level adds to the map's, by cell, for its bases.
    #[serde(default)]
    pub deposits: Vec<[u32; 2]>,
    /// The voices on the radio.
    pub speaker: Vec<Speaker>,
    pub blue: Side,
    pub red: Side,
    /// Named places: where objectives are marked and the script sends units.
    pub area: Vec<Area>,
    pub objective: Vec<Objective>,
    #[serde(default)]
    pub beat: Vec<Beat>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Speaker {
    pub id: String,
    pub name: String,
    /// The color their name shows in.
    pub color: [u8; 3],
}

/// What one side starts with.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Side {
    /// Where its commander stands. Without one, the side cannot be beaten by losing it, and it
    /// is tagged `commander` for the script.
    pub commander: Option<[i32; 2]>,
    pub materiel: i64,
    pub energy: i64,
    #[serde(default)]
    pub units: Vec<Group>,
}

/// Units or a structure a side starts with. A structure stands on the open ground nearest `at`
/// (an extractor, on the deposit nearest it); units stand in a block `columns` wide, its first
/// row centred on `at` and the rest behind it, away from the enemy.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub unit: String,
    pub at: [i32; 2],
    #[serde(default = "one")]
    pub count: u32,
    pub columns: Option<u32>,
    /// Names the script and objectives use for these units: `tag` for one, `tags` for more.
    /// Several groups may share one.
    pub tag: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

impl Group {
    /// Every name it is given.
    pub fn all_tags(&self) -> impl Iterator<Item = &str> {
        self.tag.iter().chain(&self.tags).map(String::as_str)
    }
}

const fn one() -> u32 {
    1
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub id: String,
    /// What the marker on the ground says, if the place is ever marked.
    pub name: String,
    pub at: [i32; 2],
    pub radius: i32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Needed to win: the level is won once every primary objective is done.
    Primary,
    /// Optional, and worth doing: it makes the rest easier.
    Secondary,
}

/// How an objective is done.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    /// Every unit tagged `tag` is destroyed.
    Destroy,
    /// The player has `count` finished units or structures of `units`, in `area` if
    /// `in_area`, anywhere if not.
    Have,
    /// `count` of the player's mobile units stand in `area`.
    Reach,
    /// A beat completes it (`Beat::complete`).
    Event,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Objective {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    /// How to go about it, shown under the title while it is the one being worked on.
    pub text: String,
    pub goal: Goal,
    /// The place it is marked at, if any.
    pub area: Option<String>,
    pub tag: Option<String>,
    #[serde(default)]
    pub units: Vec<String>,
    pub count: Option<u32>,
    #[serde(default)]
    pub in_area: bool,
    /// When it is given: once the objective or beat with this id is done. At the start if not.
    pub after: Option<String>,
}

impl Objective {
    pub fn count(&self) -> u32 {
        self.count.unwrap_or(1)
    }
}

/// When a beat happens. Only one of `at`, `after`, `enter`, `lost` and `every` is given.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct When {
    /// Seconds after the start.
    pub at: Option<u32>,
    /// Once the objective or beat with this id is done, `delay` seconds later.
    pub after: Option<String>,
    #[serde(default)]
    pub delay: u32,
    /// Once any of the player's units stands in this area.
    pub enter: Option<String>,
    /// Once every unit tagged this is destroyed.
    pub lost: Option<String>,
    /// Every this many seconds, the first at `from` seconds, the last before the objective or
    /// beat `until` is done. An `enter` beat with `every` happens again each time, so long as
    /// the player is still in the area, and an `after` beat with `every` starts once its
    /// objective or beat is done.
    pub every: Option<u32>,
    #[serde(default)]
    pub from: u32,
    pub until: Option<String>,
}

/// A line on the radio.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub who: String,
    pub text: String,
}

/// Units the script gives an order to.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Send {
    /// The enemy's units tagged this.
    pub group: Option<String>,
    /// The enemy's fighting units standing idle in this area that no earlier order sent anywhere:
    /// what its factories have built and sent to their rally point.
    pub gathered: Option<String>,
    /// Every one of the enemy's fighting units, wherever it is and whatever it was doing.
    #[serde(default)]
    pub everyone: bool,
    /// Where to: through each place in turn, by area id or as a point.
    #[serde(default)]
    pub path: Vec<Waypoint>,
    /// Or: at the player's units in this area, wherever they stand in it.
    pub intruders: Option<String>,
    /// "attack" (the default) stops to fight anything on the way; "move" does not.
    pub order: Option<String>,
    /// Tags the units sent, for objectives and later beats.
    pub tag: Option<String>,
    /// Sent only if there are at least this many.
    #[serde(default = "one")]
    pub at_least: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Waypoint {
    Area(String),
    Point([i32; 2]),
}

/// Units for a factory to build.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Queue {
    /// The tag of the factory, or factories.
    pub factory: String,
    /// What, and how many of each, in order.
    pub units: Vec<(String, u32)>,
    /// Keeps building the list over and over.
    #[serde(default)]
    pub repeat: bool,
    /// Where what it builds gathers: an area id.
    pub rally: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Beat {
    pub id: String,
    pub when: When,
    #[serde(default)]
    pub say: Vec<Line>,
    #[serde(default)]
    pub send: Vec<Send>,
    #[serde(default)]
    pub queue: Vec<Queue>,
    /// Areas to flash on the player's screen and minimap, as a warning.
    #[serde(default)]
    pub alert: Vec<String>,
    /// Objectives of the `event` kind that this beat completes.
    #[serde(default)]
    pub complete: Vec<String>,
}

#[derive(Deserialize)]
struct File {
    level: Vec<Level>,
}

/// Every level, in the file's order, read once. Panics if the file is malformed, which a test
/// checks.
pub fn all() -> &'static [Level] {
    static LEVELS: OnceLock<Vec<Level>> = OnceLock::new();
    LEVELS.get_or_init(|| toml::from_str::<File>(SOURCE).expect("data/campaign.toml parses").level)
}

/// The level with this id.
pub fn find(id: &str) -> Option<&'static Level> {
    all().iter().find(|level| level.id == id)
}

/// The level's position in the list.
pub fn position(id: &str) -> Option<usize> {
    all().iter().position(|level| level.id == id)
}

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

/// Where each unit of a block stands. Blue's rows go back west, Red's east.
pub fn block_points(db: &BlueprintDb, group: &Group, team: Team) -> Vec<(i32, i32)> {
    let [x, y] = group.at;
    let radius = db.get(db.id(&group.unit)).radius.to_num::<i32>().max(4);
    let spacing = radius * SPACING_RADII;
    let columns = group.columns.unwrap_or(COLUMNS).clamp(1, group.count.max(1)) as i32;
    let back = if team == Team::Blue { -1 } else { 1 };
    (0..group.count as i32)
        .map(|index| {
            let (row, column) = (index / columns, index % columns);
            (x + back * row * spacing, y + (column * 2 - (columns - 1)) * spacing / 2)
        })
        .collect()
}

/// What happens in the world: the outcome the director reports.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Won,
    Lost,
}

/// How an objective stands.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ObjectiveState {
    /// Not given yet.
    Hidden,
    Active,
    /// Done, on this tick.
    Done(u32),
}

/// How the level stands, as the script sees it: for the player's interface.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CampaignStatus {
    /// The level, by position in `all()`.
    pub level: usize,
    /// Each objective's state, in the level's order, and a count to show beside it.
    pub objectives: Vec<(ObjectiveState, Option<String>)>,
    /// What has been said on the radio: the tick, who (by position in the level's speakers), and
    /// the line, oldest first.
    pub radio: Vec<(u32, usize, String)>,
    /// Areas flashing as a warning, by position in the level's areas, until the tick given.
    pub alerts: Vec<(usize, u32)>,
    pub outcome: Option<(Outcome, u32)>,
}

impl Level {
    pub fn area(&self, id: &str) -> Option<&Area> {
        self.area.iter().find(|area| area.id == id)
    }

    /// Every tag a group or the script gives.
    fn tags(&self) -> BTreeSet<&str> {
        let mut tags: BTreeSet<&str> = [&self.blue, &self.red].into_iter().flat_map(|side| side.units.iter().flat_map(Group::all_tags)).collect();
        tags.insert("commander");
        tags.extend(self.beat.iter().flat_map(|beat| beat.send.iter().filter_map(|send| send.tag.as_deref())));
        tags
    }

    /// What is wrong with it against the unit data, if anything.
    pub fn problems(&self, db: &BlueprintDb) -> Vec<String> {
        let mut problems = Vec::new();
        let what = |detail: String| format!("{}: {detail}", self.id);
        if super::maps::bundled(&self.map).is_none() {
            problems.push(what(format!("no map {}", self.map)));
        }
        if self.blue.commander.is_none() {
            problems.push(what("the player needs a commander".into()));
        }
        let tags = self.tags();
        let areas: BTreeSet<&str> = self.area.iter().map(|area| area.id.as_str()).collect();
        let speakers: BTreeSet<&str> = self.speaker.iter().map(|speaker| speaker.id.as_str()).collect();
        let mut ids = BTreeSet::new();
        for id in self.objective.iter().map(|objective| &objective.id).chain(self.beat.iter().map(|beat| &beat.id)) {
            if !ids.insert(id.as_str()) {
                problems.push(what(format!("{id} is used twice: objectives and beats share one list of ids")));
            }
        }
        let unit = |key: &str, problems: &mut Vec<String>, context: &str| {
            if db.find(key).is_none() {
                problems.push(what(format!("{context}: no unit {key}")));
            }
        };
        for (side, groups) in [("blue", &self.blue.units), ("red", &self.red.units)] {
            for group in groups {
                unit(&group.unit, &mut problems, side);
                if group.count == 0 {
                    problems.push(what(format!("{side} {}: a count of none", group.unit)));
                }
                if db.find(&group.unit).is_some_and(|id| db.get(id).is_structure()) && group.count != 1 {
                    problems.push(what(format!("{side} {}: a structure is one to a group", group.unit)));
                }
            }
        }
        let area = |id: &Option<String>, problems: &mut Vec<String>, context: &str| {
            if let Some(id) = id {
                if !areas.contains(id.as_str()) {
                    problems.push(what(format!("{context}: no area {id}")));
                }
            }
        };
        let tag = |id: &Option<String>, problems: &mut Vec<String>, context: &str| {
            if let Some(id) = id {
                if !tags.contains(id.as_str()) {
                    problems.push(what(format!("{context}: no group is tagged {id}")));
                }
            }
        };
        let done = |id: &Option<String>, problems: &mut Vec<String>, context: &str| {
            if let Some(id) = id {
                if !ids.contains(id.as_str()) {
                    problems.push(what(format!("{context}: no objective or beat {id}")));
                }
            }
        };
        if !self.objective.iter().any(|objective| objective.kind == Kind::Primary) {
            problems.push(what("needs a primary objective, to be won".into()));
        }
        for objective in &self.objective {
            let context = format!("objective {}", objective.id);
            area(&objective.area, &mut problems, &context);
            tag(&objective.tag, &mut problems, &context);
            done(&objective.after, &mut problems, &context);
            for key in &objective.units {
                unit(key, &mut problems, &context);
            }
            match objective.goal {
                Goal::Destroy if objective.tag.is_none() => problems.push(what(format!("{context}: destroy needs a tag"))),
                Goal::Have if objective.units.is_empty() => problems.push(what(format!("{context}: have needs units"))),
                Goal::Reach if objective.area.is_none() => problems.push(what(format!("{context}: reach needs an area"))),
                _ => {}
            }
            if objective.in_area && objective.area.is_none() {
                problems.push(what(format!("{context}: in_area needs an area")));
            }
            if objective.goal == Goal::Event && !self.beat.iter().any(|beat| beat.complete.contains(&objective.id)) {
                problems.push(what(format!("{context}: no beat completes it")));
            }
        }
        for beat in &self.beat {
            let context = format!("beat {}", beat.id);
            let when = &beat.when;
            let given = [when.at.is_some(), when.after.is_some(), when.enter.is_some(), when.lost.is_some(), when.every.is_some() && when.enter.is_none() && when.after.is_none()].into_iter().filter(|given| *given).count();
            if given != 1 {
                problems.push(what(format!("{context}: give exactly one of at, after, enter, lost and every")));
            }
            if when.every == Some(0) {
                problems.push(what(format!("{context}: every needs a number of seconds above 0")));
            }
            done(&when.after, &mut problems, &context);
            done(&when.until, &mut problems, &context);
            area(&when.enter, &mut problems, &context);
            tag(&when.lost, &mut problems, &context);
            for line in &beat.say {
                if !speakers.contains(line.who.as_str()) {
                    problems.push(what(format!("{context}: no speaker {}", line.who)));
                }
            }
            for send in &beat.send {
                tag(&send.group, &mut problems, &context);
                area(&send.gathered, &mut problems, &context);
                area(&send.intruders, &mut problems, &context);
                let chosen = [send.group.is_some(), send.gathered.is_some(), send.everyone].into_iter().filter(|given| *given).count();
                if chosen != 1 {
                    problems.push(what(format!("{context}: send needs one of group, gathered and everyone")));
                }
                if send.path.is_empty() == send.intruders.is_none() {
                    problems.push(what(format!("{context}: send needs a path or intruders, not both")));
                }
                for waypoint in &send.path {
                    if let Waypoint::Area(id) = waypoint {
                        area(&Some(id.clone()), &mut problems, &context);
                    }
                }
                if send.order.as_deref().is_some_and(|order| order != "attack" && order != "move") {
                    problems.push(what(format!("{context}: an order is attack or move")));
                }
            }
            for queue in &beat.queue {
                tag(&Some(queue.factory.clone()), &mut problems, &context);
                area(&queue.rally, &mut problems, &context);
                for (key, _) in &queue.units {
                    unit(key, &mut problems, &context);
                }
            }
            for id in &beat.alert {
                area(&Some(id.clone()), &mut problems, &context);
            }
            for id in &beat.complete {
                if !self.objective.iter().any(|objective| &objective.id == id && objective.goal == Goal::Event) {
                    problems.push(what(format!("{context}: completes {id}, which is no event objective")));
                }
            }
        }
        problems
    }

    /// The level's map.
    pub fn map_data(&self) -> MapData {
        super::maps::bundled(&self.map).unwrap_or_else(|| panic!("{}: no map {}", self.id, self.map))
    }

    /// The level's world on its map (`Level::map_data`), with both bases standing. Fog of war
    /// is on.
    pub fn build(&self, map: &MapData, seed: u64) -> Scenario {
        let config = SimConfig { map_units: map.map_units, friendly_fire: true, fog_of_war: true, ..SimConfig::default() };
        let terrain = super::terrain::Terrain::from_heights(map.map_units, map.heights.clone(), &map.blocked, map.water_level);
        let mut world = SimWorld::with_terrain(config, seed, terrain);
        world.deposits.clone_from(&map.deposits);
        world.deposits.extend(self.deposits.iter().map(|&[x, y]| (x, y)));
        world.vents.clone_from(&map.vents);
        spawn_map_scenery(&mut world, map);
        let commander = world.blueprints.id("command_rig");
        for (team, side) in [(Team::Blue, &self.blue), (Team::Red, &self.red)] {
            if let Some([x, y]) = side.commander {
                world.spawn_mobile(commander, team, point(x, y));
            }
        }
        // Structures first, so that no unit is in the way of one.
        for (team, side) in [(Team::Blue, &self.blue), (Team::Red, &self.red)] {
            let db = std::sync::Arc::clone(&world.blueprints);
            for group in side.units.iter().filter(|group| db.get(db.id(&group.unit)).is_structure()) {
                let blueprint = world.blueprints.id(&group.unit);
                let [cell_x, cell_y] = place(&world, blueprint, group.at).unwrap_or_else(|| panic!("{}: no room for {} near {:?}", self.id, group.unit, group.at));
                world.spawn_finished_structure(blueprint, team, cell_x, cell_y).expect("place found room");
            }
        }
        for (team, side) in [(Team::Blue, &self.blue), (Team::Red, &self.red)] {
            let db = std::sync::Arc::clone(&world.blueprints);
            for group in side.units.iter().filter(|group| !db.get(db.id(&group.unit)).is_structure()) {
                let blueprint = world.blueprints.id(&group.unit);
                for (x, y) in block_points(&world.blueprints, group, team) {
                    world.spawn_mobile(blueprint, team, point(x, y));
                }
            }
        }
        let start = |side: &Side| side.commander.or_else(|| side.units.first().map(|group| group.at)).unwrap_or_default();
        let ([bx, by], [rx, ry]) = (start(&self.blue), start(&self.red));
        world.starts = [point(bx, by), point(rx, ry)];
        world.player_starts[0] = world.starts[0];
        world.player_starts[1] = world.starts[1];
        world.start_economy(0, 0);
        for (economy, side) in world.economies.iter_mut().zip([&self.blue, &self.red]) {
            economy.mass = Res::from_num(side.materiel).min(economy.mass_capacity);
            economy.energy = Res::from_num(side.energy).min(economy.energy_capacity);
        }
        // Nothing has asked for anything yet, so nothing is short: without this, the resource
        // bar calls the economy stalled until the first build.
        for economy in &mut world.economies {
            economy.satisfaction = Res::ONE;
        }
        world.prepare_map();
        Scenario { world, opening_commands: Vec::new() }
    }
}

/// The corner cell of the open ground nearest `at` that a structure fits on, looking outward
/// ring by ring in a fixed order. An extractor looks for a free deposit instead.
pub fn place(world: &SimWorld, blueprint: super::blueprints::BlueprintId, at: [i32; 2]) -> Option<[u32; 2]> {
    let size = i32::from(world.blueprints.get(blueprint).footprint);
    let cells = world.config.map_units / TERRAIN_CELL_UNITS;
    // The cell whose footprint is centred nearest the point.
    let (center_x, center_y) = ((at[0] * 2 / TERRAIN_CELL_UNITS - size + 1) / 2, (at[1] * 2 / TERRAIN_CELL_UNITS - size + 1) / 2);
    for ring in 0..=PLACE_SEARCH_CELLS {
        let mut best: Option<(i32, [u32; 2])> = None;
        for dy in -ring..=ring {
            for dx in -ring..=ring {
                if dx.abs().max(dy.abs()) != ring {
                    continue;
                }
                let (x, y) = (center_x + dx, center_y + dy);
                if x < 0 || y < 0 || x + size > cells || y + size > cells {
                    continue;
                }
                let distance = dx * dx + dy * dy;
                if best.is_some_and(|(nearest, _)| nearest <= distance) {
                    continue;
                }
                if world.can_place(blueprint, x as u32, y as u32) {
                    best = Some((distance, [x as u32, y as u32]));
                }
            }
        }
        if let Some((_, cell)) = best {
            return Some(cell);
        }
    }
    None
}

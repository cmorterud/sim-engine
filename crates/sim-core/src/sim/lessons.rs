//! The tutorial's lessons (`data/tutorial.toml`): short, staged games that teach a new player the
//! controls, the economy, what things cost and why, and which units beat which. Each lesson sets
//! out its units on the flat duel ground, as a playtest scenario does, and lists the steps the
//! player is walked through. The steps are checked by the interface (`crate::tutorial`), from
//! what the player sees: nothing here gives an order the player did not, and nothing changes how
//! the simulation plays.
//!
//! Every lesson is fought on the same ground, with the same deposits, so that moving from one
//! lesson to the next restarts the match without drawing a new map.

use serde::Deserialize;

use crate::math::fp::{fp_int, Vec2Fp};

use super::blueprints::{BlueprintDb, Res};
use super::commands::SimCommand;
use super::components::Team;
use super::config::{SimConfig, TerrainStyle};
use super::playtest_scenarios::{block_points, Group};
use super::scenario::Scenario;
use super::world::SimWorld;

/// The lessons, as the game is built with them.
const SOURCE: &str = include_str!("../../../../data/tutorial.toml");
/// The ground's size, the duel ground's.
pub const MAP_UNITS: i32 = 5_120;
/// Materiel deposits, by cell, around the player's side: the same in every lesson, so that every
/// lesson has the same map. They sit round where a lesson's commander starts (`COMMANDER_AT`).
pub const DEPOSITS: [(u32, u32); 6] = [(50, 118), (50, 138), (70, 116), (70, 140), (84, 122), (84, 134)];
/// Energy and its storage for a lesson without a commander, enough that nothing ever stalls.
const PLENTY_ENERGY: i64 = 5_000_000;
/// Materiel and its storage for a lesson without a commander: a little, so that the economy is
/// not counted as stalled, though there is nothing to build.
const PLENTY_MATERIEL: i64 = 1_000;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub id: String,
    pub title: String,
    /// Where the camera starts: over the point, at the altitude. Over the player's start, at the
    /// game's usual height, if not given.
    pub camera: Option<[i32; 3]>,
    /// What the lesson teaches, shown before its first step.
    pub intro: String,
    /// Shown once its last step is done.
    pub outro: String,
    /// A commander for the player, at this position, with a real economy: income only from
    /// what the player builds, starting with `materiel` and `energy`. Without one, the player has
    /// only the units listed, with energy to spare and nothing to build.
    pub commander: Option<[i32; 2]>,
    #[serde(default)]
    pub materiel: i64,
    #[serde(default)]
    pub energy: i64,
    /// The player's units, laid out as a playtest scenario's are (data/scenarios.toml's header).
    #[serde(default)]
    pub blue: Vec<Group>,
    /// The other side's: "attack" attack-moves at the player's first group, "hold" stays put.
    #[serde(default)]
    pub red: Vec<Group>,
    /// Losing every unit fails the lesson, and it offers a retry.
    #[serde(default)]
    pub fail_if_wiped: bool,
    pub step: Vec<Step>,
}

/// One thing for the player to do, and how the interface tells it is done.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// What to do, with keys in brackets, like `[F]`. `{name:key}`, `{materiel:key}` and
    /// `{energy:key}` are filled in from the unit data, so the text never goes stale.
    pub text: String,
    pub goal: Goal,
    /// For `select`, `reach`, `build` and `have`: which unit, any of the player's if not given.
    pub unit: Option<String>,
    /// For `select`, `reach`, `build` and `have`: how many. 1 if not given.
    pub count: Option<u32>,
    /// For `reach`: the centre of the ring to reach, in world units, and its radius.
    pub at: Option<[i32; 2]>,
    pub radius: Option<i32>,
}

/// How a step is done.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    /// The player presses Next: for steps that only explain.
    Next,
    /// The camera moves a good way from where it was.
    Pan,
    /// The camera zooms well in or out.
    Zoom,
    /// The selection holds `count` of the player's units (of `unit`).
    Select,
    /// `count` of the player's mobile units (of `unit`) stand in the ring.
    Reach,
    /// No enemy unit is left.
    Destroy,
    /// The player has `count` finished units or structures of `unit`, counting what they started with.
    Have,
}

#[derive(Deserialize)]
struct File {
    lesson: Vec<Lesson>,
}

/// Every lesson, in the file's order. Panics if the file is malformed, which a test checks.
pub fn all() -> Vec<Lesson> {
    toml::from_str::<File>(SOURCE).expect("data/tutorial.toml parses").lesson
}

/// The lesson with this id, or its position in the list.
pub fn find(id: &str) -> Option<usize> {
    all().iter().position(|lesson| lesson.id == id)
}

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

impl Step {
    pub fn count(&self) -> u32 {
        self.count.unwrap_or(1)
    }

    /// Its text, with the unit data's names and numbers filled in.
    pub fn text(&self, db: &BlueprintDb) -> String {
        fill(&self.text, db)
    }
}

/// Fills `{name:key}`, `{materiel:key}` and `{energy:key}` from the unit data. A placeholder that
/// names no unit is left as it is, which a test catches.
pub fn fill(text: &str, db: &BlueprintDb) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('}') else {
            break;
        };
        let inner = &rest[start + 1..start + end];
        let filled = inner.split_once(':').and_then(|(what, key)| {
            let unit = db.get(db.find(key)?);
            match what {
                "name" => Some(unit.name.clone()),
                "materiel" => Some(unit.mass.to_num::<i64>().to_string()),
                "energy" => Some(unit.energy.to_num::<i64>().to_string()),
                _ => None,
            }
        });
        match filled {
            Some(filled) => out.push_str(&filled),
            None => out.push_str(&rest[start..=start + end]),
        }
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    out
}

impl Lesson {
    /// What is wrong with it against the unit data, if anything.
    pub fn problems(&self, db: &BlueprintDb) -> Vec<String> {
        let mut problems = Vec::new();
        let what = |detail: &str| format!("{}: {detail}", self.id);
        if self.step.is_empty() {
            problems.push(what("needs at least one step"));
        }
        if self.commander.is_none() && self.blue.is_empty() {
            problems.push(what("the player needs a commander or some units"));
        }
        for (side, groups) in [("blue", &self.blue), ("red", &self.red)] {
            for group in groups {
                let Some(id) = db.find(&group.unit) else {
                    problems.push(what(&format!("{side}: no unit {}", group.unit)));
                    continue;
                };
                let structure = db.get(id).is_structure();
                match (structure, group.at, group.cell) {
                    (true, None, Some(_)) if group.count == 1 => {}
                    (false, Some(_), None) if group.count > 0 => {}
                    _ => problems.push(what(&format!("{side} {}: a structure takes one cell, units a position and a count", group.unit))),
                }
                if group.order.as_deref().is_some_and(|order| order != "hold" && !(order == "attack" && side == "red" && !structure)) {
                    problems.push(what(&format!("{side} {}: only Red's units take an order, attack or hold", group.unit)));
                }
            }
        }
        for (index, step) in self.step.iter().enumerate() {
            let step_what = |detail: &str| what(&format!("step {}: {detail}", index + 1));
            if let Some(unit) = &step.unit {
                if db.find(unit).is_none() {
                    problems.push(step_what(&format!("no unit {unit}")));
                }
            }
            if step.goal == Goal::Reach && (step.at.is_none() || step.radius.is_none_or(|radius| radius <= 0)) {
                problems.push(step_what("a reach step needs a ring: at and a radius above 0"));
            }
            if step.goal == Goal::Have && step.unit.is_none() {
                problems.push(step_what("a have step needs a unit"));
            }
            if step.goal == Goal::Destroy && self.red.is_empty() {
                problems.push(step_what("a destroy step needs an enemy"));
            }
            let text = step.text(db);
            if text.contains('{') || text.contains('}') {
                problems.push(step_what(&format!("a placeholder names no unit: {text}")));
            }
        }
        problems
    }

    /// The lesson's world, with Red's opening orders. Fog of war is off: a lesson shows the
    /// player everything, as the steps talk about what is there.
    pub fn build(&self, seed: u64) -> Scenario {
        let config = SimConfig { map_units: MAP_UNITS, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
        let mut world = SimWorld::new(config, seed);
        world.deposits.extend(DEPOSITS);
        if let Some([x, y]) = self.commander {
            world.spawn_mobile(world.blueprints.id("command_rig"), Team::Blue, point(x, y));
        }
        let mut red_attackers = Vec::new();
        let mut red_start = None;
        for (team, groups) in [(Team::Red, &self.red), (Team::Blue, &self.blue)] {
            for group in groups {
                let blueprint = world.blueprints.id(&group.unit);
                if let Some([cell_x, cell_y]) = group.cell {
                    let id = world.spawn_finished_structure(blueprint, team, cell_x, cell_y).unwrap_or_else(|| panic!("{}: {} does not fit at cell {cell_x}, {cell_y}", self.id, group.unit));
                    if team == Team::Red {
                        red_start = red_start.or_else(|| world.unit_position(id).map(|at| at.xy()));
                    }
                    continue;
                }
                let ids: Vec<_> = block_points(&world.blueprints, group, team).into_iter().map(|(x, y)| world.spawn_mobile(blueprint, team, point(x, y))).collect();
                if team == Team::Red {
                    red_start = red_start.or_else(|| group.at.map(|[x, y]| point(x, y)));
                    if group.attacks() {
                        red_attackers.extend(ids);
                    }
                }
            }
        }
        let blue_start = self.commander.or_else(|| self.blue.first().and_then(|group| group.at)).map_or(point(MAP_UNITS / 4, MAP_UNITS / 2), |[x, y]| point(x, y));
        world.starts = [blue_start, red_start.unwrap_or(point(MAP_UNITS * 3 / 4, MAP_UNITS / 2))];
        if self.commander.is_some() {
            world.start_economy(self.materiel, self.energy);
        } else {
            world.start_economy(0, 0);
            for economy in &mut world.economies {
                for value in [&mut economy.base_energy_capacity, &mut economy.energy_capacity, &mut economy.energy] {
                    *value = Res::from_num(PLENTY_ENERGY);
                }
                for value in [&mut economy.base_mass_capacity, &mut economy.mass_capacity, &mut economy.mass] {
                    *value = Res::from_num(PLENTY_MATERIEL);
                }
            }
        }
        // Nothing has asked for anything yet, so nothing is short: without this, a side with
        // nothing that builds never works out its share, and the resource bar calls it stalled.
        for economy in &mut world.economies {
            economy.satisfaction = Res::ONE;
        }
        world.prepare_map();
        let opening_commands = if red_attackers.is_empty() { Vec::new() } else { vec![SimCommand::AttackMove { units: red_attackers, goal: blue_start }] };
        Scenario { world, opening_commands }
    }
}

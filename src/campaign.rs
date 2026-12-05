//! The campaign's director: runs a level's script (`sim::campaign`, data/campaign.toml) for the
//! enemy, and keeps track of the player's objectives.
//!
//! Every tick it looks at the world, as an AI opponent does, and gives the enemy ordinary
//! commands: queue these at that factory, send what has gathered at the rally point across the
//! north crossing, go after the units in the base. They go through the same door as the
//! player's, so they are recorded in a replay and played back from it, and nothing the director
//! does reaches the world any other way. It reads the whole world, fog or none, as a script may.
//!
//! What it knows of how the level stands, it reports as a `CampaignStatus` for the interface.
#![deny(clippy::float_arithmetic)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::math::fp::{fp_int, Vec2Fp};
use crate::sim::blueprints::BlueprintId;
use crate::sim::campaign::{block_points, CampaignStatus, Goal, Kind, Level, ObjectiveState, Outcome, Send, Waypoint};
use crate::sim::commands::SimCommand;
use crate::sim::components::{Blueprinted, Order, OrderKind, Position, SimId, Team, UnitStats};
use crate::sim::world::{MatchResult, SimWorld};

/// The director looks at the world every this many ticks: twice a second.
pub const THINK_TICKS: u32 = 5;
/// How long a warning flashes on the player's screen, in ticks.
pub const ALERT_TICKS: u32 = 200;
/// Lines of radio the status keeps.
const RADIO_KEPT: usize = 12;
const TICKS_PER_SECOND: u32 = 10;

/// One unit, as the director sees it.
#[derive(Copy, Clone, Debug)]
struct Seen {
    id: SimId,
    team: Team,
    blueprint: BlueprintId,
    x: i64,
    y: i64,
    structure: bool,
    finished: bool,
    idle: bool,
    /// A mobile unit that fights: not a builder, not a commander, armed.
    fighter: bool,
    air: bool,
}

fn look(world: &SimWorld) -> Vec<Seen> {
    let commanders: BTreeSet<SimId> = world.commanders.iter().flatten().copied().collect();
    world
        .units
        .iter()
        .filter_map(|&(id, entity)| {
            let stats = world.ecs.get::<&UnitStats>(entity).ok()?;
            let blueprint = world.ecs.get::<&Blueprinted>(entity).ok()?.0;
            let position = world.ecs.get::<&Position>(entity).ok()?.0;
            let idle = world.ecs.get::<&Order>(entity).is_ok_and(|order| order.kind == OrderKind::Idle);
            let finished = world.ecs.get::<&crate::sim::components::Construction>(entity).is_err();
            let unit = world.blueprints.get(blueprint);
            let fighter = !stats.is_structure && !commanders.contains(&id) && unit.builds.is_empty() && unit.weapon.is_some() && unit.transport.is_none();
            Some(Seen { id, team: stats.team, blueprint, x: position.x.to_num::<i64>(), y: position.y.to_num::<i64>(), structure: stats.is_structure, finished, idle, fighter, air: unit.flight.is_some() })
        })
        .collect()
}

fn inside(unit: &Seen, at: [i32; 2], radius: i32) -> bool {
    let (dx, dy) = (unit.x - i64::from(at[0]), unit.y - i64::from(at[1]));
    dx * dx + dy * dy <= i64::from(radius) * i64::from(radius)
}

fn point(at: [i32; 2]) -> Vec2Fp {
    Vec2Fp::new(fp_int(at[0]), fp_int(at[1]))
}

/// The level's script, running.
#[derive(Clone, Debug)]
pub struct Director {
    level: &'static Level,
    /// The units each tag names that are still alive, in order.
    tags: BTreeMap<String, Vec<SimId>>,
    /// Tags that have ever named a unit, so that one not filled yet is not counted as lost.
    filled: BTreeSet<String>,
    /// Units the script has sent somewhere, which no longer count as gathered.
    sent: BTreeSet<SimId>,
    /// The tick each objective and beat was done, by id.
    done: BTreeMap<String, u32>,
    /// For each beat, the tick it next may happen, for those that repeat.
    next_due: Vec<u32>,
    status: Arc<CampaignStatus>,
}

impl Director {
    /// The script for the level at `index` in `sim::campaign::all()`, for its world as it was
    /// built (`Level::build`), before its first tick.
    pub fn new(index: usize, world: &SimWorld) -> Self {
        let level = &crate::sim::campaign::all()[index];
        let seen = look(world);
        let mut tags: BTreeMap<String, Vec<SimId>> = BTreeMap::new();
        let mut claimed = BTreeSet::new();
        // Each tagged group's units are those of its kind nearest where the level put them.
        for (team, side) in [(Team::Blue, &level.blue), (Team::Red, &level.red)] {
            for group in &side.units {
                let names: Vec<&str> = group.all_tags().collect();
                if names.is_empty() {
                    continue;
                }
                let blueprint = world.blueprints.id(&group.unit);
                let points = if world.blueprints.get(blueprint).is_structure() { vec![(group.at[0], group.at[1])] } else { block_points(&world.blueprints, group, team) };
                for (x, y) in points {
                    let nearest = seen
                        .iter()
                        .filter(|unit| unit.team == team && unit.blueprint == blueprint && !claimed.contains(&unit.id))
                        .min_by_key(|unit| ((unit.x - i64::from(x)).pow(2) + (unit.y - i64::from(y)).pow(2), unit.id));
                    if let Some(unit) = nearest {
                        claimed.insert(unit.id);
                        for name in &names {
                            tags.entry((*name).to_string()).or_default().push(unit.id);
                        }
                    }
                }
            }
        }
        if let Some(commander) = world.commanders.get(world.first_player(Team::Red).index()).copied().flatten() {
            tags.entry("commander".to_string()).or_default().push(commander);
        }
        let filled = tags.keys().cloned().collect();
        let status = CampaignStatus {
            level: index,
            objectives: level.objective.iter().map(|_| (ObjectiveState::Hidden, None)).collect(),
            ..CampaignStatus::default()
        };
        let mut director = Self { level, tags, filled, sent: BTreeSet::new(), done: BTreeMap::new(), next_due: vec![0; level.beat.len()], status: Arc::new(status) };
        director.update(world);
        director
    }

    pub fn level(&self) -> &'static Level {
        self.level
    }

    /// How the level stands, for the interface.
    pub fn status(&self) -> Arc<CampaignStatus> {
        Arc::clone(&self.status)
    }

    /// How many units the tag names that are still alive, as of the last look.
    pub fn tagged(&self, tag: &str) -> usize {
        self.tags.get(tag).map_or(0, Vec::len)
    }

    fn is_done(&self, id: &str) -> bool {
        self.done.contains_key(id)
    }

    /// The enemy's commands for this tick, from the beats that are due. Called before the tick.
    pub fn think(&mut self, world: &SimWorld) -> Vec<SimCommand> {
        let tick = world.current_tick;
        if !tick.is_multiple_of(THINK_TICKS) || world.match_result.is_some() || self.status.outcome.is_some() {
            return Vec::new();
        }
        let seen = look(world);
        self.forget_the_dead(&seen);
        let mut commands = Vec::new();
        let level = self.level;
        for (index, beat) in level.beat.iter().enumerate() {
            let when = &beat.when;
            let repeats = when.every.is_some();
            if (!repeats && self.is_done(&beat.id)) || tick < self.next_due[index] || when.until.as_deref().is_some_and(|until| self.is_done(until)) {
                continue;
            }
            let due = if let Some(area) = &when.enter {
                let area = level.area(area).expect("checked by problems");
                seen.iter().any(|unit| unit.team == Team::Blue && inside(unit, area.at, area.radius))
            } else if let Some(at) = when.at {
                tick >= at * TICKS_PER_SECOND
            } else if let Some(after) = &when.after {
                self.done.get(after).is_some_and(|&done| tick >= done + when.delay * TICKS_PER_SECOND)
            } else if let Some(tag) = &when.lost {
                self.filled.contains(tag) && self.tags.get(tag).is_none_or(Vec::is_empty)
            } else if let Some(every) = when.every {
                every > 0 && tick >= when.from * TICKS_PER_SECOND
            } else {
                false
            };
            if !due {
                continue;
            }
            // A beat that sends units, with none to send, waits until there are some: its
            // warning would be for nothing.
            let mut orders = Vec::new();
            let mut sent_any = beat.send.is_empty();
            for send in &beat.send {
                sent_any |= self.send(send, &seen, &mut orders);
            }
            if !sent_any {
                continue;
            }
            if let Some(every) = when.every {
                self.next_due[index] = tick + every * TICKS_PER_SECOND;
            }
            self.done.entry(beat.id.clone()).or_insert(tick);
            let status = Arc::make_mut(&mut self.status);
            for line in &beat.say {
                let who = level.speaker.iter().position(|speaker| speaker.id == line.who).expect("checked by problems");
                status.radio.push((tick, who, line.text.clone()));
            }
            let excess = status.radio.len().saturating_sub(RADIO_KEPT);
            status.radio.drain(..excess);
            for area in &beat.alert {
                let area = level.area.iter().position(|other| &other.id == area).expect("checked by problems");
                status.alerts.push((area, tick + ALERT_TICKS));
            }
            for id in &beat.complete {
                self.done.entry(id.clone()).or_insert(tick);
            }
            for queue in &beat.queue {
                for &factory in self.tags.get(&queue.factory).map_or(&[][..], Vec::as_slice) {
                    if let Some(area) = queue.rally.as_deref().and_then(|id| level.area(id)) {
                        commands.push(SimCommand::SetRally { factory, point: point(area.at) });
                    }
                    for (key, count) in &queue.units {
                        commands.push(SimCommand::QueueUnit { factory, blueprint: world.blueprints.id(key), count: *count });
                    }
                    if queue.repeat {
                        commands.push(SimCommand::SetRepeat { factory, repeat: true });
                    }
                }
            }
            commands.append(&mut orders);
        }
        commands
    }

    /// Drops units that are gone from the tags and the sent.
    fn forget_the_dead(&mut self, seen: &[Seen]) {
        let alive: BTreeSet<SimId> = seen.iter().map(|unit| unit.id).collect();
        for ids in self.tags.values_mut() {
            ids.retain(|id| alive.contains(id));
        }
        self.sent.retain(|id| alive.contains(id));
    }

    /// Gives the order, and says whether there was anyone to give it to.
    fn send(&mut self, send: &Send, seen: &[Seen], commands: &mut Vec<SimCommand>) -> bool {
        let level = self.level;
        let chosen: Vec<&Seen> = if let Some(tag) = &send.group {
            let ids = self.tags.get(tag).cloned().unwrap_or_default();
            seen.iter().filter(|unit| ids.contains(&unit.id)).collect()
        } else if let Some(area) = &send.gathered {
            let area = level.area(area).expect("checked by problems");
            seen.iter().filter(|unit| unit.team == Team::Red && unit.fighter && unit.idle && !self.sent.contains(&unit.id) && inside(unit, area.at, area.radius)).collect()
        } else {
            seen.iter().filter(|unit| unit.team == Team::Red && unit.fighter).collect()
        };
        if chosen.len() < send.at_least as usize || chosen.is_empty() {
            return false;
        }
        let attack = send.order.as_deref() != Some("move");
        let goals: Vec<Vec2Fp> = if let Some(area) = &send.intruders {
            let area = level.area(area).expect("checked by problems");
            let intruders: Vec<&Seen> = seen.iter().filter(|unit| unit.team == Team::Blue && inside(unit, area.at, area.radius)).collect();
            if intruders.is_empty() {
                return false;
            }
            let count = intruders.len() as i64;
            let (x, y) = intruders.iter().fold((0, 0), |(x, y), unit| (x + unit.x, y + unit.y));
            vec![point([(x / count) as i32, (y / count) as i32])]
        } else {
            send.path
                .iter()
                .map(|waypoint| match waypoint {
                    Waypoint::Area(id) => point(level.area(id).expect("checked by problems").at),
                    Waypoint::Point(at) => point(*at),
                })
                .collect()
        };
        // Aircraft and ground units go separately, so that neither waits for the other.
        for air in [false, true] {
            let units: Vec<SimId> = chosen.iter().filter(|unit| unit.air == air).map(|unit| unit.id).collect();
            if units.is_empty() {
                continue;
            }
            for (step, &goal) in goals.iter().enumerate() {
                let queued = step > 0;
                if send.intruders.is_some() {
                    commands.push(SimCommand::AttackMove { units: units.clone(), goal });
                } else {
                    commands.push(SimCommand::FormationMove { units: units.clone(), goal, attack, queued });
                }
            }
        }
        let ids: Vec<SimId> = chosen.iter().map(|unit| unit.id).collect();
        self.sent.extend(ids.iter().copied());
        if let Some(tag) = &send.tag {
            let tagged = self.tags.entry(tag.clone()).or_default();
            for &id in &ids {
                if !tagged.contains(&id) {
                    tagged.push(id);
                }
            }
            self.filled.insert(tag.clone());
        }
        true
    }

    /// Works out the objectives and the outcome from the world as it now is. Called after each
    /// tick.
    pub fn update(&mut self, world: &SimWorld) {
        let tick = world.current_tick;
        let ended = world.match_result.is_some();
        if self.status.outcome.is_some() || (!tick.is_multiple_of(THINK_TICKS) && !ended) {
            return;
        }
        let seen = look(world);
        self.forget_the_dead(&seen);
        let level = self.level;
        let mut status = (*self.status).clone();
        status.alerts.retain(|&(_, until)| until > tick);
        // Objectives given and done in one look all pass at once, in order.
        for (index, objective) in level.objective.iter().enumerate() {
            let (state, _) = status.objectives[index];
            if state == ObjectiveState::Hidden && objective.after.as_deref().is_none_or(|after| self.is_done(after)) {
                status.objectives[index].0 = ObjectiveState::Active;
            }
            if status.objectives[index].0 != ObjectiveState::Active {
                continue;
            }
            let area = objective.area.as_deref().and_then(|id| level.area(id));
            let count = objective.count() as usize;
            let (complete, note) = match objective.goal {
                Goal::Destroy => {
                    let tag = objective.tag.as_deref().expect("checked by problems");
                    let left = self.tags.get(tag).map_or(0, Vec::len);
                    (self.filled.contains(tag) && left == 0, (left > 0).then(|| if left == 1 { "1 left".to_string() } else { format!("{left} left") }))
                }
                Goal::Have => {
                    let kinds: Vec<BlueprintId> = objective.units.iter().map(|key| world.blueprints.id(key)).collect();
                    let have = seen.iter().filter(|unit| unit.team == Team::Blue && unit.finished && kinds.contains(&unit.blueprint) && (!objective.in_area || area.is_some_and(|area| inside(unit, area.at, area.radius)))).count();
                    (have >= count, (count > 1).then(|| format!("{} of {count}", have.min(count))))
                }
                Goal::Reach => {
                    let area = area.expect("checked by problems");
                    let have = seen.iter().filter(|unit| unit.team == Team::Blue && !unit.structure && inside(unit, area.at, area.radius)).count();
                    (have >= count, (count > 1).then(|| format!("{} of {count} there", have.min(count))))
                }
                Goal::Event => (self.is_done(&objective.id), None),
            };
            status.objectives[index].1 = note;
            if complete {
                status.objectives[index] = (ObjectiveState::Done(tick), None);
                self.done.entry(objective.id.clone()).or_insert(tick);
            }
        }
        let all_primaries = level.objective.iter().zip(&status.objectives).all(|(objective, (state, _))| objective.kind != Kind::Primary || matches!(state, ObjectiveState::Done(_)));
        status.outcome = match world.match_result {
            Some(MatchResult::Winner(Team::Red) | MatchResult::Draw) => Some((Outcome::Lost, tick)),
            _ if all_primaries => Some((Outcome::Won, tick)),
            _ => None,
        };
        if status != *self.status {
            self.status = Arc::new(status);
        }
    }
}

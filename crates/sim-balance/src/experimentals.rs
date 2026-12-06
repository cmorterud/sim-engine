//! Experimentals (T4) from the model (2026-12-05, the design owner's goal: "I want to add
//! experimentals of my own and they need to be derivable from the cost model").
//!
//! An experimental is written as a short entry in data/experimentals.toml: what it is (domain,
//! role, movement), what it costs, how fast it goes against its domain's line, what its weapons
//! are for, and the unit that should beat it at equal cost. `derive` fills in every other stat by
//! the rules every other unit follows, carried to tier 4, and solves its strength from the design
//! owner's target (2026-12-05, his pick): it beats an equal cost of its domain's T3 line unit
//! keeping the bottom of `[counters] winner_survivors`, and its named answer still beats it at
//! equal cost. `--balance-derive experimental <key>` prints the card and writes the unit into
//! data/units.toml.
//!
//! | Stat | Rule |
//! | --- | --- |
//! | strength | solved: beats an equal cost of its domain's T3 line keeping `winner_survivors[0]` |
//! | health, damage | the strength split by its time to kill, `[model]` at T4 times its role |
//! | reach | `[model]` closing share at T4 x its speed x its time to kill; artillery and anti-air as multiples of the T4 line's reach; at sea, the Battleship's guns and anti-air carried one tier on (closing share and time to kill, T3 to T4) times its role |
//! | speed | the entry's multiple of its domain's T3 line unit |
//! | radius | the ground the equal cost of its T3 line stands on: the line's radius x sqrt(cost / its cost) |
//! | turning | its tier's line circle (`[constants] hull_turning`), its tightest arc in its own radii (`hull_arc_anchor`) |
//! | sight | a little past its gun, as the land line sees (`balance::gun_sight`), or its T3 line's (`balance::tier_sight`) |
//! | reload, turrets | guns and lasers at the T3 line's reload, artillery at its role's; as many turrets as keep every shot to the T1 line unit's health, each spreading its fire |
//! | shell flight | `balance::shell_speed` and `balance::artillery_shell_speed`; flak the `[shells] flak_speed` anchor |
//! | flak burst, spread | the Mobile Flak's (`[splash] kept_anti_air`, `[constants.owned] spreads`) |
//! | turret | `balance::turret_swivel` |
//! | energy, build time | the anchor's energy per materiel and build seconds per materiel |

use std::fmt::Write as _;
use std::sync::Arc;

use serde::Deserialize;

use crate::balance::{self, cost_at, mirrored_on, model_time_to_kill, nearest_strength, Anchor, Field, Side, Tactics, TARGETS};
use sim_core::sim::blueprints::{BlueprintDb, BlueprintId, Targets};
use sim_core::sim::grounds::Ground;

/// The experimentals written down, compiled into the program.
pub const EXPERIMENTALS: &str = include_str!("../../../data/experimentals.toml");

/// Every experimental's unit block in data/units.toml sits between these lines, with its key.
pub const BEGIN_MARK: &str = "# experimental begin: ";
pub const END_MARK: &str = "# experimental end: ";

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    #[serde(default)]
    pub experimental: Vec<Spec>,
}

/// One experimental, as its designer writes it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub id: String,
    pub name: String,
    /// "land" or "navy". Air waits for a T4 anti-air rule (the plan, decision 3).
    pub domain: String,
    /// On land: "land" (the default), "hover" or "seabed". At sea: "naval".
    pub movement: Option<String>,
    /// "line", "heavy" or "artillery".
    pub role: String,
    /// Materiel.
    pub cost: f64,
    /// Its top speed over its domain's T3 line unit's.
    pub speed_over_line: f64,
    pub weapons: Vec<WeaponSpec>,
    /// The unit that beats it at equal cost.
    pub answer: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponSpec {
    /// "surface" or "air".
    pub job: String,
    /// "gun", "artillery" or "laser". At aircraft, a gun.
    pub kind: String,
    /// Its share of the unit's damage a second.
    pub share: f64,
}

pub fn parse(text: &str) -> Result<File, String> {
    toml::from_str(text).map_err(|error| error.to_string())
}

/// The experimentals in data/experimentals.toml.
pub fn standard() -> File {
    parse(EXPERIMENTALS).expect("data/experimentals.toml is valid")
}

fn targets() -> toml::Table {
    TARGETS.parse().expect("data/balance_targets.toml is valid")
}

fn number(value: &toml::Value) -> f64 {
    value.as_float().or_else(|| value.as_integer().map(|value| value as f64)).expect("a number")
}

/// What its role sets: its time to kill over its domain's line at T4, its reload in seconds, and
/// artillery's least range as a share of its reach.
struct RoleShape {
    time_to_kill: f64,
    reload_seconds: f64,
    min_range: Option<f64>,
}

fn t3_line_reload() -> f64 {
    balance::t3_land_roles().into_iter().find(|role| role.role == "line").expect("a T3 line role").reload_seconds
}

fn role_shape(role: &str) -> Result<RoleShape, String> {
    let t3 = balance::t3_land_roles();
    let t3_role = |name: &str| t3.iter().find(|role| role.role == name).cloned().expect("a T3 land role");
    let line = t3_role("line");
    match role {
        "line" => Ok(RoleShape { time_to_kill: 1.0, reload_seconds: line.reload_seconds, min_range: None }),
        // The Siege Walker's, the only heavy role: its time to kill over the T3 line's.
        "heavy" => {
            let heavy = t3_role("heavy");
            Ok(RoleShape { time_to_kill: heavy.time_to_kill / line.time_to_kill, reload_seconds: heavy.reload_seconds, min_range: None })
        }
        // `[model] role_time_to_kill artillery`; the reload and least range of the Light
        // Artillery, the only artillery role.
        "artillery" => {
            let artillery = balance::t1_land_roles().into_iter().find(|role| role.role == "artillery").expect("a T1 artillery role");
            let factor = number(&targets()["model"]["role_time_to_kill"]["artillery"]);
            Ok(RoleShape { time_to_kill: factor, reload_seconds: artillery.reload_seconds, min_range: artillery.min_range })
        }
        other => Err(format!("role {other:?}: an experimental's role is line, heavy or artillery")),
    }
}

/// An experimental's numbers, worked out.
#[derive(Clone, Debug)]
pub struct Derivation {
    pub key: String,
    /// The unit's block for data/units.toml, between its marks.
    pub block: String,
    /// The strength multiplier its target solved, over the price list's.
    pub strength: f64,
    /// Its score against an equal cost of its T3 line, and its answer's against it.
    pub score_against_line: f64,
    pub answer_score: f64,
    /// Each stat, its value and the rule that set it.
    pub card: Vec<(String, String, String)>,
}

/// The numbers that do not depend on its strength.
struct Shape {
    domain: &'static str,
    movement: Option<&'static str>,
    line_key: String,
    time_to_kill: f64,
    speed: f64,
    radius: f64,
    turn_rate: u32,
    turn_radius: f64,
    health_unit: f64,
    weapons: Vec<WeaponShape>,
    sight: Option<f64>,
    mass: f64,
    energy: f64,
    build_time: f64,
}

#[derive(Copy, Clone)]
struct WeaponShape {
    targets: &'static str,
    kind: &'static str,
    range: f64,
    reload_ticks: u32,
    projectile_speed: Option<f64>,
    damage_per_second_unit: f64,
    min_range: f64,
    /// The most one shot may do: its turrets are as many as keep each shot to it.
    shot_cap: f64,
    /// Flak: its burst and its spread, the Mobile Flak's.
    splash: f64,
    spread: f64,
}

impl WeaponShape {
    /// How many turrets carry it at a strength: enough that no shot does more than its cap.
    fn turrets(&self, strength: f64) -> usize {
        let shot = self.damage_per_second_unit * strength * f64::from(self.reload_ticks) / sim_core::sim::blueprints::TICKS_PER_SECOND as f64;
        (shot / self.shot_cap).ceil().max(1.0) as usize
    }
}

/// What carries the Battleship's reach from T3 to T4: the closing share's step and the time to
/// kill's step at sea.
fn sea_reach_carry() -> f64 {
    let targets = targets();
    let shares = targets["model"]["closing_share_land"].as_array().expect("by tier");
    number(&shares[3]) / number(&shares[2]) * model_time_to_kill(4, "navy") / model_time_to_kill(3, "navy")
}

fn shape(db: &BlueprintDb, spec: &Spec) -> Result<Shape, String> {
    let targets = targets();
    let model = &targets["model"];
    let anchor = Anchor::from_targets();
    let (domain, movement) = match (spec.domain.as_str(), spec.movement.as_deref()) {
        ("land", None | Some("land")) => ("land", None),
        ("land", Some("hover")) => ("land", Some("hover")),
        ("land", Some("seabed")) => ("land", Some("seabed")),
        ("navy", None | Some("naval")) => ("navy", Some("naval")),
        (domain, movement) => return Err(format!("domain {domain:?} with movement {movement:?}: land (land, hover, seabed) or navy (naval)")),
    };
    if spec.cost <= 0.0 || spec.speed_over_line <= 0.0 {
        return Err("cost and speed_over_line must be above zero".into());
    }
    let shares: f64 = spec.weapons.iter().map(|weapon| weapon.share).sum();
    if spec.weapons.is_empty() || (shares - 1.0).abs() > 1e-6 {
        return Err(format!("its weapons' shares add to {shares}, not 1"));
    }
    let role = role_shape(&spec.role)?;
    let line_key = targets["price_list"]["line"][domain][2].as_str().expect("a T3 line unit").to_string();
    let line = db.get(db.find(&line_key).ok_or("no T3 line unit")?);
    let line_cost = cost_at(line, 4);

    // Time to kill: [model] at T4 in its domain, times its role.
    let line_time_to_kill = model_time_to_kill(4, domain);
    let time_to_kill = line_time_to_kill * role.time_to_kill;
    // Speed, units a tick: the entry's multiple of the T3 line's, to a tenth.
    let line_speed = line.speed.to_num::<f64>();
    let speed = (line_speed * spec.speed_over_line * 10.0).round() / 10.0;
    // Reach: closing share at T4 x speed x time to kill (speeds a second).
    let mut closing = number(&model["closing_share_land"].as_array().expect("by tier")[3]);
    if domain == "navy" {
        closing *= number(&model["closing_share_navy_over_land"]);
    }
    let per_second = sim_core::sim::blueprints::TICKS_PER_SECOND as f64;
    let mut line_reach = closing * line_speed * per_second * line_time_to_kill;
    let mut own_reach = closing * speed * per_second * time_to_kill;
    let mut anti_air_reach = number(&model["mobile_anti_air_over_line"]) * line_reach;
    // At sea the Battleship's reach is not its speed's: it outranges the T2 Artillery
    // Installation ([domains.cells] battleship_over_t2_artillery_reach). An experimental carries
    // that reach one tier on, by the closing share and the time to kill from T3 to T4, times its
    // role, whatever its speed (the design owner's pick, 2026-12-05); its anti-air carries the
    // Battleship's the same way.
    if domain == "navy" {
        let carry = sea_reach_carry();
        let guns = line.weapon.as_ref().ok_or("the T3 navy line unit has guns")?;
        let air = line.extra_weapons.iter().find(|weapon| weapon.targets == Targets::Air).ok_or("the T3 navy line unit has anti-air")?;
        line_reach = guns.range.to_num::<f64>() * carry;
        own_reach = line_reach * role.time_to_kill;
        anti_air_reach = air.range.to_num::<f64>() * carry;
    }

    // Size: the ground its cost of T3 line units stands on.
    let line_radius = line.radius.to_num::<f64>();
    let radius = (line_radius * (spec.cost / line_cost).sqrt()).round();
    // Turning: the line's circle; its tightest arc as many of its radii as the anchor's.
    let line_turn = f64::from(line.turn_rate.ok_or("the T3 line unit turns")?);
    let turn_rate = (line_turn * speed / line_speed).round() as u32;
    let arc_anchor = db.get(db.id(targets["constants"]["hull_arc_anchor"].as_str().expect("a unit")));
    let arc_radii = f64::from(arc_anchor.turn_radius) / arc_anchor.radius.to_num::<f64>();
    let turn_radius = (arc_radii * radius).round();

    // Strength by the price list's σ, before the solver scales it: S = cost x anchor x tier
    // efficiency x domain base, split by the time to kill.
    let price_list = &targets["price_list"];
    let efficiency = number(&price_list["tier_efficiency"].as_array().expect("by tier")[3]);
    let base = number(&price_list["domain_base"][domain]);
    let strength = spec.cost * anchor.efficiency() * efficiency * base;
    let health_unit = strength * time_to_kill.sqrt();
    let damage_unit = strength / time_to_kill.sqrt();

    // Shot sizes (2026-12-05, the design owner's pick: an experimental's turrets spread their
    // fire): guns and lasers fire at the T3 line's reload, and no shot does more than the T1 line
    // unit's health in what it hits, the anchor's on the surface and the T1 fighter's in the air.
    let gatling = t3_line_reload();
    let anchor_health = anchor.health;
    let air_line = targets["radii"]["air"]["t1"].as_str().expect("the T1 air line unit");
    let air_health = db.get(db.id(air_line)).health.to_num::<f64>();
    let mut weapons = Vec::new();
    let mut gun_only = true;
    for weapon in &spec.weapons {
        let air = match weapon.job.as_str() {
            "surface" => false,
            "air" => true,
            other => return Err(format!("job {other:?}: surface or air")),
        };
        let reload_seconds = if weapon.kind == "artillery" { role.reload_seconds } else { gatling };
        let reload_ticks = (reload_seconds * per_second).round().max(1.0) as u32;
        let (mut splash, mut spread) = (0.0, 0.0);
        let (kind, range, projectile_speed, min_range) = match (air, weapon.kind.as_str()) {
            (true, "flak") => {
                // Flak (the design owner's ask, 2026-12-05): it reaches as its gun anti-air would,
                // and bursts and spreads as the Mobile Flak does, the mobile flak there is
                // ([splash] kept_anti_air, [constants.owned] spreads), its shell the
                // [shells] flak_speed anchor.
                gun_only = false;
                let mobile_flak = db.get(db.id("t2_mobile_flak")).weapon.ok_or("the Mobile Flak has a gun")?;
                splash = balance::anti_air_splash("t2_mobile_flak");
                spread = mobile_flak.spread.to_num::<f64>();
                ("flak", anti_air_reach, Some(balance::target_number("shells", "flak_speed")), 0.0)
            }
            (true, "gun") => {
                // Mobile anti-air reaches its multiple of its tier's line; at sea, the Battleship's
                // carried one tier on.
                gun_only = false;
                let range = anti_air_reach;
                ("shell", range, Some(balance::target_number("shells", "anti_air_speed")), 0.0)
            }
            (false, "gun") => {
                let flight = if domain == "navy" {
                    balance::target_number("constants", "ship_gun_speed")
                } else {
                    (own_reach / (anchor.range / anchor.projectile_speed)).round()
                };
                ("shell", own_reach, Some(flight), 0.0)
            }
            (false, "laser") => {
                gun_only = false;
                ("laser", own_reach, None, 0.0)
            }
            (false, "artillery") => {
                gun_only = false;
                let over = model["artillery_over_line"].as_array().expect("by tier");
                let range = number(&over[over.len() - 1]) * line_reach;
                // Lobbed at one angle: the Light Artillery's speed x sqrt(reach / its reach).
                let anchor_key = targets["shells"]["artillery_anchor"].as_str().expect("a unit");
                let shell = db.get(db.id(anchor_key)).weapon.ok_or("the artillery anchor has a gun")?;
                let flight = (shell.projectile_speed.to_num::<f64>() * (range / shell.range.to_num::<f64>()).sqrt() * 10.0).round() / 10.0;
                ("artillery", range, Some(flight), (range * role.min_range.unwrap_or(0.5)).round())
            }
            (air, kind) => return Err(format!("a {kind:?} {}: guns or flak at aircraft; guns, lasers or artillery at the surface", if air { "at aircraft" } else { "at the surface" })),
        };
        weapons.push(WeaponShape {
            targets: if air { "air" } else { "ground" },
            kind,
            range: range.round(),
            reload_ticks,
            projectile_speed,
            damage_per_second_unit: damage_unit * weapon.share,
            min_range,
            shot_cap: if air { air_health } else { anchor_health },
            splash,
            spread,
        });
    }
    // Sight: past its gun as the land line sees, for a land unit whose guns all fire straight at
    // the ground; its T3 line's otherwise.
    let sight = if domain == "land" && gun_only {
        let line_role = balance::t1_land_roles().into_iter().find(|role| role.role == "line").expect("a line role");
        let reach = weapons.iter().map(|weapon| weapon.range).fold(0.0, f64::max);
        Some((reach * line_role.sight_over_range / 5.0).round() * 5.0)
    } else {
        Some(line.vision.to_num::<f64>())
    };
    // Economy: the anchor's energy per materiel, and its build seconds per materiel at a T1 Land
    // Factory's build power, as every land role's.
    let factory_power = db.get(db.id("land_factory_t1")).build_power.to_num::<f64>();
    let mass = spec.cost.round();
    let energy = (spec.cost * anchor.energy / anchor.materiel).round();
    let build_time = (spec.cost * anchor.build_seconds / anchor.materiel * factory_power).round();
    Ok(Shape { domain, movement, line_key, time_to_kill, speed, radius, turn_rate, turn_radius, health_unit, weapons, sight, mass, energy, build_time })
}

fn decimal(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if rounded.fract() == 0.0 {
        format!("{}", rounded as i64)
    } else {
        format!("\"{rounded:.1}\"")
    }
}

/// The unit's block for data/units.toml at a strength multiplier, with turret rates.
fn block(spec: &Spec, shape: &Shape, strength: f64, turrets: &[u32]) -> String {
    let mut text = String::new();
    let _ = writeln!(text, "{BEGIN_MARK}{}", spec.id);
    let _ = writeln!(text, "# Derived from data/experimentals.toml by `--balance-derive experimental {}` (src/experimentals.rs).", spec.id);
    let _ = writeln!(text, "[[unit]]");
    let _ = writeln!(text, "id = \"{}\"", spec.id);
    let _ = writeln!(text, "name = \"{}\"", spec.name);
    let _ = writeln!(text, "class = \"{}\"", if spec.role == "artillery" { "artillery" } else { "bot" });
    let _ = writeln!(text, "tier = 4");
    let _ = writeln!(text, "mass = {}", shape.mass);
    let _ = writeln!(text, "energy = {}", shape.energy);
    let _ = writeln!(text, "build_time = {}", shape.build_time);
    let _ = writeln!(text, "health = {}", (shape.health_unit * strength).round());
    let _ = writeln!(text, "speed = {}", decimal(shape.speed));
    let _ = writeln!(text, "turn_rate = {}", shape.turn_rate);
    let _ = writeln!(text, "turn_radius = {}", shape.turn_radius);
    let _ = writeln!(text, "radius = {}", shape.radius);
    if let Some(sight) = shape.sight {
        let _ = writeln!(text, "vision = {sight}");
    }
    if let Some(movement) = shape.movement {
        let _ = writeln!(text, "movement = \"{movement}\"");
    }
    let weapon = |weapon: &WeaponShape, turret: u32| {
        let reload_seconds = f64::from(weapon.reload_ticks) / sim_core::sim::blueprints::TICKS_PER_SECOND as f64;
        let damage = weapon.damage_per_second_unit * strength * reload_seconds;
        let mut fields = format!("range = {}, reload_ticks = {}", weapon.range, weapon.reload_ticks);
        if let Some(speed) = weapon.projectile_speed {
            let _ = write!(fields, ", projectile_speed = {}", decimal(speed));
        }
        let _ = write!(fields, ", damage = {}, turn_rate = {turret}", decimal(damage));
        match weapon.kind {
            "laser" => fields.push_str(", kind = \"laser\""),
            "flak" => {
                let _ = write!(fields, ", kind = \"flak\", splash_radius = {}, spread = {}", decimal(weapon.splash), decimal(weapon.spread));
            }
            "artillery" => {
                let _ = write!(fields, ", artillery = true, min_range = {}", weapon.min_range);
            }
            _ => {}
        }
        if weapon.targets != "ground" {
            let _ = write!(fields, ", targets = \"{}\"", weapon.targets);
        }
        format!("{{ {fields} }}")
    };
    // Each weapon split over its turrets, each with its share of the damage.
    let mut entries = Vec::new();
    for (job, shape_weapon) in shape.weapons.iter().enumerate() {
        let count = shape_weapon.turrets(strength);
        let mut one = WeaponShape { damage_per_second_unit: shape_weapon.damage_per_second_unit / count as f64, ..*shape_weapon };
        one.shot_cap = shape_weapon.shot_cap;
        for _ in 0..count {
            entries.push(weapon(&one, turrets.get(job).copied().unwrap_or(360)));
        }
    }
    let _ = writeln!(text, "weapon = {}", entries[0]);
    if entries.len() > 1 {
        let _ = writeln!(text, "extra_weapons = [");
        for entry in &entries[1..] {
            let _ = writeln!(text, "    {entry},");
        }
        let _ = writeln!(text, "]");
    }
    let _ = writeln!(text, "{END_MARK}{}", spec.id);
    text
}

/// The unit data with this experimental's block in it, in place of any it had.
pub fn with_block(units: &str, key: &str, block: &str) -> String {
    let begin = format!("{BEGIN_MARK}{key}\n");
    let end = format!("{END_MARK}{key}\n");
    match (units.find(&begin), units.find(&end)) {
        (Some(start), Some(stop)) if stop > start => format!("{}{}{}", &units[..start], block, &units[stop + end.len()..]),
        _ => format!("{}\n{}", units.trim_end_matches('\n').to_string() + "\n", block),
    }
}

fn database(units: &str, key: &str, block: &str) -> Result<BlueprintDb, String> {
    BlueprintDb::parse(&with_block(units, key, block))
}

/// Each weapon's turret rate by `balance::turret_swivel`, on the unit as derived.
fn turret_rates(db: &BlueprintDb, id: BlueprintId) -> Vec<u32> {
    let unit = db.get(id);
    let mut weapons: Vec<_> = unit.weapon.into_iter().collect();
    weapons.extend(unit.extra_weapons.iter().copied());
    weapons.iter().map(|weapon| balance::turret_swivel(db, unit, weapon)).collect()
}

/// Its score against an equal cost of a unit, both attack-moving, the mean over both starts.
fn score_against(db: &Arc<BlueprintDb>, ground: Ground, key: &str, against: &str) -> f64 {
    let (id, other) = (db.id(key), db.id(against));
    let count = (cost_at(db.get(id), 4) / cost_at(db.get(other), 4)).round().max(1.0) as u32;
    let side = |unit, count| Side { unit, count, tactics: Tactics::AttackMove };
    mirrored_on(db, Field::new(ground, 4), &[side(id, 1)], &[side(other, count)], 1.0).score
}

/// Works an experimental out against the unit data `units` (data/units.toml's text).
pub fn derive(units: &str, spec: &Spec) -> Result<Derivation, String> {
    let base = BlueprintDb::parse(units)?;
    base.find(&spec.answer).ok_or_else(|| format!("its answer {:?} is not a unit", spec.answer))?;
    let shape = shape(&base, spec)?;
    let ground = if shape.domain == "navy" { Ground::Water } else { Ground::Land };
    let first = database(units, &spec.id, &block(spec, &shape, 1.0, &[]))?;
    let all = turret_rates(&first, first.id(&spec.id));
    let mut turrets = Vec::new();
    let mut at_entry = 0;
    for weapon in &shape.weapons {
        turrets.push(all[at_entry]);
        at_entry += weapon.turrets(1.0);
    }
    // A strength past what a fixed-point number holds (health above 524,287) fails to parse: it
    // counts as winning outright, so the search comes back down, and is refused at the end.
    let at = |strength: f64| -> Option<Arc<BlueprintDb>> { database(units, &spec.id, &block(spec, &shape, strength, &turrets)).ok().map(Arc::new) };
    let keeps = number(&targets()["counters"]["winner_survivors"].as_array().expect("a band")[0]);
    let strength = nearest_strength(keeps, true, |strength| at(strength).map_or(1.0, |db| score_against(&db, ground, &spec.id, &shape.line_key)));
    let db = at(strength).ok_or_else(|| format!("at the strength its target needs ({strength:.2} of the price list's) its numbers pass the most the simulation holds (524,287)"))?;
    let score_against_line = score_against(&db, ground, &spec.id, &shape.line_key);
    let answer_score = -score_against(&db, ground, &spec.id, &spec.answer);
    let unit = db.get(db.id(&spec.id));
    let mut card = vec![
        ("cost".into(), format!("{}", shape.mass), "the designer's".into()),
        ("strength".into(), format!("{strength:.3} of the price list's"), format!("beats an equal cost of {} keeping {keeps} ([counters] winner_survivors)", shape.line_key)),
        ("health".into(), format!("{}", unit.health), format!("strength x sqrt(time to kill), time to kill {:.1} s ([model] T4 x role {})", shape.time_to_kill, spec.role)),
        ("speed".into(), format!("{}", unit.speed), format!("{} x {}'s", spec.speed_over_line, shape.line_key)),
        ("radius".into(), format!("{}", unit.radius), format!("{}'s x sqrt(cost / its cost)", shape.line_key)),
        ("turning".into(), format!("{} deg/s, arc {}", shape.turn_rate, shape.turn_radius), "the T3 line's circle ([constants] hull_turning), arc in its radii (hull_arc_anchor)".into()),
        ("sight".into(), format!("{}", unit.vision), "past its gun (balance::gun_sight) or its T3 line's (balance::tier_sight)".into()),
        ("energy, build time".into(), format!("{}, {}", shape.energy, shape.build_time), "the anchor's per materiel".into()),
    ];
    for (index, weapon) in shape.weapons.iter().enumerate() {
        card.push((
            format!("weapon {} ({} {})", index + 1, weapon.kind, weapon.targets),
            format!("{} turrets, reach {}, reload {} ticks, swivel {}", weapon.turrets(strength), weapon.range, weapon.reload_ticks, turrets.get(index).copied().unwrap_or(0)),
            "[model] closing share at T4 x speed x time to kill (artillery, anti-air: multiples of the T4 line's reach); the T3 line's reload (artillery its role's); turrets so no shot passes the T1 line unit's health; balance::turret_swivel".into(),
        ));
    }
    card.push(("against its answer".into(), format!("{answer_score:.2}"), format!("{} must win at equal cost (score above 0)", spec.answer)));
    Ok(Derivation { key: spec.id.clone(), block: block(spec, &shape, strength, &turrets), strength, score_against_line, answer_score, card })
}

/// The `--balance-derive experimental <key>` report: works it out, prints its card, and writes
/// its block into data/units.toml when run from the repository.
pub fn report(key: &str) {
    let file = standard();
    let Some(spec) = file.experimental.iter().find(|spec| spec.id == key) else {
        let keys: Vec<&str> = file.experimental.iter().map(|spec| spec.id.as_str()).collect();
        println!("no experimental {key:?} in data/experimentals.toml; it has {keys:?}");
        return;
    };
    let path = std::path::Path::new("data/units.toml");
    let units = std::fs::read_to_string(path).unwrap_or_else(|_| sim_core::sim::blueprints::STANDARD_DATA.to_string());
    match derive(&units, spec) {
        Err(error) => println!("{key}: {error}"),
        Ok(derivation) => {
            println!("{} ({})", spec.name, key);
            for (stat, value, rule) in &derivation.card {
                println!("  {stat:<24} {value:<36} {rule}");
            }
            println!("  against {:<15} {:.2}", "its T3 line", derivation.score_against_line);
            if derivation.answer_score <= 0.0 {
                println!("  WARNING: {} does not beat it at equal cost ({:.2}); pick another answer or change the design", spec.answer, derivation.answer_score);
            }
            if path.exists() {
                match std::fs::write(path, with_block(&units, key, &derivation.block)) {
                    Ok(()) => println!("wrote its block into data/units.toml"),
                    Err(error) => println!("could not write data/units.toml: {error}"),
                }
            } else {
                println!("\n{}", derivation.block);
            }
        }
    }
}

/// What sets each family of an experimental's stats (data/stat_sources.toml's words, for a unit
/// data/experimentals.toml derives): `Some(None)` for a family an experimental has none of, and
/// None for a unit that is not an experimental.
pub fn stat_source(key: &str, family: crate::stat_sources::Family) -> Option<Option<String>> {
    use crate::stat_sources::Family;
    let spec = specs().iter().find(|spec| spec.id == key)?;
    let gun_sight = spec.domain == "land" && spec.weapons.iter().all(|weapon| weapon.job == "surface" && weapon.kind == "gun");
    let rule = |text: &str| Some(format!("rule: {text} (experimentals::derive, from data/experimentals.toml)"));
    Some(match family {
        Family::Health | Family::Damage => rule("the strength that beats an equal cost of its domain's T3 line keeping [counters] winner_survivors, split by [model] time_to_kill_tier at T4 and its role"),
        Family::Body => rule("the ground an equal cost of its T3 line unit stands on, [price_list] line"),
        Family::Range => rule("[model] closing_share_land at T4 x its speed x its time to kill; artillery [model] artillery_over_line and anti-air [model] mobile_anti_air_over_line of the T4 line's reach; at sea, the Battleship's guns and anti-air carried from T3 to T4 by [model] closing_share_land and time_to_kill_tier, times its role"),
        Family::Speed => rule("the designer's multiple of its T3 line unit's speed, [price_list] line"),
        Family::Turning => rule("its tier's line unit's circle ([constants] hull_turning), its tightest arc in its own radii ([constants] hull_arc_anchor)"),
        Family::Timing => rule("the T3 line's reload, turrets enough that no shot passes the T1 line unit's health, shells by balance::shell_speed and balance::artillery_shell_speed (flak [shells] flak_speed, its burst and spread the Mobile Flak's), turrets by balance::turret_swivel"),
        Family::Sensors if gun_sight => rule("a little past its gun, as the land line sees (balance::gun_sight)"),
        Family::Sensors => rule("its T3 line unit's (balance::tier_sight)"),
        Family::Economy | Family::Special => None,
    })
}

fn specs() -> &'static [Spec] {
    static SPECS: std::sync::OnceLock<Vec<Spec>> = std::sync::OnceLock::new();
    SPECS.get_or_init(|| standard().experimental)
}

/// The entry data/experimentals.toml has for a unit, if it is an experimental.
pub fn spec(key: &str) -> Option<&'static Spec> {
    specs().iter().find(|spec| spec.id == key)
}

/// Whether a unit is one data/experimentals.toml derives.
pub fn is_experimental(key: &str) -> bool {
    specs().iter().any(|spec| spec.id == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At sea, an experimental's guns reach the Battleship's carried one tier on, whatever its
    /// speed, and so does its anti-air (the design owner's pick, 2026-12-05).
    #[test]
    fn a_sea_experimental_reaches_the_battleships_carried_a_tier() {
        let db = BlueprintDb::parse(sim_core::sim::blueprints::STANDARD_DATA).expect("the unit data parses");
        let battleship = db.get(db.id("t3_battleship"));
        let carry = sea_reach_carry();
        let guns = (battleship.weapon.as_ref().expect("guns").range.to_num::<f64>() * carry).round();
        let air = battleship.extra_weapons.iter().find(|weapon| weapon.targets == Targets::Air).expect("anti-air");
        let air = (air.range.to_num::<f64>() * carry).round();
        for speed_over_line in [0.5, 1.0] {
            let entry = format!(
                "id = \"sea_probe\"\nname = \"Sea Probe\"\ndomain = \"navy\"\nrole = \"line\"\ncost = 9000\nspeed_over_line = {speed_over_line}\nanswer = \"t2_torpedo_bomber\"\nweapons = [{{ job = \"surface\", kind = \"gun\", share = 0.85 }}, {{ job = \"air\", kind = \"gun\", share = 0.15 }}]"
            );
            let spec: Spec = toml::from_str(&entry).expect("the probe parses");
            let shape = shape(&db, &spec).expect("the probe shapes");
            assert_eq!(shape.weapons[0].range, guns, "guns at speed {speed_over_line}");
            assert_eq!(shape.weapons[1].range, air, "anti-air at speed {speed_over_line}");
        }
        // About 14% past the Battleship's: 2,990 to about 3,400.
        assert!((3350.0..3450.0).contains(&guns), "guns {guns}");
    }

    /// Flak at aircraft bursts and spreads as the Mobile Flak does, reaches as gun anti-air
    /// would, and its unit parses with the flak among its extra weapons.
    #[test]
    fn an_experimental_can_carry_flak() {
        let units = sim_core::sim::blueprints::STANDARD_DATA;
        let db = BlueprintDb::parse(units).expect("the unit data parses");
        let entry = |air: &str| {
            format!(
                "id = \"flak_probe\"\nname = \"Flak Probe\"\ndomain = \"navy\"\nrole = \"line\"\ncost = 9000\nspeed_over_line = 0.5\nanswer = \"t2_torpedo_bomber\"\nweapons = [{{ job = \"surface\", kind = \"gun\", share = 0.85 }}, {{ job = \"air\", kind = \"{air}\", share = 0.15 }}]"
            )
        };
        let flak: Spec = toml::from_str(&entry("flak")).expect("the probe parses");
        let gun: Spec = toml::from_str(&entry("gun")).expect("the probe parses");
        let flak_shape = shape(&db, &flak).expect("the probe shapes");
        let gun_shape = shape(&db, &gun).expect("the probe shapes");
        let mobile_flak = db.get(db.id("t2_mobile_flak")).weapon.expect("a gun");
        let weapon = flak_shape.weapons[1];
        assert_eq!(weapon.kind, "flak");
        assert_eq!(weapon.range, gun_shape.weapons[1].range);
        assert_eq!(weapon.splash, mobile_flak.splash_radius.to_num::<f64>());
        assert_eq!(weapon.spread, mobile_flak.spread.to_num::<f64>());
        let parsed = database(units, &flak.id, &block(&flak, &flak_shape, 1.0, &[])).expect("its unit parses");
        let unit = parsed.get(parsed.id(&flak.id));
        assert!(unit.extra_weapons.iter().any(|weapon| weapon.kind == sim_core::sim::blueprints::WeaponKind::Flak), "it carries flak");
    }
}

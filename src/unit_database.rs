//! The unit database: a web page listing every unit and structure with all its numbers, by
//! kind (land, air, naval, structures) and tech level. It is made from the very blueprints the
//! simulation plays with, `BlueprintDb::standard()`, parsed from `data/units.toml`, with nothing
//! copied by hand: in the browser, the game itself writes the page (`?units`, linked from the
//! landing page), from the data built into it, so the page always shows what the game plays.

use std::fmt::Write as _;

use crate::icons::Ground;
use crate::math::fp::Fp;
use crate::sim::blueprints::{Blueprint, BlueprintDb, FactoryKind, Res, Targets, UnitClass, WeaponDef, WeaponKind, TICKS_PER_SECOND};
use crate::sim::components::MoveClass;

/// The kinds of unit the page groups by, in order, with their headings and anchors.
const KINDS: [(Kind, &str, &str); 4] = [(Kind::Land, "Land", "land"), (Kind::Air, "Air", "air"), (Kind::Naval, "Naval", "naval"), (Kind::Structure, "Structures", "structures")];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Kind {
    Land,
    Air,
    Naval,
    Structure,
}

fn kind_of(unit: &Blueprint) -> Kind {
    if unit.is_structure() {
        Kind::Structure
    } else if unit.is_air() {
        Kind::Air
    } else if matches!(unit.movement, MoveClass::Naval | MoveClass::Submarine) {
        Kind::Naval
    } else {
        Kind::Land
    }
}

/// Text made safe to put in a page.
pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A name in code, `FieldRig` or `T1Power`, as words: "field rig", "T1 power".
fn words(name: &str) -> String {
    let mut out = String::new();
    for (index, letter) in name.char_indices() {
        if index > 0 && letter.is_ascii_uppercase() {
            out.push(' ');
        }
        out.push(letter);
    }
    // Lower case, but for tech levels such as "T1".
    out.split(' ').map(|word| if word.len() == 2 && word.starts_with('T') { word.to_string() } else { word.to_lowercase() }).collect::<Vec<_>>().join(" ")
}

/// A number with its thousands apart, rounded to `places` decimals, without a trailing ".0".
pub(crate) fn number(value: f64, places: usize) -> String {
    let text = format!("{value:.places$}");
    let (whole, fraction) = text.split_once('.').map_or((text.as_str(), ""), |(whole, fraction)| (whole, fraction));
    let (sign, digits) = whole.strip_prefix('-').map_or(("", whole), |digits| ("-", digits));
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    let fraction = fraction.trim_end_matches('0');
    if fraction.is_empty() { format!("{sign}{grouped}") } else { format!("{sign}{grouped}.{fraction}") }
}

fn fp(value: Fp) -> f64 {
    value.to_num::<f64>()
}

fn res(value: Res) -> f64 {
    value.to_num::<f64>()
}

const PER_SECOND: f64 = TICKS_PER_SECOND as f64;

pub(crate) fn seconds(ticks: u32) -> String {
    format!("{} s", number(f64::from(ticks) / PER_SECOND, 1))
}

/// A unit's stats beyond its weapons, as labelled values, leaving out what it does not have.
fn stats(unit: &Blueprint, db: &BlueprintDb) -> Vec<(&'static str, String)> {
    let mut rows: Vec<(&'static str, String)> = Vec::new();
    let mut add = |label: &'static str, value: String| rows.push((label, value));
    // Its tech level, cost and health head the card, so they are not repeated here.
    add("Build time", format!("{} build power × seconds", number(res(unit.build_time), 0)));
    let ground = Ground::of(unit);
    if unit.is_structure() {
        add("Built on", if ground == Ground::Ocean { "water" } else { "land" }.to_string());
        add("Footprint", format!("{0} × {0} cells", unit.footprint));
    } else {
        add("Can go", ground.name().to_string());
        // Aircraft fly, whatever they would do on the ground.
        if !unit.is_air() {
            add("Moves", words(&format!("{:?}", unit.movement)));
        }
        add("Radius", number(fp(unit.radius), 1));
    }
    if unit.speed > Fp::ZERO {
        add("Speed", format!("{} a second", number(fp(unit.speed) * PER_SECOND, 1)));
    }
    if let Some(rate) = unit.turn_rate {
        add("Turn rate", format!("{rate}° a second"));
    }
    if unit.turn_radius > 0 {
        add("Turn radius", number(f64::from(unit.turn_radius), 0));
    }
    if let Some(flight) = unit.flight {
        add("Flies at", number(fp(flight.elevation), 0));
        add("Turn rate in flight", format!("{}° a second", flight.turn_rate));
        add(
            "Flight",
            match (flight.hovers, flight.break_off > Fp::ZERO) {
                (true, _) => "hovers over its target".to_string(),
                (false, true) => format!("makes passes, breaking off {} past", number(fp(flight.break_off), 0)),
                (false, false) => "makes passes".to_string(),
            },
        );
        if flight.fuel_ticks > 0 {
            add("Fuel", seconds(flight.fuel_ticks));
        }
    }
    add("Vision", number(fp(unit.vision), 0));
    for (label, value) in [("Radar", unit.radar), ("Sonar", unit.sonar), ("Deep scan", unit.deep_scan), ("Stealth field", unit.stealth_field)] {
        if value > Fp::ZERO {
            add(label, number(fp(value), 0));
        }
    }
    if let Some(jammer) = unit.jammer {
        add("Radar jammer", format!("{} decoys within {}", jammer.decoys, number(fp(jammer.radius), 0)));
    }
    if let Some(upkeep) = unit.cloak_upkeep {
        add("Cloak", format!("{} energy a second", number(res(upkeep) * PER_SECOND, 1)));
    }
    if unit.mass_income > Res::ZERO {
        add("Makes materiel", format!("{} a second", number(res(unit.mass_income) * PER_SECOND, 2)));
    }
    if unit.energy_income > Res::ZERO {
        add("Makes energy", format!("{} a second", number(res(unit.energy_income) * PER_SECOND, 1)));
    }
    if unit.upkeep > Res::ZERO {
        add("Upkeep", format!("{} energy a second", number(res(unit.upkeep) * PER_SECOND, 1)));
    }
    if unit.mass_storage > Res::ZERO {
        add("Stores materiel", number(res(unit.mass_storage), 0));
    }
    if unit.energy_storage > Res::ZERO {
        add("Stores energy", number(res(unit.energy_storage), 0));
    }
    if unit.build_power > Fp::ZERO {
        add("Build power", number(fp(unit.build_power), 0));
    }
    if unit.build_range > Fp::ZERO {
        add("Build range", number(fp(unit.build_range), 0));
    }
    if unit.assists {
        add("Assists", "helps build what others build".to_string());
    }
    if let Some(kind) = unit.factory_kind {
        let kind = match kind {
            FactoryKind::Land => "land",
            FactoryKind::Air => "air",
            FactoryKind::Naval => "naval",
        };
        add("Factory", if unit.support { format!("{kind} support factory") } else { format!("{kind} factory") });
    }
    if let Some(next) = unit.upgrades_to {
        let next = db.get(next);
        add("Upgrades to", format!("<a href=\"#{}\">{}</a>", escape(&next.key), escape(&next.name)));
    }
    if unit.requires_deposit {
        add("Built on", "a materiel deposit".to_string());
    }
    if unit.requires_vent {
        add("Built on", "a geothermal vent".to_string());
    }
    if unit.on_water && unit.is_structure() {
        add("Built on", "the water".to_string());
    }
    if let Some(giver) = unit.adjacency_giver {
        add("Adjacency", format!("gives its neighbors the {} bonus", words(&format!("{giver:?}"))));
    }
    if let Some(shield) = unit.shield {
        let height = if shield.height < shield.radius { format!(", height {}", number(fp(shield.height), 0)) } else { String::new() };
        add("Shield", format!("{} health, radius {}{height}", number(fp(shield.health), 0), number(fp(shield.radius), 0)));
        add("Shield regeneration", format!("{} a second", number(fp(shield.regen_per_tick) * PER_SECOND, 1)));
        add("Shield recharge", format!("{} after it collapses", seconds(shield.recharge_ticks)));
        if shield.upkeep > Res::ZERO {
            add("Shield upkeep", format!("{} energy a second", number(res(shield.upkeep) * PER_SECOND, 1)));
        }
    }
    if let Some(defense) = unit.missile_defense {
        let kind = if defense.strategic { "Strategic missile defense" } else { "Tactical missile defense" };
        let mounts = if defense.mounts > 1 { format!(", from {} mounts", defense.mounts) } else { String::new() };
        add(kind, format!("range {}, every {}{mounts}", number(fp(defense.range), 0), seconds(defense.reload_ticks)));
    }
    if let Some(defense) = unit.torpedo_defense {
        add("Torpedo defense", format!("range {}, every {}", number(fp(defense.range), 0), seconds(defense.reload_ticks)));
    }
    if let Some(airfield) = unit.airfield {
        add("Airfield", format!("room for {} T1 aircraft, repairs {} a second each", airfield.slots, number(fp(airfield.repair_per_tick) * PER_SECOND, 1)));
    }
    if let Some(transport) = unit.transport {
        let [small, medium, large] = transport.slots;
        add("Carries", format!("{small} T1, {medium} T2, or {large} T3 land units"));
    }
    if unit.max_stock > 0 {
        add("Missiles stored", unit.max_stock.to_string());
    }
    if let Some(discharge) = unit.discharge {
        add("Discharge", format!("{}–{} damage within {}, needs {} energy stored", number(fp(discharge.min_damage), 0), number(fp(discharge.max_damage), 0), number(fp(discharge.splash_radius), 0), number(res(discharge.energy_required), 0)));
        add("Discharge on commanders and structures", format!("at most {} and {}", number(fp(discharge.commander_damage), 0), number(fp(discharge.structure_damage), 0)));
        add("Discharge reload", seconds(discharge.reload_ticks));
    }
    if let Some(explosion) = unit.death_explosion {
        let when = if explosion.only_while_running { ", if it was running" } else { "" };
        add("Blows up", format!("{} damage within {}{when}", number(fp(explosion.damage), 0), number(fp(explosion.radius), 0)));
    }
    if let Some(storm) = unit.death_storm {
        add("Leaves a storm", format!("{} a second within {}, for {}, roaming {} a second", number(fp(storm.damage_per_tick) * PER_SECOND, 0), number(fp(storm.radius), 0), seconds(storm.ticks), number(fp(storm.speed) * PER_SECOND, 0)));
    }
    rows
}

/// What a unit is, in a word or two, for under its name.
fn what_it_is(unit: &Blueprint) -> String {
    if unit.is_structure() {
        return format!("structure, {0} × {0}", unit.footprint);
    }
    match (unit.class, unit.movement) {
        (UnitClass::Commander, _) => "commander",
        (UnitClass::FieldRig, _) => "field rig",
        (UnitClass::Engineer, _) => "engineer",
        _ if unit.is_air() => "aircraft",
        (_, MoveClass::Submarine) => "submarine",
        (_, MoveClass::Naval) => "ship",
        (_, MoveClass::Hover) => "hovercraft",
        (_, MoveClass::Seabed) => "amphibious walker",
        _ => "land unit",
    }
    .to_string()
}

/// What a weapon does, a second, against one target.
fn damage_per_second(weapon: &WeaponDef) -> f64 {
    fp(weapon.damage) * f64::from(weapon.shots_per_reload()) * PER_SECOND / f64::from(weapon.reload_ticks.max(1))
}

/// A weapon's stats, as labelled values, leaving out what it does not have.
fn weapon_stats(weapon: &WeaponDef) -> Vec<(&'static str, String)> {
    let mut rows: Vec<(&'static str, String)> = Vec::new();
    let mut add = |label: &'static str, value: String| rows.push((label, value));
    let kind = match weapon.kind {
        WeaponKind::Shell if weapon.artillery => "artillery",
        WeaponKind::Shell if weapon.targets == Targets::Naval => "torpedoes",
        WeaponKind::Shell if weapon.homing => "homing missiles",
        WeaponKind::Shell => "shells",
        WeaponKind::TacticalMissile if weapon.automatic => "cruise missiles, on its own",
        WeaponKind::TacticalMissile => "cruise missiles, on order",
        WeaponKind::StrategicMissile => "nuclear missile, on order",
        WeaponKind::Bomb => "bombs",
        WeaponKind::Flak => "flak",
        WeaponKind::Tractor => "tractor beam",
        WeaponKind::Laser => "a laser beam",
    };
    add("Fires", kind.to_string());
    add(
        "At",
        match weapon.targets {
            Targets::Ground => "ground and naval targets",
            Targets::Air => "aircraft only",
            Targets::Both => "aircraft and ground targets",
            Targets::Naval => "ships and submarines only",
        }
        .to_string(),
    );
    match weapon.salvo {
        Some(salvo) => add(
            "Damage",
            format!("{} a shot, {} shots over {}, a volley every {}", number(fp(weapon.damage), 0), salvo.shots, seconds(salvo.ticks), seconds(weapon.reload_ticks)),
        ),
        None => add("Damage", format!("{} every {}", number(fp(weapon.damage), 0), seconds(weapon.reload_ticks))),
    }
    add("Damage a second", number(damage_per_second(weapon), 1));
    add("Range", number(fp(weapon.range), 0));
    if weapon.min_range > Fp::ZERO {
        add("Least range", number(fp(weapon.min_range), 0));
    }
    if weapon.setup_ticks > 0 {
        add("Sets up", format!("{} standing still before it fires", seconds(weapon.setup_ticks)));
    }
    if weapon.splash_radius > Fp::ZERO {
        add("Blast radius", number(fp(weapon.splash_radius), 0));
    }
    if weapon.inner_radius > Fp::ZERO {
        add("Inner blast", format!("{} more within {}", number(fp(weapon.inner_damage), 0), number(fp(weapon.inner_radius), 0)));
    }
    if weapon.kind == WeaponKind::Laser {
        add("Shot speed", "hits at once".to_string());
    } else if weapon.projectile_speed > Fp::ZERO {
        let arc = if weapon.lobbed { ", in a high arc" } else { "" };
        add("Shot speed", format!("{} a second{arc}", number(fp(weapon.projectile_speed) * PER_SECOND, 0)));
    }
    add("Turret", weapon.turn_rate.map_or_else(|| "fires any way at once".to_string(), |rate| format!("turns {rate}° a second")));
    if weapon.spread > Fp::ZERO {
        add("Scatter", format!("lands within {} of its aim", number(fp(weapon.spread), 0)));
    }
    if weapon.cruise_height > Fp::ZERO {
        add("Cruise height", number(fp(weapon.cruise_height), 0));
    }
    if weapon.energy_per_shot > Res::ZERO {
        add("Energy a shot", number(res(weapon.energy_per_shot), 0));
    }
    if weapon.stun_ticks > 0 {
        add("Stuns", format!("for {}", seconds(weapon.stun_ticks)));
    }
    if weapon.crush_ticks > 0 {
        add("Crushes", format!("what it holds, after {}", seconds(weapon.crush_ticks)));
    }
    rows
}

/// A table of labelled values. Its class, `stats` or `weapon`, is how the comparison finds it.
fn table(out: &mut String, class: &str, rows: &[(&'static str, String)]) {
    let _ = write!(out, "<table class=\"{class}\">");
    for (label, value) in rows {
        // Values are numbers and fixed words, or links made above from escaped names.
        let _ = write!(out, "<tr><th>{label}</th><td>{value}</td></tr>");
    }
    out.push_str("</table>");
}

/// Where each unit's portrait is on the portrait sheet, `assets/portraits.txt`: its tile size
/// and columns, then the units, one a line, in the sheet's order. Portraits are shown at
/// `PORTRAIT_PX` whatever the tile size, so only the columns matter here.
struct Portraits<'a> {
    columns: usize,
    keys: Vec<&'a str>,
}

impl<'a> Portraits<'a> {
    fn parse(text: &'a str) -> Self {
        let mut lines = text.lines();
        let columns = lines.next().and_then(|header| header.split_whitespace().nth(1)).and_then(|value| value.parse().ok()).unwrap_or(12_usize).max(1);
        Self { columns, keys: lines.filter(|line| !line.is_empty()).collect() }
    }

    fn rows(&self) -> usize {
        self.keys.len().div_ceil(self.columns)
    }

    fn index(&self, key: &str) -> Option<usize> {
        self.keys.iter().position(|candidate| *candidate == key)
    }
}

/// How large a portrait is shown, in CSS pixels.
const PORTRAIT_PX: usize = 72;

/// The CSS class of a backdrop, which `STYLE` paints to match the game's buttons.
fn ground_class(ground: Ground) -> &'static str {
    match ground {
        Ground::Land => "g-land",
        Ground::Coast => "g-coast",
        Ground::Air => "g-air",
        Ground::Ocean => "g-ocean",
        Ground::Deep => "g-deep",
    }
}

/// A unit's portrait from the sheet, shown `px` across, or an empty frame if it has none yet.
fn portrait(out: &mut String, unit: &Blueprint, portraits: &Portraits, px: usize) {
    match portraits.index(&unit.key) {
        Some(index) => {
            let (column, row) = (index % portraits.columns, index / portraits.columns);
            let _ = write!(
                out,
                "<span class=\"portrait\" role=\"img\" aria-label=\"{}\" style=\"background-size:{}px {}px;background-position:-{}px -{}px\"></span>",
                escape(&unit.name),
                portraits.columns * px,
                portraits.rows() * px,
                column * px,
                row * px
            );
        }
        None => out.push_str("<span class=\"portrait none\"></span>"),
    }
}

/// The kind's name in the page's filters and data, `land`, `air`, `naval` or `structure`.
const fn kind_value(kind: Kind) -> &'static str {
    match kind {
        Kind::Land => "land",
        Kind::Air => "air",
        Kind::Naval => "naval",
        Kind::Structure => "structure",
    }
}

/// The jobs a unit can be found by, with their names on the page, in the order the filters
/// list them. Each is read from what the blueprint has, never set by hand.
const ROLES: [(&str, &str); 13] = [
    ("builder", "Builder"),
    ("factory", "Factory"),
    ("economy", "Economy"),
    ("direct", "Direct fire"),
    ("artillery", "Artillery"),
    ("anti-air", "Anti-air"),
    ("anti-naval", "Anti-naval"),
    ("bomber", "Bomber"),
    ("missiles", "Missiles"),
    ("shield", "Shield"),
    ("counter", "Missile defense"),
    ("intel", "Scouting & stealth"),
    ("transport", "Transport"),
];

/// The most damage a second a unit can do and still count as a scout, if it has radar or sonar.
const SCOUT_DPS: f64 = 10.0;

/// The roles of `ROLES` a unit has.
fn roles(unit: &Blueprint) -> Vec<&'static str> {
    let weapons: Vec<&WeaponDef> = unit.weapon.iter().chain(&unit.extra_weapons).collect();
    let has = |test: &dyn Fn(&WeaponDef) -> bool| weapons.iter().any(|weapon| test(weapon));
    let missile = |weapon: &WeaponDef| matches!(weapon.kind, WeaponKind::TacticalMissile | WeaponKind::StrategicMissile);
    let dps: f64 = weapons.iter().map(|weapon| damage_per_second(weapon)).sum();
    let mut out = Vec::new();
    for (role, _) in ROLES {
        let yes = match role {
            "builder" => !unit.is_structure() && unit.build_power > Fp::ZERO && (matches!(unit.class, UnitClass::Commander | UnitClass::Engineer | UnitClass::FieldRig) || unit.assists),
            "factory" => unit.factory_kind.is_some() || (unit.is_structure() && !unit.builds.is_empty()),
            "economy" => unit.mass_income > Res::ZERO || unit.energy_income > Res::ZERO || unit.mass_storage > Res::ZERO || unit.energy_storage > Res::ZERO || unit.adjacency_giver.is_some(),
            "direct" => has(&|weapon| !weapon.artillery && !missile(weapon) && weapon.kind != WeaponKind::Bomb && matches!(weapon.targets, Targets::Ground | Targets::Both)),
            "artillery" => has(&|weapon| weapon.artillery),
            "anti-air" => has(&|weapon| matches!(weapon.targets, Targets::Air | Targets::Both)),
            "anti-naval" => has(&|weapon| weapon.targets == Targets::Naval),
            "bomber" => has(&|weapon| weapon.kind == WeaponKind::Bomb),
            "missiles" => has(&missile),
            "shield" => unit.shield.is_some(),
            "counter" => unit.missile_defense.is_some() || unit.torpedo_defense.is_some(),
            // Most fighting units carry some radar; a scout is one that has it and little else.
            "intel" => unit.deep_scan > Fp::ZERO || unit.stealth_field > Fp::ZERO || unit.jammer.is_some() || unit.cloak_upkeep.is_some() || ((unit.radar > Fp::ZERO || unit.sonar > Fp::ZERO) && dps <= SCOUT_DPS),
            "transport" => unit.transport.is_some() || unit.airfield.is_some(),
            _ => false,
        };
        if yes {
            out.push(role);
        }
    }
    out
}

fn role_name(role: &str) -> &'static str {
    ROLES.iter().find(|(value, _)| *value == role).map_or("", |(_, name)| name)
}

/// The weapons a unit has, its main one first.
fn weapons_of(unit: &Blueprint) -> Vec<&WeaponDef> {
    unit.weapon.iter().chain(&unit.extra_weapons).collect()
}

fn card(out: &mut String, unit: &Blueprint, db: &BlueprintDb, portraits: &Portraits, kind: Kind) {
    let _ = write!(out, "<article class=\"unit\" id=\"{}\" data-kind=\"{}\" data-tier=\"{}\" data-name=\"{}\">", escape(&unit.key), kind_value(kind), unit.tier, escape(&unit.name.to_lowercase()));
    out.push_str("<header>");
    let ground = Ground::of(unit);
    let _ = write!(out, "<span class=\"backdrop {}\" title=\"Can go: {}\">", ground_class(ground), ground.name());
    portrait(out, unit, portraits, PORTRAIT_PX);
    out.push_str("</span>");
    let _ = write!(out, "<div><h4>{}</h4><p class=\"sub\">T{} {}</p>", escape(&unit.name), unit.tier, what_it_is(unit));
    let tags: Vec<String> = roles(unit).iter().map(|role| format!("<span class=\"tag\">{}</span>", role_name(role))).collect();
    if !tags.is_empty() {
        let _ = write!(out, "<p class=\"tags\">{}</p>", tags.join(""));
    }
    out.push_str("</div>");
    // Picks the unit for the comparison; the script shows it, as without scripts there is none.
    let _ = write!(out, "<button type=\"button\" class=\"pick\" aria-pressed=\"false\" aria-label=\"Compare {}\" hidden>Compare</button></header>", escape(&unit.name));
    // At a glance: what it costs, how tough it is, and what it does a second.
    let weapons = weapons_of(unit);
    let dps: f64 = weapons.iter().map(|weapon| damage_per_second(weapon)).sum();
    out.push_str("<dl class=\"glance\">");
    let _ = write!(out, "<div class=\"mass\"><dt>Materiel</dt><dd>{}</dd></div>", number(res(unit.mass), 0));
    let _ = write!(out, "<div class=\"energy\"><dt>Energy</dt><dd>{}</dd></div>", number(res(unit.energy), 0));
    let _ = write!(out, "<div><dt>Health</dt><dd>{}</dd></div>", number(fp(unit.health), 0));
    if dps > 0.0 {
        let _ = write!(out, "<div><dt>Damage/s</dt><dd>{}</dd></div>", number(dps, 0));
    }
    out.push_str("</dl>");
    table(out, "stats", &stats(unit, db));
    for (index, weapon) in weapons.iter().enumerate() {
        let title = if weapons.len() == 1 { "Weapon".to_string() } else { format!("Weapon {}", index + 1) };
        let _ = write!(out, "<h5>{title}</h5>");
        table(out, "weapon", &weapon_stats(weapon));
    }
    if !unit.builds.is_empty() {
        let _ = write!(out, "<details open><summary>Builds {} kinds</summary><p class=\"builds\">", unit.builds.len());
        let links: Vec<String> = unit.builds.iter().map(|&made| db.get(made)).map(|made| format!("<a href=\"#{}\">{}</a>", escape(&made.key), escape(&made.name))).collect();
        out.push_str(&links.join(""));
        out.push_str("</p></details>");
    }
    out.push_str("</article>");
}

/// How large a portrait is in the roster, in CSS pixels.
const THUMB_PX: usize = 44;

/// The roster's sortable columns: the key the script sorts by, the heading, and a short heading
/// for narrow screens.
const COLUMNS: [(&str, &str); 7] = [("mass", "Materiel"), ("energy", "Energy"), ("health", "Health"), ("dps", "Damage/s"), ("range", "Range"), ("speed", "Speed"), ("vision", "Vision")];

/// The roster's headings where there is little room, in `COLUMNS`' order.
const SHORT_HEADINGS: [&str; 7] = ["Mat.", "En.", "HP", "DPS", "Rng", "Spd", "Sight"];

/// One unit's line in the roster: its portrait, name and what it is, its tech level, and the
/// numbers it can be sorted by, which the script reads from its `data-` values.
fn roster_row(out: &mut String, unit: &Blueprint, portraits: &Portraits, kind: Kind, order: usize) {
    let weapons = weapons_of(unit);
    let dps: f64 = weapons.iter().map(|weapon| damage_per_second(weapon)).sum();
    let range = weapons.iter().map(|weapon| fp(weapon.range)).fold(0.0, f64::max);
    let speed = fp(unit.speed) * PER_SECOND;
    let unit_roles = roles(unit);
    let what = what_it_is(unit);
    let role_names: Vec<&str> = unit_roles.iter().map(|role| role_name(role)).collect();
    // What a search looks through: the name, the key, what it is and its roles.
    let search = format!("{} {} {} t{} {} {}", unit.name, unit.key.replace('_', " "), what, unit.tier, kind_value(kind), role_names.join(" ")).to_lowercase();
    let values = [res(unit.mass), res(unit.energy), fp(unit.health), dps, range, speed, fp(unit.vision)];
    let _ = write!(out, "<li class=\"row\" data-key=\"{}\" data-kind=\"{}\" data-tier=\"{}\" data-roles=\"{}\" data-name=\"{}\" data-search=\"{}\" data-order=\"{order}\"", escape(&unit.key), kind_value(kind), unit.tier, unit_roles.join(" "), escape(&unit.name.to_lowercase()), escape(&search));
    for ((column, _), value) in COLUMNS.iter().zip(values) {
        let _ = write!(out, " data-{column}=\"{value}\"");
    }
    out.push('>');
    let ground = Ground::of(unit);
    let _ = write!(out, "<a class=\"who\" href=\"#{}\"><span class=\"backdrop thumb {}\">", escape(&unit.key), ground_class(ground));
    portrait(out, unit, portraits, THUMB_PX);
    let subtitle = if role_names.is_empty() { what } else { format!("{what} · {}", role_names.join(", ").to_lowercase()) };
    let _ = write!(out, "</span><span class=\"name\"><b>{}</b><small>{}</small></span></a>", escape(&unit.name), escape(&subtitle));
    let _ = write!(out, "<span class=\"tier t{0}\">T{0}</span>", unit.tier);
    for ((column, _), value) in COLUMNS.iter().zip(values) {
        // Nothing to show is a dash, so a column of numbers reads down cleanly.
        let shown = if value > 0.0 { number(value, 0) } else { "<i>—</i>".to_string() };
        let _ = write!(out, "<span class=\"num c-{column}\">{shown}<span class=\"bar\"></span></span>");
    }
    let _ = write!(out, "<button type=\"button\" class=\"row-pick\" aria-pressed=\"false\" title=\"Compare {0}\" aria-label=\"Compare {0}\" hidden></button></li>", escape(&unit.name));
}

/// The look the playtest scenarios page shares (`src/scenario_page.rs`).
pub(crate) const STYLE: &str = r#"
:root { color-scheme: dark; --bg: #05060a; --panel: #10131b; --panel-raised: #171b26; --line: #262c3a; --text: #c8ccd4; --text-strong: #eef0f4; --muted: #8a91a0; --accent: #3c78ff; --accent-strong: #5b8eff; }
* { box-sizing: border-box; }
body { margin: 0; background: var(--bg); color: var(--text); font: 15px/1.45 system-ui, sans-serif; }
a { color: var(--accent-strong); }
.page { max-width: 1240px; margin: 0 auto; padding: 24px 16px 64px; }
h1 { color: var(--text-strong); font-size: 28px; margin: 8px 0 4px; }
h2 { color: var(--text-strong); font-size: 22px; margin: 40px 0 8px; padding-top: 8px; border-top: 1px solid var(--line); }
h3 { color: var(--muted); font-size: 14px; text-transform: uppercase; letter-spacing: 0.08em; margin: 20px 0 10px; }
.lede { color: var(--muted); margin: 0 0 16px; max-width: 70ch; }
.bar { position: sticky; top: 0; z-index: 1; display: flex; flex-wrap: wrap; gap: 8px 16px; align-items: center; padding: 10px 0; background: var(--bg); border-bottom: 1px solid var(--line); }
.chips { display: flex; flex-wrap: wrap; gap: 6px; }
.chips button { font: inherit; font-size: 13px; color: var(--text); background: var(--panel); border: 1px solid var(--line); border-radius: 999px; padding: 4px 12px; cursor: pointer; }
.chips button[aria-pressed="true"] { background: var(--accent); border-color: var(--accent); color: #fff; }
.bar input { font: inherit; color: var(--text-strong); background: var(--panel); border: 1px solid var(--line); border-radius: 6px; padding: 5px 10px; min-width: 0; flex: 1 1 180px; max-width: 280px; }
.count { color: var(--muted); font-size: 13px; }
.grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 340px), 1fr)); gap: 12px; }
.unit { background: var(--panel); border: 1px solid var(--line); border-radius: 10px; padding: 12px; scroll-margin-top: 64px; }
.unit:target { border-color: var(--accent-strong); }
.unit header { display: flex; gap: 12px; align-items: center; }
.backdrop { flex: none; display: block; width: 72px; height: 72px; border-radius: 8px; overflow: hidden; background-color: var(--panel-raised); }
.backdrop.g-land { background: linear-gradient(#58763e, #6a5c3a); }
.backdrop.g-coast { background: linear-gradient(160deg, #b0a06a 0 50%, #46808f 50% 56%, #286894 56%); }
.backdrop.g-air { background: radial-gradient(circle at 22% 80%, #fffc 0 9px, #fff0 10px), radial-gradient(circle at 80% 26%, #fffc 0 8px, #fff0 9px), linear-gradient(#4682c8, #a8d0ec); }
.backdrop.g-ocean { background: repeating-linear-gradient(#bee4f578 0 1px, #0000 1px 18px), linear-gradient(#266ca0, #123a68); }
.backdrop.g-deep { background: repeating-linear-gradient(#78aadc3c 0 1px, #0000 1px 28px), linear-gradient(#0e284e, #040c20); }
.portrait { display: block; width: 72px; height: 72px; background-color: transparent; background-image: url("portraits.png"); background-repeat: no-repeat; }
.portrait.none { background-image: none; }
h4 { color: var(--text-strong); font-size: 17px; margin: 0; }
h5 { color: var(--muted); font-size: 12px; text-transform: uppercase; letter-spacing: 0.06em; margin: 12px 0 4px; }
.sub { color: var(--muted); margin: 2px 0 0; font-size: 13px; }
.glance { display: grid; grid-template-columns: repeat(4, 1fr); gap: 6px; margin: 12px 0 8px; }
.glance div { background: var(--panel-raised); border-radius: 6px; padding: 4px 8px; }
.glance dt { color: var(--muted); font-size: 11px; text-transform: uppercase; letter-spacing: 0.05em; }
.glance dd { margin: 0; color: var(--text-strong); font-variant-numeric: tabular-nums; font-weight: 600; }
table { width: 100%; border-collapse: collapse; font-size: 13px; }
th, td { text-align: left; vertical-align: top; padding: 3px 0; border-top: 1px solid var(--line); }
th { color: var(--muted); font-weight: normal; width: 42%; padding-right: 8px; }
td { color: var(--text); font-variant-numeric: tabular-nums; }
details { margin-top: 10px; font-size: 13px; }
summary { cursor: pointer; color: var(--muted); }
.builds { margin: 6px 0 0; }
.empty { color: var(--muted); }
.unit header > div { flex: 1; min-width: 0; }
.pick { flex: none; align-self: flex-start; font: inherit; font-size: 12px; color: var(--text); background: var(--panel-raised); border: 1px solid var(--line); border-radius: 999px; padding: 3px 10px; cursor: pointer; }
.pick::before { content: "+ "; }
.pick[aria-pressed="true"] { background: var(--accent); border-color: var(--accent); color: #fff; }
.pick[aria-pressed="true"]::before { content: "\2713  "; }
.unit.picked { border-color: var(--accent); }
body.picking .page { padding-bottom: 140px; }
.tray { position: fixed; left: 0; right: 0; bottom: 0; z-index: 2; display: flex; flex-wrap: wrap; gap: 8px 16px; align-items: center; justify-content: space-between; padding: 10px max(16px, calc((100% - 1208px) / 2)); background: var(--panel-raised); border-top: 1px solid var(--line); box-shadow: 0 -6px 18px #0008; }
.picked { display: flex; flex-wrap: wrap; gap: 6px; min-width: 0; flex: 1 1 300px; }
.picked button { font: inherit; font-size: 13px; color: var(--text-strong); background: var(--panel); border: 1px solid var(--line); border-radius: 999px; padding: 3px 6px 3px 12px; cursor: pointer; }
.picked button span { color: var(--muted); margin-left: 6px; }
.tray-actions { display: flex; gap: 8px; }
.go, .back { font: inherit; font-size: 14px; border-radius: 6px; padding: 6px 14px; cursor: pointer; }
.go { color: #fff; background: var(--accent); border: 1px solid var(--accent); font-weight: 600; }
.go:disabled { opacity: 0.5; cursor: default; }
.back { color: var(--text); background: var(--panel); border: 1px solid var(--line); }
#compare .bar h2 { margin: 0; padding: 0; border: 0; font-size: 18px; flex: 1 1 auto; }
.toggle { white-space: nowrap; font-size: 13px; color: var(--text); display: flex; gap: 6px; align-items: center; cursor: pointer; }
#compare .lede { margin-top: 12px; }
.compare-scroll { overflow-x: auto; border: 1px solid var(--line); border-radius: 10px; background: var(--panel); }
.compare-table { --label: 160px; --column: 200px; table-layout: fixed; width: max(100%, calc(var(--label) + var(--units, 2) * var(--column))); font-size: 13px; }
@media (max-width: 600px) { .compare-table { --label: 104px; --column: 150px; } .compare-table th, .compare-table td { padding: 5px 8px; } }
.compare-table th, .compare-table td { width: auto; padding: 5px 10px; }
.compare-table tbody th { position: sticky; left: 0; z-index: 1; background: var(--panel); color: var(--muted); overflow-wrap: anywhere; }
.compare-table td { overflow-wrap: anywhere; }
.compare-table thead th { border-top: 0; vertical-align: bottom; padding-top: 12px; }
.compare-table thead th:first-child { position: sticky; left: 0; z-index: 1; background: var(--panel); width: var(--label); }
.compare-table thead .head { display: flex; flex-direction: column; gap: 6px; }
.compare-table thead .head > div { display: flex; justify-content: space-between; align-items: flex-start; gap: 8px; }
.compare-table thead a { color: var(--text-strong); font-weight: 600; font-size: 15px; text-decoration: none; }
.compare-table thead a:hover { text-decoration: underline; }
.compare-table .remove { flex: none; font: inherit; font-size: 15px; line-height: 1; color: var(--muted); background: none; border: 1px solid var(--line); border-radius: 999px; padding: 1px 8px; cursor: pointer; }
.compare-table tr.section th { white-space: nowrap; position: sticky; left: 0; background: var(--panel-raised); color: var(--text-strong); font-size: 12px; text-transform: uppercase; letter-spacing: 0.06em; padding-top: 8px; }
.compare-table tr.section td { background: var(--panel-raised); }
.compare-table td.best { color: var(--text-strong); font-weight: 600; box-shadow: inset 3px 0 0 var(--accent-strong); }
.compare-table td.none { color: var(--muted); }
[hidden] { display: none !important; }
"#;

/// The unit database's look, in the landing page's colors: olive graphite with brass.
const DB_STYLE: &str = r#"
:root { color-scheme: dark; --bg: #0b0d0c; --bg-raised: #111412; --panel: #151916; --panel-raised: #1d221e; --line: #2c332d; --rim: #5f655d; --text: #c9cdc3; --text-strong: #eceee8; --muted: #9da296; --brass: #d1a54e; --brass-strong: #e6bd66; --brass-ink: #1a1408; --materiel: #84d65c; --energy: #faba46; --top: 64px; --drawer: 500px; }
* { box-sizing: border-box; }
html { scroll-padding-top: calc(var(--top) + 44px); }
body { margin: 0; background: var(--bg); color: var(--text); font: 15px/1.45 system-ui, -apple-system, "Segoe UI", sans-serif; }
a { color: var(--brass-strong); }
[hidden] { display: none !important; }
button { font: inherit; color: inherit; }
:focus-visible { outline: 2px solid var(--brass-strong); outline-offset: 2px; }
kbd { font: 11px ui-monospace, monospace; color: var(--text-strong); background: var(--panel-raised); border: 1px solid var(--line); border-bottom-width: 2px; border-radius: 4px; padding: 0 5px; }

/* The top bar. */
.top { position: sticky; top: 0; z-index: 5; height: var(--top); display: flex; align-items: center; gap: 18px; padding: 0 24px; background: color-mix(in srgb, var(--bg) 88%, transparent); backdrop-filter: blur(8px); border-bottom: 1px solid var(--line); }
.top .home { color: var(--muted); text-decoration: none; font-size: 14px; white-space: nowrap; }
.top .home:hover { color: var(--brass-strong); }
.top h1 { margin: 0; font-size: 18px; color: var(--text-strong); letter-spacing: 0.02em; white-space: nowrap; }
.top h1::before { content: ""; display: inline-block; width: 8px; height: 8px; margin-right: 10px; vertical-align: 2px; background: var(--brass); transform: rotate(45deg); }
.search { position: relative; flex: 1 1 auto; max-width: 620px; display: flex; align-items: center; }
.search input { width: 100%; font: inherit; font-size: 15px; color: var(--text-strong); background: var(--panel); border: 1px solid var(--line); border-radius: 8px; padding: 9px 40px 9px 38px; }
.search input:focus { outline: none; border-color: var(--brass); box-shadow: 0 0 0 3px color-mix(in srgb, var(--brass) 25%, transparent); }
.search input::placeholder { color: #6f756a; }
.search .glass { position: absolute; left: 13px; width: 13px; height: 13px; border: 2px solid var(--muted); border-radius: 50%; pointer-events: none; }
.search .glass::after { content: ""; position: absolute; right: -6px; bottom: -5px; width: 6px; height: 2px; background: var(--muted); transform: rotate(45deg); }
.search kbd { position: absolute; right: 10px; pointer-events: none; }
.search input:focus + kbd, .search input:not(:placeholder-shown) + kbd { display: none; }
.count { color: var(--muted); font-size: 13px; white-space: nowrap; font-variant-numeric: tabular-nums; }
.count b { color: var(--brass-strong); font-weight: 600; }
.filters-toggle { display: none; margin-left: auto; font-size: 14px; background: var(--panel); border: 1px solid var(--line); border-radius: 8px; padding: 7px 12px; cursor: pointer; }

/* The filter rail and the roster beside it. */
.layout { --n: 7; display: grid; grid-template-columns: 236px minmax(0, 1fr); gap: 0 28px; padding: 0 24px; transition: margin-right 0.18s ease; }
.rail { position: sticky; top: var(--top); align-self: start; max-height: calc(100vh - var(--top)); overflow-y: auto; padding: 18px 2px 24px 0; scrollbar-width: thin; }
.filter { border: 0; margin: 0 0 18px; padding: 0; }
.filter legend { padding: 0; margin-bottom: 8px; color: var(--muted); font-size: 11px; font-weight: 600; text-transform: uppercase; letter-spacing: 0.1em; }
.chips { display: flex; flex-wrap: wrap; gap: 6px; }
.chips button { display: inline-flex; align-items: center; gap: 7px; font-size: 13px; color: var(--text); background: var(--panel); border: 1px solid var(--line); border-radius: 6px; padding: 4px 6px 4px 10px; cursor: pointer; transition: border-color 0.1s, background 0.1s; }
.chips button:hover { border-color: var(--rim); color: var(--text-strong); }
.chips .n { min-width: 20px; text-align: center; font-size: 11px; color: var(--muted); background: var(--bg); border-radius: 4px; padding: 0 4px; font-variant-numeric: tabular-nums; }
.chips button[aria-pressed="true"] { background: var(--brass); border-color: var(--brass); color: var(--brass-ink); font-weight: 600; }
.chips button[aria-pressed="true"] .n { background: #0003; color: var(--brass-ink); }
.chips button.zero:not([aria-pressed="true"]) { opacity: 0.4; }
.clear { font-size: 13px; color: var(--brass-strong); background: none; border: 1px solid color-mix(in srgb, var(--brass) 45%, transparent); border-radius: 6px; padding: 5px 10px; cursor: pointer; }
.clear:hover { background: color-mix(in srgb, var(--brass) 12%, transparent); }
.note, .keys { color: var(--muted); font-size: 12px; line-height: 1.5; margin: 20px 0 0; }
.keys { line-height: 2; }

.main { min-width: 0; padding-bottom: 96px; }
.roster-head, .row { display: grid; grid-template-columns: minmax(200px, 2.6fr) 52px repeat(var(--n), minmax(58px, 1fr)) 40px; align-items: center; column-gap: 8px; }
.roster-head { position: sticky; top: var(--top); z-index: 3; padding: 14px 10px 8px; background: var(--bg); border-bottom: 1px solid var(--line); }
.sort { position: relative; text-align: right; font-size: 11px; font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--muted); background: none; border: 0; padding: 4px 14px 4px 0; cursor: pointer; white-space: nowrap; }
.sort.who, .sort.tier { text-align: left; }
.sort:hover { color: var(--text-strong); }
.sort::after { content: ""; position: absolute; right: 2px; top: 50%; border: 4px solid transparent; opacity: 0; }
.sort[aria-sort] { color: var(--brass-strong); }
.sort[aria-sort="descending"]::after { opacity: 1; border-top-color: currentColor; margin-top: -1px; }
.sort[aria-sort="ascending"]::after { opacity: 1; border-bottom-color: currentColor; margin-top: -6px; }
.sort.c-mass { color: color-mix(in srgb, var(--materiel) 75%, var(--muted)); }
.sort.c-energy { color: color-mix(in srgb, var(--energy) 75%, var(--muted)); }
.pick-head { font-size: 0; }
.sort .short { display: none; }
.roster { list-style: none; margin: 0; padding: 0; }
.group { display: flex; align-items: baseline; gap: 10px; padding: 22px 10px 6px; color: var(--brass); font-size: 12px; font-weight: 700; letter-spacing: 0.12em; text-transform: uppercase; }
.group span { color: var(--muted); font-weight: 400; letter-spacing: 0.04em; }
.group::after { content: ""; flex: 1; height: 1px; background: linear-gradient(90deg, var(--line), transparent); align-self: center; }
.row { position: relative; padding: 5px 10px; border-bottom: 1px solid color-mix(in srgb, var(--line) 55%, transparent); border-radius: 6px; cursor: pointer; }
.row:hover { background: var(--bg-raised); }
.row.open { background: var(--panel-raised); box-shadow: inset 3px 0 0 var(--brass); }
.row.picked .row-pick { background: var(--brass); border-color: var(--brass); }
.row.picked .row-pick::before { content: "\2713"; color: var(--brass-ink); }
.who { display: flex; align-items: center; gap: 12px; min-width: 0; text-decoration: none; color: inherit; }
.backdrop { flex: none; display: block; border-radius: 8px; overflow: hidden; background-color: var(--panel-raised); }
.backdrop.thumb { width: 44px; height: 44px; border-radius: 6px; box-shadow: inset 0 0 0 1px #fff1; }
.backdrop.g-land { background: linear-gradient(#58763e, #6a5c3a); }
.backdrop.g-coast { background: linear-gradient(160deg, #b0a06a 0 50%, #46808f 50% 56%, #286894 56%); }
.backdrop.g-air { background: radial-gradient(circle at 22% 80%, #fffc 0 9px, #fff0 10px), radial-gradient(circle at 80% 26%, #fffc 0 8px, #fff0 9px), linear-gradient(#4682c8, #a8d0ec); }
.backdrop.g-ocean { background: repeating-linear-gradient(#bee4f578 0 1px, #0000 1px 18px), linear-gradient(#266ca0, #123a68); }
.backdrop.g-deep { background: repeating-linear-gradient(#78aadc3c 0 1px, #0000 1px 28px), linear-gradient(#0e284e, #040c20); }
.portrait { display: block; width: 72px; height: 72px; background-image: url("portraits.png"); background-repeat: no-repeat; }
.thumb .portrait { width: 44px; height: 44px; }
.portrait.none { background-image: none; }
.name { display: flex; flex-direction: column; min-width: 0; }
.name b { color: var(--text-strong); font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.name small { color: var(--muted); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.row mark { background: color-mix(in srgb, var(--brass) 35%, transparent); color: var(--text-strong); border-radius: 2px; }
.tier { justify-self: start; font-size: 12px; font-weight: 700; padding: 1px 7px; border-radius: 4px; border: 1px solid currentColor; }
.sort.tier { border: 0; padding: 4px 14px 4px 0; font-size: 11px; }
.tier.t1 { color: #a9ae9f; } .tier.t2 { color: #7fb7c9; } .tier.t3 { color: var(--brass-strong); } .tier.t4 { color: #ee7d5f; }
.num { position: relative; text-align: right; font-variant-numeric: tabular-nums; font-size: 14px; color: var(--text); padding: 0 14px 4px 0; }
.roster-head .num { font-size: 11px; padding-bottom: 4px; }
.row .num i { color: #4b5048; font-style: normal; }
.num .bar { position: absolute; right: 14px; bottom: 0; height: 2px; width: calc((100% - 14px) * var(--w, 0)); background: var(--rim); border-radius: 1px; opacity: 0.55; }
.row .c-mass { color: var(--materiel); } .row .c-mass .bar { background: var(--materiel); opacity: 0.4; }
.row .c-energy { color: var(--energy); } .row .c-energy .bar { background: var(--energy); opacity: 0.4; }
.row .num.sorted { color: var(--text-strong); font-weight: 600; } .row .num.sorted .bar { background: var(--brass); opacity: 1; }
.row-pick { justify-self: end; width: 22px; height: 22px; padding: 0; display: grid; place-items: center; background: var(--panel); border: 1px solid var(--rim); border-radius: 5px; cursor: pointer; font-size: 13px; font-weight: 700; }
.row-pick::before { content: "+"; color: var(--muted); }
.row-pick:hover { border-color: var(--brass); }
.empty { padding: 48px 10px; color: var(--muted); }

/* The open card, beside the roster. */
.drawer { position: fixed; z-index: 4; top: var(--top); right: 0; bottom: 0; width: var(--drawer); display: flex; flex-direction: column; background: var(--panel); border-left: 1px solid var(--line); box-shadow: -18px 0 40px #0009; animation: slide 0.18s ease; }
@keyframes slide { from { transform: translateX(24px); opacity: 0; } }
.drawer-bar { display: flex; align-items: center; gap: 6px; padding: 10px 12px; border-bottom: 1px solid var(--line); }
.where { flex: 1; color: var(--muted); font-size: 12px; text-align: center; }
.icon { width: 32px; height: 32px; font-size: 16px; line-height: 1; background: var(--panel-raised); border: 1px solid var(--line); border-radius: 6px; cursor: pointer; }
.icon:hover { border-color: var(--brass); color: var(--brass-strong); }
.drawer-body { flex: 1; overflow-y: auto; padding: 18px 20px 120px; }
body.open .layout { margin-right: var(--drawer); }
html.js .cards { display: none; }

/* A unit's card: in the panel with scripts, in a grid without. */
.cards { grid-column: 1 / -1; display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 360px), 1fr)); gap: 12px; padding: 24px 0 64px; }
.cards .unit { background: var(--panel); border: 1px solid var(--line); border-radius: 10px; padding: 14px; }
.unit header { display: flex; gap: 14px; align-items: flex-start; }
.unit header > div { flex: 1; min-width: 0; }
.drawer .backdrop:not(.thumb) { width: 88px; height: 88px; }
.drawer .backdrop .portrait { transform: scale(1.2222); transform-origin: 0 0; }
h4 { color: var(--text-strong); font-size: 21px; margin: 2px 0 0; line-height: 1.2; }
h5 { color: var(--brass); font-size: 11px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.1em; margin: 20px 0 6px; }
.sub { color: var(--muted); margin: 2px 0 0; font-size: 13px; }
.tags { display: flex; flex-wrap: wrap; gap: 4px; margin: 8px 0 0; }
.tag { font-size: 11px; color: var(--text); background: var(--panel-raised); border: 1px solid var(--line); border-radius: 4px; padding: 0 6px; }
.glance { display: grid; grid-template-columns: repeat(4, 1fr); gap: 6px; margin: 16px 0 6px; }
.glance div { background: var(--bg-raised); border: 1px solid var(--line); border-radius: 6px; padding: 6px 9px; }
.glance dt { color: var(--muted); font-size: 10px; font-weight: 600; text-transform: uppercase; letter-spacing: 0.08em; }
.glance dd { margin: 0; color: var(--text-strong); font-size: 18px; font-variant-numeric: tabular-nums; font-weight: 600; }
.glance .mass dd { color: var(--materiel); } .glance .energy dd { color: var(--energy); }
table { width: 100%; border-collapse: collapse; font-size: 13px; }
th, td { text-align: left; vertical-align: top; padding: 4px 0; border-top: 1px solid color-mix(in srgb, var(--line) 70%, transparent); }
th { color: var(--muted); font-weight: normal; width: 40%; padding-right: 10px; }
td { color: var(--text); font-variant-numeric: tabular-nums; }
details { margin-top: 18px; font-size: 13px; }
summary { cursor: pointer; color: var(--brass); font-size: 11px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.1em; }
.builds { display: flex; flex-wrap: wrap; gap: 5px; margin: 8px 0 0; }
.builds a { text-decoration: none; color: var(--text); background: var(--bg-raised); border: 1px solid var(--line); border-radius: 5px; padding: 2px 8px; }
.builds a:hover { border-color: var(--brass); color: var(--brass-strong); }
.pick { flex: none; font-size: 13px; font-weight: 600; color: var(--text-strong); background: var(--panel-raised); border: 1px solid var(--rim); border-radius: 6px; padding: 5px 12px; cursor: pointer; }
.pick::before { content: "+ "; }
.pick[aria-pressed="true"] { background: var(--brass); border-color: var(--brass); color: var(--brass-ink); }
.pick[aria-pressed="true"]::before { content: "\2713  "; }

/* The units picked to compare. */
body.picking .main, body.picking .drawer-body { padding-bottom: 140px; }
.tray { position: fixed; left: 50%; bottom: 18px; z-index: 6; transform: translateX(-50%); width: min(980px, calc(100% - 32px)); display: flex; flex-wrap: wrap; gap: 8px 14px; align-items: center; padding: 10px 12px 10px 16px; background: var(--panel-raised); border: 1px solid color-mix(in srgb, var(--brass) 50%, var(--line)); border-radius: 12px; box-shadow: 0 12px 40px #000c; }
.tray-label { color: var(--brass); font-size: 11px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.1em; }
#picked { display: flex; flex-wrap: wrap; gap: 6px; min-width: 0; flex: 1 1 300px; }
#picked button { font-size: 13px; color: var(--text-strong); background: var(--panel); border: 1px solid var(--line); border-radius: 6px; padding: 3px 6px 3px 10px; cursor: pointer; }
#picked button span { color: var(--muted); margin-left: 6px; }
.tray-actions { display: flex; gap: 8px; }
.go, .back { font-size: 14px; border-radius: 7px; padding: 7px 14px; cursor: pointer; }
.go { color: var(--brass-ink); background: var(--brass); border: 1px solid var(--brass); font-weight: 700; }
.go:hover:not(:disabled) { background: var(--brass-strong); }
.go:disabled { opacity: 0.55; cursor: default; }
.back { color: var(--text); background: var(--panel); border: 1px solid var(--line); }

/* The comparison. */
body.comparing .search, body.comparing .count { visibility: hidden; }
#compare { max-width: 1400px; margin: 0 auto; padding: 20px 24px 64px; }
.compare-bar { display: flex; flex-wrap: wrap; gap: 10px 16px; align-items: center; }
.compare-bar h2 { margin: 0; font-size: 20px; color: var(--text-strong); flex: 1 1 auto; }
.toggle { white-space: nowrap; font-size: 13px; display: flex; gap: 6px; align-items: center; cursor: pointer; }
.toggle input { accent-color: var(--brass); }
.lede { color: var(--muted); margin: 12px 0 16px; }
.compare-scroll { overflow-x: auto; border: 1px solid var(--line); border-radius: 10px; background: var(--panel); }
.compare-table { --label: 170px; --column: 210px; table-layout: fixed; width: max(100%, calc(var(--label) + var(--units, 2) * var(--column))); font-size: 13px; }
@media (max-width: 600px) { .compare-table { --label: 104px; --column: 150px; } .compare-table th, .compare-table td { padding: 5px 8px; } }
.compare-table th, .compare-table td { width: auto; padding: 5px 10px; }
.compare-table tbody th { position: sticky; left: 0; z-index: 1; background: var(--panel); color: var(--muted); overflow-wrap: anywhere; }
.compare-table td { overflow-wrap: anywhere; }
.compare-table thead th { border-top: 0; vertical-align: bottom; padding-top: 12px; }
.compare-table thead th:first-child { position: sticky; left: 0; z-index: 1; background: var(--panel); width: var(--label); }
.compare-table thead .head { display: flex; flex-direction: column; gap: 6px; }
.compare-table thead .head .backdrop { width: 72px; height: 72px; }
.compare-table thead .head > div { display: flex; justify-content: space-between; align-items: flex-start; gap: 8px; }
.compare-table thead a { color: var(--text-strong); font-weight: 600; font-size: 15px; text-decoration: none; }
.compare-table thead a:hover { color: var(--brass-strong); }
.compare-table .remove { flex: none; font-size: 15px; line-height: 1; color: var(--muted); background: none; border: 1px solid var(--line); border-radius: 6px; padding: 1px 8px; cursor: pointer; }
.compare-table tr.section th { white-space: nowrap; position: sticky; left: 0; background: var(--panel-raised); color: var(--brass); font-size: 11px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.1em; padding-top: 8px; }
.compare-table tr.section td { background: var(--panel-raised); }
.compare-table td.best { color: var(--text-strong); font-weight: 600; box-shadow: inset 3px 0 0 var(--brass); }
.compare-table td.none { color: var(--muted); }

/* Narrower screens: fewer columns, the panel over the roster, the filters behind a button. */
@media (max-width: 1500px) { .c-vision { display: none; } .layout { --n: 6; } }
@media (max-width: 1900px) { body.open .c-vision, body.open .c-speed, body.open .c-range { display: none; } body.open .layout { --n: 4; } }
@media (max-width: 1500px) { body.open .c-energy { display: none; } body.open .layout { --n: 3; } }
@media (max-width: 1280px) { body.open .layout { margin-right: 0; --n: 4; } body.open .c-energy { display: block; } }
@media (max-width: 1100px) { .c-energy, .c-speed, body.open .c-energy { display: none; } .layout, body.open .layout { --n: 4; } }
@media (max-width: 860px) {
  :root { --top: 56px; }
  .top { gap: 10px; padding: 0 12px; }
  .top h1, .count { display: none; }
  .filters-toggle { display: block; }
  .layout { grid-template-columns: minmax(0, 1fr); padding: 0 8px; }
  .rail { display: none; position: fixed; z-index: 4; inset: var(--top) 0 auto 0; max-height: 70vh; padding: 16px; background: var(--panel); border-bottom: 1px solid var(--line); box-shadow: 0 18px 40px #000c; }
  .rail.open { display: block; }
  .c-range, body.open .c-range { display: none; }
  .layout, body.open .layout { --n: 3; }
  .roster-head, .row { grid-template-columns: minmax(0, 1fr) 34px repeat(3, 56px) 24px; column-gap: 4px; padding-left: 4px; padding-right: 4px; }
  .num { font-size: 13px; padding-right: 4px; } .num .bar { right: 4px; width: calc((100% - 4px) * var(--w, 0)); }
  .sort { padding-right: 4px; } .sort::after { display: none; } .sort .long { display: none; } .sort .short { display: inline; }
  .name small { font-size: 11px; }
  .drawer { width: 100%; }
  .drawer-body { padding: 14px 14px 120px; }
}
@media (max-width: 480px) { .backdrop.thumb { width: 36px; height: 36px; } .thumb .portrait { transform: scale(0.818); transform-origin: 0 0; } .who { gap: 8px; } .roster-head, .row { grid-template-columns: minmax(0, 1fr) 30px repeat(3, 48px) 22px; } .glance { grid-template-columns: repeat(2, 1fr); } .search kbd { display: none; } }
"#;

/// The roster: filters by domain, tech level, role and words, sorts by any number, and opens a
/// unit's card in the panel beside it, at `#<key>`; picks units to compare, and shows those
/// picked side by side, at `#compare=<key>,<key>`, read from their cards. Without scripts the
/// roster lists every unit, and their cards show in a grid below.
const SCRIPT: &str = r#"
(() => {
  document.documentElement.classList.add("js");
  const $ = (id) => document.getElementById(id);
  const units = [...document.querySelectorAll(".unit")];
  const byKey = new Map(units.map((unit) => [unit.id, unit]));
  const rows = [...document.querySelectorAll(".row")];
  const rowOf = new Map(rows.map((row) => [row.dataset.key, row]));
  const roster = $("roster");
  const cardsHome = $("cards");
  const drawer = $("drawer");
  const drawerBody = $("drawer-body");
  const search = $("search");
  const nameOf = (card) => card.querySelector("h4").textContent;
  const KINDS = { land: "Land", air: "Air", naval: "Naval", structure: "Structures" };

  // Filters: any of the chips picked in a group, and every group, and every word searched.
  const state = { kind: new Set(), tier: new Set(), role: new Set(), words: [], sort: "order", dir: 1 };
  const matches = (row, skip) => {
    if (skip !== "kind" && state.kind.size && !state.kind.has(row.dataset.kind)) return false;
    if (skip !== "tier" && state.tier.size && !state.tier.has(row.dataset.tier)) return false;
    if (skip !== "role" && state.role.size && !row.dataset.roles.split(" ").some((role) => state.role.has(role))) return false;
    return state.words.every((word) => row.dataset.search.includes(word));
  };
  let visible = rows;
  const highlight = (row) => {
    const name = row.querySelector(".name b");
    const text = name.dataset.text || (name.dataset.text = name.textContent);
    const word = state.words.find((word) => text.toLowerCase().includes(word));
    if (!word) { name.textContent = text; return; }
    const at = text.toLowerCase().indexOf(word);
    const mark = document.createElement("mark");
    mark.textContent = text.slice(at, at + word.length);
    name.replaceChildren(text.slice(0, at), mark, text.slice(at + word.length));
  };
  const apply = () => {
    visible = rows.filter((row) => matches(row));
    const key = state.sort;
    const numeric = key !== "name";
    visible.sort((a, b) => {
      if (key === "order") return a.dataset.order - b.dataset.order;
      const x = numeric ? parseFloat(a.dataset[key]) : a.dataset.name;
      const y = numeric ? parseFloat(b.dataset[key]) : b.dataset.name;
      return (x < y ? -1 : x > y ? 1 : a.dataset.order - b.dataset.order) * state.dir;
    });
    // In the first order, by domain and tech level, each group gets its heading.
    const items = [];
    let group = null;
    for (const row of visible) {
      if (key === "order") {
        const here = `${row.dataset.kind}:${row.dataset.tier}`;
        if (here !== group) {
          group = here;
          const count = visible.filter((other) => other.dataset.kind === row.dataset.kind && other.dataset.tier === row.dataset.tier).length;
          const heading = document.createElement("li");
          heading.className = "group";
          heading.setAttribute("aria-hidden", "true");
          heading.append(`${KINDS[row.dataset.kind]} · Tech ${row.dataset.tier}`);
          const n = document.createElement("span");
          n.textContent = String(count);
          heading.append(n);
          items.push(heading);
        }
      }
      items.push(row);
      highlight(row);
    }
    roster.replaceChildren(...items);
    // Bars under each number, against the largest shown, on a square-root scale so small
    // units still read beside experimentals.
    for (const button of document.querySelectorAll(".sort.num")) {
      const column = button.dataset.sort;
      const most = Math.max(0, ...visible.map((row) => parseFloat(row.dataset[column]) || 0));
      for (const row of visible) {
        const cell = row.querySelector(`.c-${column}`);
        const value = parseFloat(row.dataset[column]) || 0;
        cell.style.setProperty("--w", most > 0 ? Math.sqrt(value / most).toFixed(3) : "0");
        cell.classList.toggle("sorted", column === key);
      }
    }
    for (const button of document.querySelectorAll(".sort")) {
      if (button.dataset.sort === key) button.setAttribute("aria-sort", state.dir > 0 ? "ascending" : "descending");
      else button.removeAttribute("aria-sort");
    }
    // Each chip says how many it would show, given the other groups' picks.
    for (const fieldset of document.querySelectorAll(".filter")) {
      const filter = fieldset.dataset.filter;
      const pool = rows.filter((row) => matches(row, filter));
      for (const chip of fieldset.querySelectorAll("button")) {
        const value = chip.dataset.value;
        const n = pool.filter((row) => filter === "role" ? row.dataset.roles.split(" ").includes(value) : row.dataset[filter] === value).length;
        chip.querySelector(".n").textContent = String(n);
        chip.classList.toggle("zero", n === 0);
        chip.setAttribute("aria-pressed", String(state[filter].has(value)));
      }
    }
    const filtered = state.kind.size + state.tier.size + state.role.size + state.words.length > 0;
    $("clear").hidden = !filtered;
    $("none").hidden = visible.length > 0;
    $("count").innerHTML = filtered ? `<b>${visible.length}</b> of ${rows.length} units` : `${rows.length} units`;
    updateWhere();
  };
  for (const fieldset of document.querySelectorAll(".filter")) {
    fieldset.addEventListener("click", (event) => {
      const chip = event.target.closest("button");
      if (!chip) return;
      const set = state[fieldset.dataset.filter];
      if (set.has(chip.dataset.value)) set.delete(chip.dataset.value); else set.add(chip.dataset.value);
      apply();
    });
  }
  search.addEventListener("input", () => {
    state.words = search.value.toLowerCase().split(/\s+/).filter(Boolean);
    apply();
  });
  const clearAll = () => {
    state.kind.clear(); state.tier.clear(); state.role.clear(); state.words = [];
    search.value = "";
    apply();
  };
  $("clear").addEventListener("click", clearAll);
  $("none-clear").addEventListener("click", clearAll);
  $("roster-head").addEventListener("click", (event) => {
    const button = event.target.closest(".sort");
    if (!button) return;
    const key = button.dataset.sort;
    if (state.sort === key) {
      // Each heading goes one way, then the other, then back to the first order.
      if (state.dir === (key === "name" || key === "tier" ? 1 : -1)) state.dir = -state.dir;
      else { state.sort = "order"; state.dir = 1; }
    } else {
      state.sort = key;
      state.dir = key === "name" || key === "tier" ? 1 : -1;
    }
    apply();
  });
  const toggleFilters = $("filters-toggle");
  toggleFilters.hidden = false;
  toggleFilters.addEventListener("click", () => {
    const open = $("rail").classList.toggle("open");
    toggleFilters.setAttribute("aria-expanded", String(open));
  });

  // The panel: one unit's card at a time, moved in from where cards live.
  let openKey = null;
  const updateWhere = () => {
    if (!openKey) return;
    const index = visible.findIndex((row) => row.dataset.key === openKey);
    $("where").textContent = index >= 0 ? `${index + 1} of ${visible.length}` : "not in the list shown";
  };
  const openUnit = (key, scroll) => {
    const card = byKey.get(key);
    if (!card) return;
    if (openKey && openKey !== key) cardsHome.append(byKey.get(openKey));
    openKey = key;
    drawerBody.replaceChildren(card);
    drawerBody.scrollTop = 0;
    drawer.hidden = false;
    document.body.classList.add("open");
    for (const row of rows) row.classList.toggle("open", row.dataset.key === key);
    const row = rowOf.get(key);
    if (scroll && row && row.isConnected) {
      const box = row.getBoundingClientRect();
      if (box.top < 110 || box.bottom > innerHeight - 20) row.scrollIntoView({ block: "center" });
    }
    updateWhere();
  };
  const closeUnit = () => {
    if (openKey) cardsHome.append(byKey.get(openKey));
    for (const row of rows) row.classList.remove("open");
    const was = openKey;
    openKey = null;
    drawer.hidden = true;
    document.body.classList.remove("open");
    return was;
  };
  const show = (key) => {
    if (location.hash.slice(1) !== key) history.pushState(null, "", `#${key}`);
    openUnit(key, true);
  };
  const step = (by) => {
    if (visible.length === 0) return;
    const index = visible.findIndex((row) => row.dataset.key === openKey);
    const next = visible[index < 0 ? 0 : Math.min(visible.length - 1, Math.max(0, index + by))];
    history.replaceState(null, "", `#${next.dataset.key}`);
    openUnit(next.dataset.key, true);
  };
  roster.addEventListener("click", (event) => {
    const row = event.target.closest(".row");
    if (!row || event.target.closest(".row-pick")) return;
    event.preventDefault();
    if (openKey === row.dataset.key) { history.pushState(null, "", location.pathname + location.search); closeUnit(); }
    else show(row.dataset.key);
  });
  $("prev").addEventListener("click", () => step(-1));
  $("next").addEventListener("click", () => step(1));
  $("close").addEventListener("click", () => { history.pushState(null, "", location.pathname + location.search); closeUnit(); });
  document.addEventListener("keydown", (event) => {
    if (!$("compare").hidden) return;
    const typing = event.target === search;
    if (event.key === "/" && !typing && !event.ctrlKey && !event.metaKey) {
      event.preventDefault();
      search.focus();
      search.select();
    } else if (event.key === "Enter" && typing) {
      if (visible[0]) { show(visible[0].dataset.key); search.blur(); }
    } else if (event.key === "Escape") {
      if (typing && search.value) { search.value = ""; search.dispatchEvent(new Event("input")); }
      else if (openKey) { history.pushState(null, "", location.pathname + location.search); closeUnit(); }
      search.blur();
    } else if ((event.key === "ArrowDown" || event.key === "ArrowUp" || event.key === "j" || event.key === "k") && (!typing || event.key.startsWith("Arrow"))) {
      if (typing && !openKey && event.key === "ArrowUp") return;
      event.preventDefault();
      if (typing) search.blur();
      step(event.key === "ArrowDown" || event.key === "j" ? 1 : -1);
    }
  });

  // Picking units to compare, in the order picked.
  let picked = [];
  const list = $("list");
  const compare = $("compare");
  const tray = $("tray");
  const showPicked = () => {
    const inCompare = !compare.hidden;
    for (const unit of units) {
      const on = picked.includes(unit.id);
      unit.classList.toggle("picked", on);
      unit.querySelector(".pick").setAttribute("aria-pressed", String(on));
      const row = rowOf.get(unit.id);
      row.classList.toggle("picked", on);
      row.querySelector(".row-pick").setAttribute("aria-pressed", String(on));
    }
    const tags = $("picked");
    tags.replaceChildren(...picked.map((key) => {
      const tag = document.createElement("button");
      tag.type = "button";
      tag.dataset.key = key;
      tag.title = `Take ${nameOf(byKey.get(key))} out`;
      tag.textContent = nameOf(byKey.get(key));
      const cross = document.createElement("span");
      cross.textContent = "×";
      tag.append(cross);
      return tag;
    }));
    const go = $("compare-go");
    go.disabled = picked.length < 2;
    go.textContent = picked.length < 2 ? "Pick another to compare" : `Compare ${picked.length} units`;
    tray.hidden = inCompare || picked.length === 0;
    document.body.classList.toggle("picking", !tray.hidden);
  };
  const toggle = (key) => {
    picked = picked.includes(key) ? picked.filter((other) => other !== key) : [...picked, key];
    showPicked();
  };
  for (const unit of units) {
    const pick = unit.querySelector(".pick");
    pick.hidden = false;
    pick.addEventListener("click", () => toggle(unit.id));
  }
  for (const row of rows) {
    const pick = row.querySelector(".row-pick");
    pick.hidden = false;
    pick.addEventListener("click", () => toggle(row.dataset.key));
  }
  $("picked").addEventListener("click", (event) => {
    const tag = event.target.closest("button");
    if (tag) toggle(tag.dataset.key);
  });
  $("compare-clear").addEventListener("click", () => {
    picked = [];
    showPicked();
  });

  // What a card says: its glance numbers, its stats, and each weapon's, as label and value.
  const rowsOf = (table) => {
    const out = [];
    for (const row of table.rows) {
      const label = row.cells[0].textContent;
      const value = row.cells[1].innerHTML;
      const same = out.find((other) => other[0] === label);
      // A label a card has twice, such as "Built on", reads as one value.
      if (same) same[1] += "; " + value; else out.push([label, value]);
    }
    return out;
  };
  const read = (unit) => ({
    glance: [...unit.querySelectorAll(".glance div")].map((item) => [item.querySelector("dt").textContent, item.querySelector("dd").textContent]),
    stats: rowsOf(unit.querySelector("table.stats")),
    weapons: [...unit.querySelectorAll("table.weapon")].map(rowsOf),
  });
  // The labels of several lists, each once, keeping the order each list has them in.
  const merge = (lists) => {
    const order = [];
    for (const list of lists) {
      let at = -1;
      for (const [label] of list) {
        const found = order.indexOf(label);
        if (found === -1) order.splice(++at, 0, label); else at = found;
      }
    }
    return order;
  };
  // At a glance, the best of each is marked: the cheapest, the toughest, the hardest-hitting.
  const better = { Materiel: -1, Energy: -1, Health: 1, "Damage/s": 1 };
  const table = $("compare-table");
  const differences = $("differences");
  const render = () => {
    const cards = picked.map((key) => byKey.get(key));
    const facts = cards.map(read);
    $("compare-title").textContent = `Comparing ${cards.length} ${cards.length === 1 ? "unit" : "units"}`;
    const head = document.createElement("thead");
    const top = head.insertRow();
    top.append(document.createElement("th"));
    for (const card of cards) {
      const cell = document.createElement("th");
      cell.scope = "col";
      const box = document.createElement("div");
      box.className = "head";
      box.append(card.querySelector(".backdrop").cloneNode(true));
      const line = document.createElement("div");
      const name = document.createElement("a");
      name.href = `#${card.id}`;
      name.textContent = nameOf(card);
      const remove = document.createElement("button");
      remove.type = "button";
      remove.className = "remove";
      remove.dataset.key = card.id;
      remove.title = `Take ${nameOf(card)} out`;
      remove.textContent = "×";
      line.append(name, remove);
      const sub = document.createElement("p");
      sub.className = "sub";
      sub.textContent = card.querySelector(".sub").textContent;
      box.append(line, sub);
      cell.append(box);
      top.append(cell);
    }
    const body = document.createElement("tbody");
    const section = (title) => {
      const row = body.insertRow();
      row.className = "section";
      const label = document.createElement("th");
      label.textContent = title;
      row.append(label);
      for (const _ of cards) row.insertCell();
      return row;
    };
    const rowsFor = (title, lists) => {
      const heading = section(title);
      let any = false;
      for (const label of merge(lists)) {
        const values = lists.map((list) => (list.find((row) => row[0] === label) || [])[1]);
        const row = body.insertRow();
        const th = document.createElement("th");
        th.scope = "row";
        th.textContent = label;
        row.append(th);
        const cells = values.map((value) => {
          const cell = row.insertCell();
          if (value === undefined) {
            cell.className = "none";
            cell.textContent = "—";
          } else {
            cell.innerHTML = value;
          }
          return cell;
        });
        const direction = better[label];
        const numbers = values.map((value) => value === undefined ? NaN : parseFloat(value.replace(/,/g, "")));
        const known = numbers.filter((value) => !Number.isNaN(value));
        if (direction && known.length > 1 && new Set(known).size > 1) {
          const best = direction > 0 ? Math.max(...known) : Math.min(...known);
          numbers.forEach((value, index) => { if (value === best) cells[index].classList.add("best"); });
        }
        const same = values.every((value) => value === values[0]);
        row.hidden = differences.checked && same && cards.length > 1;
        if (!row.hidden) any = true;
      }
      heading.hidden = !any;
    };
    rowsFor("At a glance", facts.map((fact) => fact.glance));
    rowsFor("Stats", facts.map((fact) => fact.stats));
    const most = Math.max(0, ...facts.map((fact) => fact.weapons.length));
    for (let index = 0; index < most; index++) {
      rowsFor(most === 1 ? "Weapon" : `Weapon ${index + 1}`, facts.map((fact) => fact.weapons[index] || []));
    }
    // Every unit gets a column as wide as the others, and a phone scrolls them sideways.
    table.style.setProperty("--units", cards.length);
    table.replaceChildren(head, body);
  };
  table.addEventListener("click", (event) => {
    const remove = event.target.closest(".remove");
    if (!remove) return;
    picked = picked.filter((key) => key !== remove.dataset.key);
    if (picked.length === 0) {
      location.hash = "";
      return;
    }
    history.replaceState(null, "", `#compare=${picked.join(",")}`);
    render();
  });
  differences.addEventListener("change", render);

  // The roster, a unit's card and the comparison are one page, told apart by the address:
  // `#<key>` opens a card and `#compare=a,b` the comparison, so either can be linked to and
  // the back button leaves it.
  let listScroll = 0;
  const route = () => {
    const hash = decodeURIComponent(location.hash.slice(1));
    const wanted = hash.startsWith("compare=") ? hash.slice("compare=".length).split(",").filter((key) => byKey.has(key)) : null;
    if (wanted && wanted.length > 0) {
      if (compare.hidden) listScroll = window.scrollY;
      closeUnit();
      picked = [...new Set(wanted)];
      list.hidden = true;
      compare.hidden = false;
      document.body.classList.add("comparing");
      render();
      showPicked();
      window.scrollTo(0, 0);
      return;
    }
    const leaving = !compare.hidden;
    compare.hidden = true;
    list.hidden = false;
    document.body.classList.remove("comparing");
    showPicked();
    if (leaving) window.scrollTo(0, listScroll);
    if (byKey.has(hash)) {
      // A link to a unit the filters hide clears them, so its line can be shown.
      if (!visible.some((row) => row.dataset.key === hash)) clearAll();
      openUnit(hash, true);
    } else {
      closeUnit();
    }
  };
  // Links inside a card, to what it builds or upgrades to, open that card.
  drawerBody.addEventListener("click", (event) => {
    const link = event.target.closest("a[href^='#']");
    if (!link || !byKey.has(link.getAttribute("href").slice(1))) return;
    event.preventDefault();
    show(link.getAttribute("href").slice(1));
  });
  $("compare-go").addEventListener("click", () => {
    if (picked.length > 1) location.hash = `compare=${picked.join(",")}`;
  });
  $("compare-back").addEventListener("click", () => {
    location.hash = "";
  });
  window.addEventListener("hashchange", route);
  window.addEventListener("popstate", route);
  apply();
  route();
})();
"#;

/// The portrait sheet's index, built in beside the sheet it describes.
const PORTRAIT_INDEX: &str = include_str!("../assets/portraits.txt");

/// A group of filter chips, each with how many units it has.
fn chips(out: &mut String, filter: &str, label: &str, options: &[(String, String, usize)]) {
    let _ = write!(out, "<fieldset class=\"filter\" data-filter=\"{filter}\"><legend>{label}</legend><div class=\"chips\">");
    for (value, name, count) in options {
        let _ = write!(out, "<button type=\"button\" data-value=\"{value}\" aria-pressed=\"false\">{name}<span class=\"n\">{count}</span></button>");
    }
    out.push_str("</div></fieldset>\n");
}

/// The whole page, from the blueprints the game plays with.
pub fn page(db: &BlueprintDb) -> String {
    let portraits = Portraits::parse(PORTRAIT_INDEX);
    let mut units: Vec<&Blueprint> = db.iter().filter(|unit| unit.class != UnitClass::Ammo).collect();
    // By kind, then tech level, then cheapest first, so that each level reads from its basics up.
    let rank = |kind: Kind| KINDS.iter().position(|(other, _, _)| *other == kind).unwrap_or(0);
    units.sort_by(|a, b| rank(kind_of(a)).cmp(&rank(kind_of(b))).then(a.tier.cmp(&b.tier)).then_with(|| a.mass.cmp(&b.mass)).then_with(|| a.name.cmp(&b.name)));
    let tiers: Vec<u8> = {
        let mut tiers: Vec<u8> = units.iter().map(|unit| unit.tier).collect();
        tiers.sort_unstable();
        tiers.dedup();
        tiers
    };
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>Unit database</title>\n<meta name=\"description\" content=\"Every unit and structure in sim-engine, with all its numbers.\">\n");
    out.push_str("<!-- Written by the game from the blueprints it plays with (data/units.toml), by src/unit_database.rs. -->\n");
    let _ = writeln!(out, "<style>{DB_STYLE}</style>\n</head>\n<body>");
    // The top bar: the way back, the search, and how many units show.
    let _ = writeln!(
        out,
        concat!(
            "<header class=\"top\"><a class=\"home\" href=\"./\">&larr; Game</a><h1>Unit database</h1>",
            "<label class=\"search\"><span class=\"glass\" aria-hidden=\"true\"></span><input id=\"search\" type=\"search\" placeholder=\"Search: tank, anti-air, sub, T3…\" aria-label=\"Find a unit\" autocomplete=\"off\"><kbd>/</kbd></label>",
            "<span class=\"count\" id=\"count\">{} units</span>",
            "<button type=\"button\" class=\"filters-toggle\" id=\"filters-toggle\" aria-expanded=\"false\" hidden>Filters</button>",
            "</header>"
        ),
        units.len()
    );
    out.push_str("<div id=\"list\" class=\"layout\">\n<aside class=\"rail\" id=\"rail\">\n");
    let kinds: Vec<(String, String, usize)> = KINDS.iter().map(|(kind, heading, _)| (kind_value(*kind).to_string(), (*heading).to_string(), units.iter().filter(|unit| kind_of(unit) == *kind).count())).filter(|(_, _, count)| *count > 0).collect();
    chips(&mut out, "kind", "Domain", &kinds);
    let tier_chips: Vec<(String, String, usize)> = tiers.iter().map(|tier| (tier.to_string(), format!("T{tier}"), units.iter().filter(|unit| unit.tier == *tier).count())).collect();
    chips(&mut out, "tier", "Tech level", &tier_chips);
    let role_chips: Vec<(String, String, usize)> = ROLES.iter().map(|(role, name)| ((*role).to_string(), (*name).to_string(), units.iter().filter(|unit| roles(unit).contains(role)).count())).filter(|(_, _, count)| *count > 0).collect();
    chips(&mut out, "role", "Role", &role_chips);
    out.push_str("<button type=\"button\" class=\"clear\" id=\"clear\" hidden>Clear all filters</button>\n");
    let _ = writeln!(
        out,
        "<p class=\"note\">{} units and structures, written by the game from the blueprints it plays with. Distances are in world units, where a terrain cell is 20 across; build time is the build power it takes for a second, so a builder with 10 build power takes a tenth of it in seconds.</p>",
        units.len()
    );
    out.push_str("<p class=\"keys\"><kbd>/</kbd> search · <kbd>Enter</kbd> open the first · <kbd>↑</kbd><kbd>↓</kbd> step through · <kbd>Esc</kbd> close</p>\n</aside>\n");
    // The roster: every unit on a line, sortable by any number, in a list the script orders.
    out.push_str("<main class=\"main\">\n<div class=\"roster-head\" id=\"roster-head\"><button type=\"button\" class=\"sort who\" data-sort=\"name\">Unit</button><button type=\"button\" class=\"sort tier\" data-sort=\"tier\">Tier</button>");
    for ((column, heading), short) in COLUMNS.iter().zip(SHORT_HEADINGS) {
        let _ = write!(out, "<button type=\"button\" class=\"sort num c-{column}\" data-sort=\"{column}\" title=\"Sort by {}\"><span class=\"long\">{heading}</span><span class=\"short\">{short}</span></button>", heading.to_lowercase());
    }
    out.push_str("<span class=\"pick-head\" title=\"Pick units to compare\">Compare</span></div>\n<ol class=\"roster\" id=\"roster\">\n");
    for (order, unit) in units.iter().enumerate() {
        roster_row(&mut out, unit, &portraits, kind_of(unit), order);
        out.push('\n');
    }
    out.push_str("</ol>\n<div class=\"empty\" id=\"none\" hidden><p>No unit matches.</p><button type=\"button\" class=\"clear\" id=\"none-clear\">Clear the search and filters</button></div>\n</main>\n");
    // Every unit's full card. Without scripts they show here, in a grid; with them, one at a
    // time, in the panel beside the roster.
    out.push_str("<section class=\"cards\" id=\"cards\" aria-label=\"Every unit's numbers\">\n");
    for unit in &units {
        card(&mut out, unit, db, &portraits, kind_of(unit));
        out.push('\n');
    }
    out.push_str("</section>\n</div>\n");
    // The panel the open card shows in.
    out.push_str(concat!(
        "<aside class=\"drawer\" id=\"drawer\" hidden aria-label=\"Unit\"><div class=\"drawer-bar\">",
        "<button type=\"button\" class=\"icon\" id=\"prev\" title=\"Previous unit (↑)\" aria-label=\"Previous unit\">↑</button>",
        "<button type=\"button\" class=\"icon\" id=\"next\" title=\"Next unit (↓)\" aria-label=\"Next unit\">↓</button>",
        "<span class=\"where\" id=\"where\"></span>",
        "<button type=\"button\" class=\"icon\" id=\"close\" title=\"Close (Esc)\" aria-label=\"Close\">×</button></div>",
        "<div class=\"drawer-body\" id=\"drawer-body\"></div></aside>\n",
    ));
    // The comparison, which the script fills from the cards above, so it shows just what they do.
    out.push_str(concat!(
        "<section id=\"compare\" hidden>\n",
        "<div class=\"compare-bar\"><button type=\"button\" class=\"back\" id=\"compare-back\">&larr; All units</button>",
        "<h2 id=\"compare-title\">Comparing units</h2>",
        "<label class=\"toggle\"><input type=\"checkbox\" id=\"differences\"> Only what differs</label></div>\n",
        "<p class=\"lede\">Side by side, with the cheapest, toughest and hardest-hitting at a glance marked. A unit's name opens its card.</p>\n",
        "<div class=\"compare-scroll\"><table class=\"compare-table\" id=\"compare-table\"></table></div>\n",
        "</section>\n",
        // The units picked so far, while looking through the list.
        "<div class=\"tray\" id=\"tray\" hidden><span class=\"tray-label\">Compare</span><div class=\"picked\" id=\"picked\"></div>",
        "<div class=\"tray-actions\"><button type=\"button\" class=\"go\" id=\"compare-go\">Compare</button>",
        "<button type=\"button\" class=\"back\" id=\"compare-clear\">Clear</button></div></div>\n",
    ));
    let _ = writeln!(out, "<script>{SCRIPT}</script>\n</body>\n</html>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_well() {
        assert_eq!(number(1234567.0, 0), "1,234,567");
        assert_eq!(number(12.50, 1), "12.5");
        assert_eq!(number(3.0, 2), "3");
        assert_eq!(number(-1500.0, 0), "-1,500");
        assert_eq!(number(999.0, 0), "999");
    }

    #[test]
    fn code_names_read_as_words() {
        assert_eq!(words("FieldRig"), "field rig");
        assert_eq!(words("T1Power"), "T1 power");
        assert_eq!(words("Submarine"), "submarine");
    }

    /// Every unit but missiles is on the page once, under its kind and tech level, with all
    /// its weapons, and each has its portrait.
    #[test]
    fn every_unit_is_listed_once_with_its_weapons_and_portrait() {
        let db = BlueprintDb::standard();
        let html = page(&db);
        let portraits = Portraits::parse(PORTRAIT_INDEX);
        for unit in db.iter() {
            let anchor = format!("id=\"{}\"", unit.key);
            let listed = html.matches(&anchor).count();
            if unit.class == UnitClass::Ammo {
                assert_eq!(listed, 0, "{} is a missile, not a unit", unit.key);
                continue;
            }
            assert_eq!(listed, 1, "{} is listed once", unit.key);
            let start = html.find(&anchor).expect("listed");
            let card = &html[start..start + html[start..].find("</article>").expect("closed")];
            let weapons = unit.weapon.iter().count() + unit.extra_weapons.len();
            assert_eq!(card.matches("<h5>Weapon").count(), weapons, "{} shows all its weapons", unit.key);
            assert!(card.contains(&format!("data-tier=\"{}\"", unit.tier)), "{} is under its tech level", unit.key);
            // An experimental's placeholder has no portrait until its model is made.
            if !crate::experimentals::is_experimental(&unit.key) {
                assert!(portraits.index(&unit.key).is_some(), "{} has a portrait", unit.key);
                assert!(!card.contains("portrait none"), "{} shows its portrait", unit.key);
            }
            let ground = Ground::of(unit);
            assert!(card.contains(&format!("class=\"backdrop {}\"", ground_class(ground))), "{} sits on its {ground:?} backdrop", unit.key);
            assert!(card.contains(&format!("<td>{}</td>", ground.name())) || unit.is_structure(), "{} says where it can go", unit.key);
            assert_eq!(card.matches("<table class=\"weapon\">").count(), weapons, "{} marks each weapon for the comparison", unit.key);
            assert_eq!(card.matches("<table class=\"stats\">").count(), 1, "{} marks its stats for the comparison", unit.key);
            assert_eq!(card.matches("class=\"pick\"").count(), 1, "{} can be picked to compare", unit.key);
        }
        for (key, class) in [("t1_medium_tank", "g-land"), ("t1_interceptor", "g-air"), ("t1_frigate", "g-ocean"), ("t1_attack_sub", "g-deep"), ("t2_assault_hovercraft", "g-coast")] {
            let start = html.find(&format!("id=\"{key}\"")).expect("listed");
            assert!(html[start..start + 400].contains(class), "{key} is on {class}");
        }
    }

    /// The roster has every unit once, with the numbers it sorts by and the roles it filters
    /// by, and every role and tech level a chip finds has a chip.
    #[test]
    fn the_roster_lists_every_unit_with_its_roles() {
        let db = BlueprintDb::standard();
        let html = page(&db);
        for unit in db.iter().filter(|unit| unit.class != UnitClass::Ammo) {
            let marker = format!("<li class=\"row\" data-key=\"{}\"", unit.key);
            assert_eq!(html.matches(&marker).count(), 1, "{} has one line in the roster", unit.key);
            let start = html.find(&marker).expect("listed");
            let row = &html[start..start + html[start..].find("</li>").expect("closed")];
            for (column, _) in COLUMNS {
                assert!(row.contains(&format!(" data-{column}=\"")), "{} can be sorted by {column}", unit.key);
            }
            for role in roles(unit) {
                assert!(html.contains("data-filter=\"role\"") && html.contains(&format!("data-value=\"{role}\"")), "{role} has a chip");
            }
            assert!(html.contains(&format!("data-value=\"{}\"", unit.tier)), "T{} has a chip", unit.tier);
        }
        for (key, role) in [("t1_engineer", "builder"), ("t1_light_artillery", "artillery"), ("t1_bomber", "bomber"), ("t2_mobile_shield", "shield"), ("radar", "intel"), ("power_generator", "economy"), ("t1_frigate", "anti-air")] {
            assert!(roles(db.get(db.find(key).expect(key))).contains(&role), "{key} is found under {role}");
        }
        for id in ["roster", "drawer", "search", "cards", "roster-head"] {
            assert_eq!(html.matches(&format!("id=\"{id}\"")).count(), 1, "{id} is on the page once");
        }
    }

    /// The comparison has its place on the page, outside the list it hides, and its tray.
    #[test]
    fn the_page_has_a_comparison() {
        let html = page(&BlueprintDb::standard());
        let list = html.find("<div id=\"list\"").expect("the list is wrapped");
        let compare = html.find("<section id=\"compare\" hidden>").expect("the comparison is there, hidden");
        assert!(list < compare, "the comparison comes after the list");
        assert!(html[list..compare].contains("class=\"unit\""), "the cards are in the list");
        assert!(!html[compare..].contains("class=\"unit\""), "no card is in the comparison");
        for id in ["compare-table", "differences", "compare-back", "tray", "picked", "compare-go", "compare-clear"] {
            assert_eq!(html.matches(&format!("id=\"{id}\"")).count(), 1, "{id} is on the page once");
        }
    }
}

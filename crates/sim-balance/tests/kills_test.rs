//! The hits rules (data/balance_targets.toml, [kills] and [splash]): what the snipe weapons and
//! heavy artillery destroy in how many hits, how wide each splash weapon's blast is, and how far
//! the installations scatter, all checked against the unit data the game plays with.

use sim_core::sim::blueprints::{Blueprint, BlueprintDb, Targets, WeaponDef, WeaponKind};
use sim_core::sim::components::MoveClass;

const TARGETS: &str = include_str!("../../../data/balance_targets.toml");

fn targets() -> toml::Table {
    TARGETS.parse().expect("data/balance_targets.toml is valid")
}

fn number(value: &toml::Value) -> f64 {
    value.as_float().or_else(|| value.as_integer().map(|value| value as f64)).expect("a number")
}

/// What it takes to destroy a unit at its base: its health, and a shield it carries.
fn toughness(unit: &Blueprint) -> f64 {
    unit.health.to_num::<f64>() + unit.shield.map_or(0.0, |shield| shield.health.to_num::<f64>())
}

fn damage(unit: &Blueprint) -> f64 {
    unit.weapon.unwrap_or_else(|| panic!("{} has a weapon", unit.key)).damage.to_num::<f64>()
}

/// Each weapon in [kills] destroys each unit listed in exactly that many direct hits.
#[test]
fn every_kills_rule_holds_exactly() {
    let db = BlueprintDb::standard();
    let table = targets();
    let kills = table["kills"].as_table().expect("[kills]");
    let mut checked = 0;
    for (weapon, rule) in kills {
        let Some(rule) = rule.as_table() else { continue };
        let shooter = db.get(db.id(weapon));
        for (target, hits) in rule {
            let unit = db.get(db.id(target));
            let wanted = hits.as_integer().expect("a count of hits");
            let took = (toughness(unit) / damage(shooter)).ceil() as i64;
            assert_eq!(took, wanted, "{weapon} ({} a hit) destroys {target} ({} with shields) in {took} hits, not {wanted}", damage(shooter), toughness(unit));
            checked += 1;
        }
    }
    assert!(checked >= 9, "only {checked} rules");
}

/// A unit's weapon for a job, by `[secondary_kills]`: the one at the surface, at aircraft, or under
/// water that is not its first weapon and not a missile.
fn secondary(unit: &Blueprint, job: &str) -> WeaponDef {
    let fits = |weapon: &&WeaponDef| {
        let at = match weapon.targets {
            Targets::Ground | Targets::Both => "surface",
            Targets::Air => "air",
            Targets::Naval => "naval",
        };
        at == job && !matches!(weapon.kind, WeaponKind::TacticalMissile | WeaponKind::StrategicMissile)
    };
    let found: Vec<&WeaponDef> = unit.extra_weapons.iter().filter(fits).collect();
    assert_eq!(found.len(), 1, "{} has one {job} weapon past its first", unit.key);
    *found[0]
}

/// Each weapon in [secondary_kills] destroys each unit listed in exactly that many direct hits.
#[test]
fn every_secondary_kills_rule_holds_exactly() {
    let db = BlueprintDb::standard();
    let table = targets();
    let kills = table["secondary_kills"].as_table().expect("[secondary_kills]");
    let mut checked = 0;
    for (shooter, jobs) in kills {
        let shooter = db.get(db.id(shooter));
        for (job, rule) in jobs.as_table().expect("weapons by job") {
            let weapon = secondary(shooter, job);
            for (target, hits) in rule.as_table().expect("targets and hits") {
                let unit = db.get(db.id(target));
                let wanted = hits.as_integer().expect("a count of hits");
                let took = (toughness(unit) / weapon.damage.to_num::<f64>()).ceil() as i64;
                assert_eq!(took, wanted, "{}'s {job} weapon ({} a hit) destroys {target} ({}) in {took} hits, not {wanted}", shooter.key, weapon.damage, toughness(unit));
                checked += 1;
            }
        }
    }
    assert!(checked >= 6, "only {checked} rules");
}

/// The T3 Artillery Installation destroys every T3 land unit with a direct hit, the Field Rig
/// aside; and the installations scatter as far as their rules say.
#[test]
fn the_installations_hit_as_designed() {
    let db = BlueprintDb::standard();
    let table = targets();
    let kills = table["kills"].as_table().expect("[kills]");
    assert_eq!(kills["t3_artillery_kills_every_t3_land_unit"].as_bool(), Some(true));
    let shell = damage(db.get(db.id("t3_artillery")));
    let land: Vec<&Blueprint> = db
        .iter()
        .filter(|unit| unit.tier == 3 && !unit.is_structure() && !unit.is_air() && unit.key != "field_rig")
        .filter(|unit| matches!(unit.movement, MoveClass::Land | MoveClass::Hover | MoveClass::Seabed))
        .collect();
    assert!(land.iter().any(|unit| unit.key == "t3_siege_walker"), "the siege walker is a T3 land unit");
    for unit in land {
        assert!(toughness(unit) <= shell, "a T3 artillery shell of {shell} does not destroy {} ({})", unit.key, toughness(unit));
    }
    // The design owner's targets (2026-12-06): an unupgraded commander in exactly this many
    // direct hits, and a blast this many times the Strategic Bomber's bomb's.
    let hits = kills["t3_artillery_hits_on_commander"].as_integer().expect("a count") as f64;
    let commander = toughness(db.get(db.id("command_rig")));
    assert!(shell * hits >= commander && shell * (hits - 1.0) < commander, "a shell of {shell} against a commander of {commander}: not {hits} hits");
    let splash = |key: &str| db.get(db.id(key)).weapon.expect("a weapon").splash_radius.to_num::<f64>();
    let over = splash("t3_artillery") / splash("t3_strategic_bomber");
    assert!((over - number(&kills["t3_artillery_blast_over_strategic_bomb"])).abs() < 0.03, "its blast is {over:.3} times the bomb's");
    for key in ["t3_artillery", "t2_artillery"] {
        let range = table["kills"][format!("{key}_spread")].as_array().expect("a spread range");
        let spread = db.get(db.id(key)).weapon.expect("artillery has a gun").spread.to_num::<f64>();
        assert!((number(&range[0])..=number(&range[1])).contains(&spread), "{key} scatters {spread}");
    }
}

/// Which weapons splash and how far, by [splash] (the design owner, 2026-12-02): every tactical
/// missile a tank's size, anti-air only where kept, no torpedo, each other weapon by its unit's size, and
/// none where none is named. A strategic missile's rings are [inherited]'s.
#[test]
fn every_blast_is_the_design_owners_size() {
    use sim_core::sim::blueprints::{Targets, WeaponKind};
    let db = BlueprintDb::standard();
    let missile = sim_balance::balance::tactical_missile_splash();
    let mut splashing = 0;
    for unit in db.iter() {
        for weapon in unit.weapon.iter().chain(&unit.extra_weapons) {
            let wanted = match weapon.kind {
                WeaponKind::StrategicMissile => continue,
                WeaponKind::TacticalMissile => missile,
                _ if weapon.targets == Targets::Air => sim_balance::balance::anti_air_splash(&unit.key),
                // Torpedoes strike one hull.
                _ if weapon.targets == Targets::Naval => 0.0,
                _ => sim_balance::balance::splash_size(&unit.key),
            };
            assert_eq!(weapon.splash_radius.to_num::<f64>(), wanted, "{}'s blast", unit.key);
            splashing += usize::from(wanted > 0.0);
        }
    }
    assert!(splashing >= 15, "only {splashing} weapons splash");
}

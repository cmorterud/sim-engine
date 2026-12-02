//! What sets each stat (data/stat_sources.toml, 2026-11-28): every family of every unit names its
//! rule, its anchor, or why it is not derived yet; every citation resolves; the rules the table
//! claims that no other test checks are checked here; and what is still to derive can only fall.

use sim_engine::math::fp::Fp;
use sim_engine::balance::{damage_per_second, gun_sight, tier_sight, model_time_to_kill, t1_land_roles, t2_land_roles, t3_land_roles, shell_speed, turret_swivel, Anchor, Role};
use sim_engine::sim::blueprints::{Blueprint, BlueprintDb, Targets, WeaponDef, WeaponKind};
use sim_engine::stat_sources::{cited_code, cited_targets, derived, stat_source, Family, Kind, Reason, SOURCES};

const TARGETS: &str = include_str!("../data/balance_targets.toml");
const BALANCE: &str = include_str!("../src/balance.rs");
const PRICE_LIST: &str = include_str!("../src/price_list.rs");

/// Unit families not derived yet. A pass that derives some lowers this; nothing raises it.
const NOT_DERIVED_YET: usize = 190;

fn targets() -> toml::Table {
    TARGETS.parse().expect("data/balance_targets.toml is valid")
}

fn sources() -> toml::Table {
    SOURCES.parse().expect("data/stat_sources.toml is valid")
}

fn number(value: &toml::Value) -> f64 {
    value.as_float().or_else(|| value.as_integer().map(|value| value as f64)).expect("a number")
}

fn model(key: &str) -> f64 {
    number(&targets()["model"][key])
}

fn model_list(key: &str, tier: u8) -> f64 {
    number(&targets()["model"][key].as_array().unwrap_or_else(|| panic!("[model] {key} is a list"))[usize::from(tier) - 1])
}

#[test]
fn every_family_a_unit_has_names_what_sets_it() {
    let db = BlueprintDb::standard();
    let table = sources();
    let units = table["units"].as_table().expect("[units]");
    for unit in db.iter() {
        for family in Family::ALL {
            let source = stat_source(&unit.key, family);
            assert_eq!(source.is_some(), family.applies(unit), "{}'s {} {}", unit.key, family.key(), if family.applies(unit) { "is not named" } else { "is named, but it has none" });
        }
        if let Some(named) = units.get(&unit.key).and_then(toml::Value::as_table) {
            for key in named.keys() {
                assert!(Family::ALL.iter().any(|family| family.key() == key), "{} names a family {key} that does not exist", unit.key);
            }
        }
    }
    for key in units.keys() {
        assert!(db.find(key).is_some(), "data/stat_sources.toml names {key}, which is not a unit");
    }
}

#[test]
fn every_source_says_how_it_is_set_and_cites_what_sets_it() {
    let db = BlueprintDb::standard();
    for unit in db.iter() {
        for family in Family::ALL.into_iter().filter(|family| family.applies(unit)) {
            let source = stat_source(&unit.key, family).expect("named");
            let what = format!("{}'s {}: {source}", unit.key, family.key());
            let kind = Kind::of(&source).unwrap_or_else(|| panic!("{what} starts with none of rule, anchor, or not derived yet"));
            if kind == Kind::NotDerived {
                assert!(Reason::of(&source).is_some(), "{what} does not say why: held, the inspiration's, kept, today's value written down, or an identity knob");
            } else {
                assert!(!cited_targets(&source).is_empty() || !cited_code(&source).is_empty(), "{what} cites no target and no code");
            }
        }
    }
}

/// A `[section] key` in the targets, with a dotted section or key reaching into a table.
fn resolves(targets: &toml::Table, section: &str, key: &str) -> bool {
    let mut value = toml::Value::Table(targets.clone());
    for part in section.split('.').chain(key.split('.').filter(|part| !part.is_empty())) {
        match value.get(part) {
            Some(next) => value = next.clone(),
            None => return false,
        }
    }
    true
}

#[test]
fn every_citation_resolves() {
    let db = BlueprintDb::standard();
    let targets = targets();
    for unit in db.iter() {
        for family in Family::ALL.into_iter().filter(|family| family.applies(unit)) {
            let source = stat_source(&unit.key, family).expect("named");
            for (section, key) in cited_targets(&source) {
                assert!(resolves(&targets, &section, &key), "{}'s {} cites [{section}] {key}, which data/balance_targets.toml does not have", unit.key, family.key());
            }
            for (module, function) in cited_code(&source) {
                let code = match module.as_str() {
                    "balance" => BALANCE,
                    "price_list" => PRICE_LIST,
                    other => panic!("{}'s {} cites {other}::{function}: only balance and price_list are cited", unit.key, family.key()),
                };
                assert!(code.contains(&format!("fn {function}(")), "{}'s {} cites {module}::{function}, which does not exist", unit.key, family.key());
            }
        }
    }
}

#[test]
fn what_is_not_derived_yet_only_falls() {
    let db = BlueprintDb::standard();
    let left = db.iter().map(|unit| Family::ALL.into_iter().filter(|&family| family.applies(unit) && !derived(&unit.key, family)).count()).sum::<usize>();
    assert!(left <= NOT_DERIVED_YET, "{left} unit families are not derived yet, more than {NOT_DERIVED_YET}: a rule was lost");
    assert_eq!(left, NOT_DERIVED_YET, "{left} unit families are not derived yet: lower NOT_DERIVED_YET to it");
}

fn weapons(unit: &Blueprint) -> impl Iterator<Item = &WeaponDef> {
    unit.weapon.iter().chain(&unit.extra_weapons)
}

fn unit<'a>(db: &'a BlueprintDb, key: &str) -> &'a Blueprint {
    db.get(db.id(key))
}

fn range(db: &BlueprintDb, key: &str) -> f64 {
    unit(db, key).weapon.unwrap_or_else(|| panic!("{key} has a weapon")).range.to_num::<f64>()
}

/// Within this share, the rounding a stat is written to.
fn assert_near(what: &str, actual: f64, rule: f64, share: f64) {
    assert!((actual / rule - 1.0).abs() <= share, "{what} is {actual}, and its rule gives {rule:.2}");
}

/// Whether the table says this template sets this family of this unit.
fn set_by(key: &str, family: Family, template: &str) -> bool {
    stat_source(key, family).is_some_and(|source| Kind::of(&source) == Some(Kind::Rule) && source.contains(&format!("balance::{template}")))
}

/// The land role templates (balance::t1_land_roles and on) set what the table says they do: each
/// unit has its role's numbers, its strength whatever its duel target solved.
#[test]
fn each_land_template_sets_what_the_table_says() {
    let db = BlueprintDb::standard();
    let anchor = Anchor::from_targets();
    let templates: [(&str, Vec<Role>); 3] = [("t1_land_roles", t1_land_roles()), ("t2_land_roles", t2_land_roles()), ("t3_land_roles", t3_land_roles())];
    for (template, roles) in templates {
        for role in roles {
            let key = role.unit;
            let actual = unit(&db, key);
            let gun = actual.weapon.unwrap_or_else(|| panic!("{key} has a gun"));
            let strength = (actual.health.to_num::<f64>() * damage_per_second(&gun)).sqrt() / (anchor.efficiency() * role.cost);
            let applied = sim_engine::balance::apply(&db, &anchor, &role, strength);
            let wanted = unit(&applied, key);
            let wanted_gun = wanted.weapon.expect("a gun");
            let set = |family: Family| set_by(key, family, template);
            if set(Family::Health) || set(Family::Damage) {
                // Within half a point of health and a twentieth of a point of damage, as each is
                // rounded, or half a percent.
                let health = actual.health.to_num::<f64>();
                let rounding = (0.5 / health + 0.05 / gun.damage.to_num::<f64>()).max(0.005);
                assert_near(&format!("{key}'s time to kill"), health / damage_per_second(&gun), anchor.time_to_kill() * role.time_to_kill, rounding);
            }
            if set(Family::Body) {
                assert_eq!(actual.radius, wanted.radius, "{key}'s radius");
            }
            if set(Family::Range) {
                assert_eq!((gun.range, gun.min_range), (wanted_gun.range, wanted_gun.min_range), "{key}'s reach and least range");
            }
            if set(Family::Speed) {
                assert_eq!(actual.speed, wanted.speed, "{key}'s speed");
            }
            if set(Family::Sensors) {
                assert_eq!(actual.vision, wanted.vision, "{key}'s vision");
            }
            // The template's timing, which the table counts with the turret it does not set.
            let timing = stat_source(key, Family::Timing).unwrap_or_default();
            if timing.contains(&format!("balance::{template}")) {
                assert_eq!(gun.reload_ticks, wanted_gun.reload_ticks, "{key}'s reload");
                assert_eq!(gun.splash_radius, wanted_gun.splash_radius, "{key}'s blast");
                assert_eq!(gun.spread, wanted_gun.spread, "{key}'s spread");
                assert_eq!(gun.projectile_speed, wanted_gun.projectile_speed, "{key}'s shell speed");
            }
        }
    }
}

/// The time to kill a role at a tier, in a domain: the template role's factor over its tier's
/// line, on the [model] base.
fn role_time_to_kill(roles: &[Role], name: &str) -> f64 {
    let line = roles.iter().find(|role| role.role == "line").expect("a line role").time_to_kill;
    roles.iter().find(|role| role.role == name).unwrap_or_else(|| panic!("a {name} role")).time_to_kill / line
}

/// The [model] rules the table claims that no other test checks: main guns' reach (the defense
/// window, the navy line, the brawler, the battleship over T2 artillery), the navy's times to kill
/// and speeds, and the battlecruiser's targets.
#[test]
fn the_model_rules_the_table_claims_hold() {
    let db = BlueprintDb::standard();
    let reach_within = 0.01;

    // The defense window: artillery reaches its multiple of its tier's line, and a point defense
    // the artillery's over point_defense_under_artillery.
    let artillery = [("t1_light_artillery", "t1_medium_tank", 1), ("t2_mobile_missile_launcher", "t2_heavy_tank", 2), ("t3_mobile_artillery", "t3_heavy_walker", 3)];
    for (key, line, tier) in artillery {
        assert_near(&format!("{key}'s reach"), range(&db, key), model_list("artillery_over_line", tier) * range(&db, line), reach_within);
    }
    let under = model("point_defense_under_artillery");
    for (key, over) in [("t1_point_defense", "t1_light_artillery"), ("t2_point_defense", "t2_mobile_missile_launcher"), ("t3_heavy_point_defense", "t3_mobile_artillery")] {
        assert_near(&format!("{key}'s reach"), range(&db, key), range(&db, over) / under, reach_within);
    }

    // The navy: reach is the closing share of its speed over its time to kill.
    let speed = |key: &str| unit(&db, key).speed.to_num::<f64>() * 10.0;
    let navy_share = |tier: u8| model_list("closing_share_land", tier) * model("closing_share_navy_over_land");
    let brawler = number(&targets()["model"]["closing_share_role"]["brawler"]);
    assert_near("The frigate's reach", range(&db, "t1_frigate"), brawler * speed("t1_frigate") * model_time_to_kill(1, "navy"), reach_within);
    assert_near("The destroyer's reach", range(&db, "t2_destroyer"), navy_share(2) * speed("t2_destroyer") * model_time_to_kill(2, "navy"), reach_within);
    assert_near("The battlecruiser's reach", range(&db, "t3_battlecruiser"), navy_share(3) * speed("t3_battlecruiser") * model_time_to_kill(3, "navy"), reach_within);
    let over_artillery = targets()["domains"]["cells"]["battleship_over_t2_artillery_reach"].as_array().expect("a band").iter().map(number).collect::<Vec<_>>();
    let battleship_over = range(&db, "t3_battleship") / range(&db, "t2_artillery");
    assert!(battleship_over >= over_artillery[0] && battleship_over <= over_artillery[1], "The battleship reaches {battleship_over:.3} times T2 artillery's");

    // Times to kill, health over the damage a second of the guns the role is measured on.
    let guns = |key: &str, pick: &dyn Fn(&WeaponDef) -> bool| -> f64 { weapons(unit(&db, key)).filter(|weapon| pick(weapon)).map(damage_per_second).sum() };
    let at_surface = |weapon: &WeaponDef| weapon.targets == Targets::Ground && weapon.kind != WeaponKind::TacticalMissile;
    let health = |key: &str| unit(&db, key).health.to_num::<f64>();
    let sub_hunter = number(&targets()["model"]["role_time_to_kill"]["sub_hunter"]);
    let heavy = role_time_to_kill(&t3_land_roles(), "heavy");
    assert_near("The frigate's time to kill", health("t1_frigate") / guns("t1_frigate", &at_surface), model_time_to_kill(1, "navy"), 0.01);
    assert_near("The destroyer's time to kill", health("t2_destroyer") / guns("t2_destroyer", &at_surface), model_time_to_kill(2, "navy"), 0.01);
    assert_near("The Torpedo Boat's time to kill", health("t2_torpedo_boat") / guns("t2_torpedo_boat", &|weapon| weapon.targets == Targets::Naval), model_time_to_kill(2, "navy") * sub_hunter, 0.01);
    assert_near("The battleship's time to kill", health("t3_battleship") / guns("t3_battleship", &at_surface), model_time_to_kill(3, "navy") * heavy, 0.01);

    // Speeds: the navy's base at the T2 line's share and the T3 heavy role's, rounded to a tenth
    // a tick, and the battlecruiser half again the battleship's.
    let share = |roles: &[Role], name: &str| roles.iter().find(|role| role.role == name).unwrap_or_else(|| panic!("a {name} role")).speed;
    let navy = model("speed_navy");
    assert_near("The destroyer's speed", speed("t2_destroyer"), navy * share(&t2_land_roles(), "line"), 0.01);
    assert_near("The battleship's speed", speed("t3_battleship"), navy * share(&t3_land_roles(), "heavy"), 0.01);
    assert_near("The battlecruiser's speed", speed("t3_battlecruiser"), model("battlecruiser_speed_over_battleship") * speed("t3_battleship"), 0.005);

    // Every other ship and land unit with a role (Pass 5, 2026-11-28) moves at the share of the
    // role it plays, on its domain's base, rounded to a tenth a tick. T3 has no artillery role,
    // so its artillery takes T2's.
    let land = number(&targets()["anchor"]["speed"]) * 10.0;
    let (t1, t2) = (t1_land_roles(), t2_land_roles());
    let by_role = [
        ("t1_frigate", navy, share(&t1, "line")),
        ("t1_attack_sub", navy, share(&t1, "line")),
        ("t2_torpedo_boat", navy, share(&t2, "assault")),
        ("t2_escort_corvette", navy, share(&t2, "line")),
        ("t2_cruiser", navy, share(&t2, "artillery")),
        ("t3_missile_sub", navy, share(&t2, "artillery")),
        ("t1_mobile_aa", land, share(&t1, "line")),
        ("t2_mobile_flak", land, share(&t2, "line")),
        ("t2_mobile_shield", land, share(&t2, "line")),
        ("t2_combat_engineer", land, share(&t2, "line")),
        ("t3_mobile_artillery", land, share(&t2, "artillery")),
    ];
    for (key, base, multiple) in by_role {
        let wanted = (base * multiple).round();
        assert!((speed(key) - wanted).abs() < 0.01, "{key} moves at {}, its role's share of its domain's base is {wanted}", speed(key));
        assert!(derived(key, Family::Speed), "{key}'s speed cites its rule");
    }

    // Aircraft move by role on the bombers' tiers (Pass 5, 2026-11-28): strike aircraft at
    // air_speed's thirds by tier, fighters 1.3 times their tier's strike speed, scouts that again
    // over their tier's fighter, the Gunship at the T2 line's share of it, transports at it. The
    // Heavy Gunship keeps today's speed.
    let air = &targets()["air"];
    let thirds: Vec<f64> = air["strike_speed_thirds"].as_array().expect("thirds by tier").iter().map(number).collect();
    let strike = |tier: usize| number(&targets()["price_list"]["air_speed"]) * thirds[tier - 1] / 3.0;
    let over = number(&targets()["air"]["t3_fighter"]["speed_over_strategic_bomber"]);
    let tenth = |value: f64| (value * 10.0).round() / 10.0;
    let gunship = |key: &str, roles: &[Role]| share(roles, air["gunship_roles"][key].as_str().expect("a gunship's role"));
    let by_air_role = [
        ("t1_bomber", strike(1)),
        ("t2_fighter_bomber", strike(2)),
        ("t2_torpedo_bomber", strike(2)),
        ("t3_strategic_bomber", strike(3)),
        ("t1_interceptor", over * strike(1)),
        ("t1_air_scout", over * tenth(over * strike(1))),
        ("t3_spy_plane", over * tenth(over * strike(3))),
        ("t2_gunship", strike(2) * gunship("t2_gunship", &t2)),
        ("t1_light_transport", strike(1)),
        ("t2_transport", strike(2)),
        ("t3_heavy_transport", strike(3)),
    ];
    for (key, wanted) in by_air_role {
        let wanted = tenth(wanted) * 10.0;
        assert!((speed(key) - wanted).abs() < 0.01, "{key} flies at {}, its role's speed is {wanted}", speed(key));
        assert!(derived(key, Family::Speed), "{key}'s speed cites its rule");
    }

    // Each laser at least twice a battleship turret's damage a second, and no more than the
    // least whole hit that is.
    let turret = damage_per_second(&unit(&db, "t3_battleship").weapon.expect("turrets"));
    for laser in weapons(unit(&db, "t3_battlecruiser")).filter(|weapon| weapon.kind == WeaponKind::Laser) {
        assert!(damage_per_second(laser) >= model("battlecruiser_laser_over_turret_min") * turret, "a laser does {:.0} a second, a turret {turret:.0}", damage_per_second(laser));
        let least = (model("battlecruiser_laser_over_turret_min") * turret * f64::from(laser.reload_ticks) / 10.0).ceil();
        assert_eq!(laser.damage.to_num::<f64>(), least, "a laser hits for the least whole damage that is twice a turret's");
    }

    // The Torpedo Boat's decoys three times as often as the destroyer's.
    let decoys = |key: &str| f64::from(unit(&db, key).torpedo_defense.unwrap_or_else(|| panic!("{key} has decoys")).reload_ticks);
    assert_near("The Torpedo Boat's decoys", decoys("t2_destroyer") / decoys("t2_torpedo_boat"), 3.0, 0.02);
}

/// Every turret turns at the rule's rate (balance::turret_swivel): a gun at the ground at the
/// least that stays laid on anything it shoots at, and a gun at aircraft at the [turrets] anchor,
/// which is at least that.
#[test]
fn every_turret_swivels_by_the_rule() {
    use sim_engine::balance::{target_number, turret_follow};
    let db = BlueprintDb::standard();
    let anchor = target_number("turrets", "anti_air_degrees_a_second") as u32;
    let mut turrets = 0;
    for unit in db.iter().filter(|unit| unit.flight.is_none()) {
        for weapon in weapons(unit) {
            if let Some(rate) = weapon.turn_rate {
                assert_eq!(rate, turret_swivel(&db, unit, weapon), "{}'s turret turns {rate} degrees a second", unit.key);
                assert!(rate >= turret_follow(&db, unit, weapon), "{}'s turret turns {rate} degrees a second, short of following what it shoots at", unit.key);
                if weapon.targets == Targets::Air {
                    assert_eq!(rate, anchor, "{}'s anti-air", unit.key);
                }
                turrets += 1;
            }
        }
    }
    assert!(turrets >= 37, "only {turrets} turrets");
}

/// Pass 2's shell rule (balance::shell_speed): a direct-fire gun at the ground reaches its full
/// range in the anchor's flight time; ships' guns, torpedoes, fighters' guns, anti-air and flak
/// fly at their families' speeds.
#[test]
fn every_shell_flies_by_its_familys_rule() {
    let db = BlueprintDb::standard();
    let (mut ground, mut anti_air) = (0, 0);
    for unit in db.iter() {
        for weapon in weapons(unit) {
            let Some(speed) = shell_speed(unit, weapon) else { continue };
            assert_eq!(weapon.projectile_speed.to_num::<f64>(), speed, "{}'s shell flies by its family's rule", unit.key);
            match weapon.targets {
                Targets::Air => anti_air += 1,
                Targets::Naval => {}
                _ => ground += 1,
            }
        }
    }
    assert!(ground >= 15 && anti_air >= 12, "only {ground} guns at the ground and {anti_air} at aircraft");
}

/// Pass 3's sight rule (balance::gun_sight): a mobile land unit whose guns all fire straight at
/// the ground, and an aircraft armed only with guns, see their longest gun's reach times the land
/// line's sight over range, which sits inside `[ratios] sight_over_range_line`. Every unit whose
/// sensors cite the rule is one it covers.
#[test]
fn every_gun_unit_sees_a_little_past_its_longest_gun() {
    let db = BlueprintDb::standard();
    let line = t1_land_roles().into_iter().find(|role| role.role == "line").expect("T1 has a line role").sight_over_range;
    let band = targets()["ratios"]["sight_over_range_line"].as_array().expect("[ratios] sight_over_range_line is a band").iter().map(number).collect::<Vec<_>>();
    assert!(band[0] <= line && line <= band[1], "the line's sight over range {line} is inside {band:?}");
    let mut covered = 0;
    for unit in db.iter() {
        let cites = stat_source(&unit.key, Family::Sensors).is_some_and(|source| source.contains("balance::gun_sight"));
        let Some(sight) = gun_sight(unit) else {
            assert!(!cites, "{}'s sensors cite balance::gun_sight, which does not cover it", unit.key);
            continue;
        };
        assert!(cites, "{}'s sensors do not cite balance::gun_sight, which sets its vision", unit.key);
        assert_eq!(unit.vision.to_num::<f64>(), sight, "{} sees a little past its longest gun", unit.key);
        covered += 1;
    }
    assert!(covered >= 9, "only {covered} units see by the rule");
}

/// Pass 6's sight rule (balance::tier_sight): every unit whose sight has no rule of its own sees
/// as far as its tier's line unit, in its domain.
#[test]
fn every_other_unit_sees_as_its_tiers_line() {
    let db = BlueprintDb::standard();
    let mut seen = 0;
    for unit in db.iter() {
        if stat_source(&unit.key, Family::Sensors).is_some_and(|source| source.contains("balance::tier_sight")) {
            let wanted = tier_sight(&db, unit).unwrap_or_else(|| panic!("{} has a line", unit.key));
            assert_eq!(unit.vision.to_num::<f64>(), wanted, "{} sees {}, its tier's line {wanted}", unit.key, unit.vision);
            seen += 1;
        }
    }
    assert!(seen >= 60, "{seen} units by the rule");
}

/// The design owner's anchors (2026-12-02, D1 of the plan for the last stats) and what follows
/// from them: builders at a share of the anchor's speed, the Command Rig's turn, the Heavy
/// Gunship's speed, every hull's tightest arc in its own radii as the Medium Tank's, and each missile builder's build
/// power from the seconds its missile takes. The sensor warning time waits for the sensors pass.
#[test]
fn the_design_owners_anchors_hold() {
    let db = BlueprintDb::standard();
    let table = targets();
    let constants = &table["constants"];
    let speed = |key: &str| unit(&db, key).speed.to_num::<f64>();
    let anchor = table["anchor"]["unit"].as_str().expect("an anchor unit");
    let builder = number(&constants["builder_speed_over_anchor"]) * speed(anchor);
    for key in ["command_rig", "t1_engineer", "t2_engineer", "t3_engineer"] {
        assert_near(&format!("{key}'s speed"), speed(key), builder, 0.001);
    }
    assert_eq!(unit(&db, "command_rig").turn_rate.map(f64::from), Some(number(&constants["command_rig_turn_rate"])), "the Command Rig's turn");
    assert_near("The Heavy Gunship's speed", speed("t3_heavy_gunship"), number(&table["air"]["heavy_gunship_speed"]), 0.001);

    let arc_anchor = unit(&db, constants["hull_arc_anchor"].as_str().expect("a unit"));
    let radii = f64::from(arc_anchor.turn_radius) / arc_anchor.radius.to_num::<f64>();
    let mut arcs = 0;
    for blueprint in db.iter().filter(|blueprint| stat_source(&blueprint.key, Family::Turning).is_some_and(|source| source.contains("hull_arc_anchor"))) {
        let wanted = (radii * blueprint.radius.to_num::<f64>()).round();
        assert_eq!(f64::from(blueprint.turn_radius), wanted, "{}'s tightest arc", blueprint.key);
        arcs += 1;
    }
    assert!(arcs >= 20, "{arcs} hulls turn on their radii");

    let missiles = &table["missiles"];
    let seconds = |missile: &str| number(&missiles["build_seconds"][missile]);
    let build_time = |key: &str| unit(&db, key).build_time.to_num::<f64>();
    let power = |key: &str| unit(&db, key).build_power.to_num::<f64>();
    assert_near("The Tactical Missile Launcher's build power", power("tactical_missile_launcher"), build_time("tactical_missile") / seconds("tactical_missile"), 0.005);
    assert_near("The Strategic Missile Launcher's build power", power("strategic_missile_launcher"), build_time("strategic_missile") / seconds("strategic_missile"), 0.005);
    let interceptor = number(&missiles["interceptor_over_strategic"]) * seconds("strategic_missile");
    assert_near("The Strategic Missile Defense's build power", power("strategic_missile_defense"), build_time("strategic_interceptor") / interceptor, 0.005);
}

/// The missiles' reaches by the bundled maps, the Tactical Missile Launcher's damage in the middle
/// of what meets its [kills] counts, and the Missile Sub's tactical missiles at the Cruiser's
/// damage a second (2026-12-02, the plan for the last stats).
#[test]
fn the_missiles_reach_and_hit_by_their_rules() {
    use sim_engine::sim::maps::{bundled, BUNDLED};
    let db = BlueprintDb::standard();
    let table = targets();
    let missiles = &table["missiles"];
    let sides: Vec<f64> = BUNDLED.iter().map(|name| f64::from(bundled(name).expect("a bundled map").map_units)).collect();
    let smallest = sides.iter().copied().fold(f64::MAX, f64::min);
    let largest = sides.iter().copied().fold(0.0, f64::max);
    let reach = |weapon: &WeaponDef| weapon.range.to_num::<f64>();
    let tactical = number(&missiles["tactical_reach_over_smallest_map"]) * smallest;
    assert_near("The Tactical Missile Launcher's reach", range(&db, "tactical_missile_launcher"), tactical, 0.001);
    assert_near("The Strategic Missile Launcher's reach", range(&db, "strategic_missile_launcher"), number(&missiles["strategic_reach_over_largest_map"]) * largest, 0.001);
    let sub = unit(&db, "t3_missile_sub");
    let strategic = sub.weapon.expect("a strategic missile");
    let sub_tactical = weapons(sub).find(|weapon| weapon.kind == WeaponKind::TacticalMissile).expect("tactical missiles");
    assert_near("The Missile Sub's strategic reach", reach(&strategic), number(&missiles["submarine_strategic_reach_over_smallest_map"]) * smallest, 0.001);
    assert_near("The Missile Sub's tactical reach", reach(sub_tactical), tactical, 0.001);

    let cruiser = weapons(unit(&db, "t2_cruiser")).find(|weapon| weapon.kind == WeaponKind::TacticalMissile).expect("cruise missiles");
    assert_near("The Missile Sub's tactical damage a second", damage_per_second(sub_tactical), number(&missiles["submarine_tactical_at_cruiser"]) * damage_per_second(cruiser), 0.005);

    // Exactly n hits destroy a target of health h at a damage from h / n up to h / (n - 1).
    let counts = table["kills"]["tactical_missile_launcher"].as_table().expect("[kills] tactical_missile_launcher");
    let (mut low, mut high) = (0.0_f64, f64::MAX);
    for (target, hits) in counts {
        let (health, hits) = (unit(&db, target).health.to_num::<f64>(), number(hits));
        low = low.max(health / hits);
        high = high.min(health / (hits - 1.0));
    }
    let damage = unit(&db, "tactical_missile_launcher").weapon.expect("a missile").damage.to_num::<f64>();
    assert!((damage - (low + high) / 2.0).abs() <= 0.5, "the Tactical Missile Launcher hits for {damage}, the middle of {low:.1} to {high:.1}");
}

/// Blasts and spreads by what each weapon is for (2026-12-02, the plan for the last stats): a line
/// ship's gun splashes its target's radius, a line or defense gun scatters a share of it, flak bursts wide
/// against the Gunship and scatters a number of its radii, a SAM's missile splashes the largest
/// aircraft it is counted against; and the T2 Artillery Installation's reach from the battleship's.
#[test]
fn blasts_and_spreads_follow_what_each_weapon_is_for() {
    let db = BlueprintDb::standard();
    let table = targets();
    let splash = &table["splash"];
    let keys = |name: &str| -> Vec<String> { splash[name].as_array().expect("a list").iter().map(|key| key.as_str().expect("a key").to_string()).collect() };
    let lines = &table["price_list"]["line"];
    let line_radius = |domain: &str, tier: u8| unit(&db, lines[domain][usize::from(tier.clamp(1, 3)) - 1].as_str().expect("a line unit")).radius.to_num::<f64>();
    let share = number(&splash["line_spread_over_target_radius"]);
    for key in keys("line_blast") {
        let blueprint = unit(&db, &key);
        let domain = if matches!(sim_engine::price_list::domain_of(blueprint), sim_engine::price_list::Domain::Navy) && !blueprint.is_structure() { "navy" } else { "land" };
        let radius = line_radius(domain, blueprint.tier);
        for weapon in weapons(blueprint).filter(|weapon| weapon.targets != Targets::Air && weapon.splash_radius > Fp::ZERO) {
            assert_eq!(weapon.splash_radius.to_num::<f64>(), radius.round(), "{key}'s blast");
        }
    }
    for key in keys("line_spread") {
        let blueprint = unit(&db, &key);
        let domain = if matches!(sim_engine::price_list::domain_of(blueprint), sim_engine::price_list::Domain::Navy) && !blueprint.is_structure() { "navy" } else { "land" };
        let radius = line_radius(domain, blueprint.tier);
        for weapon in weapons(blueprint).filter(|weapon| weapon.targets != Targets::Air && weapon.splash_radius > Fp::ZERO) {
            assert_eq!(weapon.spread.to_num::<f64>(), (share * radius).round(), "{key}'s spread");
        }
    }
    let gunship = unit(&db, "t2_gunship").radius.to_num::<f64>();
    // Formations keep units 2.5 radii apart ([splash], FORMATION_SPACING_RADII).
    let spacing = 2.5 * gunship;
    let wide = splash["wide_reach_over_spacing"].as_array().expect("a band").iter().map(number).collect::<Vec<_>>();
    for key in keys("flak_wide") {
        let flak = weapons(unit(&db, &key)).find(|weapon| weapon.targets == Targets::Air).expect("flak");
        let reach = (flak.splash_radius.to_num::<f64>() + gunship) / spacing;
        assert!((wide[0]..=wide[1]).contains(&reach), "{key}'s burst reaches {reach:.2} spacings of the Gunship");
        assert_eq!(flak.spread.to_num::<f64>(), number(&splash["flak_spread_over_gunship_radius"]) * gunship, "{key}'s scatter");
    }
    let largest = table["kills"]["t3_sam"].as_table().expect("[kills] t3_sam").keys().map(|key| unit(&db, key).radius.to_num::<f64>()).fold(0.0, f64::max);
    assert_eq!(unit(&db, "t3_sam").weapon.expect("a missile").splash_radius.to_num::<f64>(), largest, "the SAM's blast");

    let band = table["domains"]["cells"]["battleship_over_t2_artillery_reach"].as_array().expect("a band").iter().map(number).collect::<Vec<_>>();
    assert_near("The T2 Artillery Installation's reach", range(&db, "t2_artillery"), range(&db, "t3_battleship") / ((band[0] + band[1]) / 2.0), 0.002);
}

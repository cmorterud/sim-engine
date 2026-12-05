//! Shared constants (2026-11-27, `[constants]` in data/balance_targets.toml): the family rules
//! every unit of a family follows, and the mechanic rules the simulation keeps, written down as
//! the design owner's.

use sim_engine::balance::TARGETS;
use sim_engine::price_list::{domain_of, Domain};
use sim_engine::sim::blueprints::{Blueprint, BlueprintDb, Targets, WeaponDef, WeaponKind, TICKS_PER_SECOND};

fn constants() -> toml::Table {
    let mut table: toml::Table = TARGETS.parse().expect("data/balance_targets.toml is valid");
    table.remove("constants").and_then(|value| value.as_table().cloned()).expect("[constants]")
}

fn number(value: &toml::Value) -> f64 {
    value.as_float().or_else(|| value.as_integer().map(|value| value as f64)).expect("a number")
}

fn integers(value: &toml::Value) -> Vec<i64> {
    value.as_array().expect("a list").iter().map(|value| value.as_integer().expect("a whole number")).collect()
}

fn weapons(unit: &Blueprint) -> impl Iterator<Item = &WeaponDef> {
    unit.weapon.iter().chain(&unit.extra_weapons)
}

fn speed(weapon: &WeaponDef) -> f64 {
    weapon.projectile_speed.to_num()
}

/// Every ship's surface gun but the battleship's lobbed shells, and every torpedo, flies at its
/// family's speed.
#[test]
fn ship_guns_and_torpedoes_fly_at_their_familys_speed() {
    let (constants, db) = (constants(), BlueprintDb::standard());
    let (gun, torpedo) = (number(&constants["ship_gun_speed"]), number(&constants["torpedo_speed"]));
    let mut guns = 0;
    for unit in db.iter() {
        for weapon in weapons(unit) {
            if weapon.targets == Targets::Naval {
                assert_eq!(speed(weapon), torpedo, "{}'s torpedo", unit.key);
            } else if domain_of(unit) == Domain::Navy && weapon.kind == WeaponKind::Shell && weapon.targets != Targets::Air && !weapon.lobbed {
                assert_eq!(speed(weapon), gun, "{}'s gun", unit.key);
                guns += 1;
            }
        }
    }
    assert!(guns >= 4, "the family has its guns");
}

/// Every tactical missile flies at one speed (the design owner's), and every strategic missile at one.
#[test]
fn missiles_fly_at_one_speed() {
    let (constants, db) = (constants(), BlueprintDb::standard());
    let tactical = number(&constants["tactical_missile_speed"]);
    let strategic = number(&constants["strategic_missile_speed"]);
    for unit in db.iter() {
        for weapon in weapons(unit) {
            match weapon.kind {
                WeaponKind::TacticalMissile => assert_eq!(speed(weapon), tactical, "{}'s missile", unit.key),
                WeaponKind::StrategicMissile => assert_eq!(speed(weapon), strategic, "{}'s strategic missile", unit.key),
                _ => {}
            }
        }
    }
}

/// Every missile cruises at its launcher's family's height, and every strategic missile at one;
/// every tactical defense mount reaches and reloads the same, and every strategic defense reaches
/// the same (2026-12-02, the design owner's).
#[test]
fn missiles_cruise_and_defenses_reach_as_their_family() {
    use sim_engine::sim::components::MoveClass;
    let (constants, db) = (constants(), BlueprintDb::standard());
    let tactical = &constants["tactical_cruise_height"];
    let strategic = number(&constants["strategic_cruise_height"]);
    let mount = &constants["tactical_defense_mount"];
    let mounts = constants["tactical_defense_mounts"].as_table().expect("the mounts");
    let mut defenses = 0;
    for unit in db.iter() {
        for weapon in weapons(unit) {
            let family = if unit.is_structure() {
                "structure"
            } else if unit.movement == MoveClass::Submarine {
                "submarine"
            } else if domain_of(unit) == Domain::Navy {
                "ship"
            } else {
                "vehicle"
            };
            let height = weapon.cruise_height.to_num::<f64>();
            match weapon.kind {
                WeaponKind::TacticalMissile => assert_eq!(height, number(&tactical[family]), "{}'s missile, a {family}'s", unit.key),
                WeaponKind::StrategicMissile => assert_eq!(height, strategic, "{}'s strategic missile", unit.key),
                _ => {}
            }
        }
        if let Some(defense) = unit.missile_defense {
            if defense.strategic {
                assert_eq!(defense.range.to_num::<f64>(), number(&constants["strategic_defense_range"]), "{}'s reach", unit.key);
            } else {
                assert_eq!(defense.range.to_num::<f64>(), number(&mount["range"]), "{}'s mount's reach", unit.key);
                assert_eq!(f64::from(defense.reload_ticks), number(&mount["reload_ticks"]), "{}'s mount's reload", unit.key);
                assert_eq!(Some(i64::from(defense.mounts)), mounts.get(&unit.key).and_then(toml::Value::as_integer), "{}'s mounts", unit.key);
                defenses += 1;
            }
        }
    }
    assert_eq!(defenses, mounts.len(), "every tactical defense is listed");
}

/// The fighters' guns fly at one speed, and the T1 Bomber and the Fighter-Bomber turn on one
/// radius, each at its own speed. The Interceptor, slower since 2026-11-28, keeps the turn rate
/// that out-turns the bomber ([air] fighter_turn_over_t1_bomber), so it turns tighter.
#[test]
fn fighters_shoot_and_turn_as_their_family() {
    let (constants, db) = (constants(), BlueprintDb::standard());
    let (gun, radius) = (number(&constants["fighter_gun_speed"]), number(&constants["fighter_turn_radius"]));
    for key in ["t1_interceptor", "t3_air_superiority", "t2_fighter_bomber"] {
        let unit = db.get(db.id(key));
        let anti_air = weapons(unit).find(|weapon| weapon.targets == Targets::Air).expect("a fighter's gun");
        assert_eq!(speed(anti_air), gun, "{key}'s gun");
    }
    let turns_on = |key: &str| {
        let unit = db.get(db.id(key));
        let turn = f64::from(unit.flight.expect("an aircraft").turn_rate).to_radians();
        unit.speed.to_num::<f64>() * TICKS_PER_SECOND as f64 / turn
    };
    for key in ["t1_bomber", "t2_fighter_bomber"] {
        assert!((turns_on(key) - radius).abs() < 1.0, "{key} turns on {:.1}, not {radius}", turns_on(key));
    }
    assert!(turns_on("t1_interceptor") < radius, "the Interceptor turns on {:.1}", turns_on("t1_interceptor"));
}

/// The veterancy and wreckage rules the simulation keeps are the ones written down.
#[test]
fn veterancy_and_wreckage_are_the_rules_written_down() {
    use sim_engine::sim::config::{WRECK_HEALTH_PERMILLE, WRECK_MASS_PERMILLE, WRECK_SUNK_PERMILLE, WRECK_TECH_PERMILLE};
    use sim_engine::sim::world::{COMMANDER_PROMOTION_HEAL_PERMILLE, COMMANDER_VET_MASS, MAX_RANK, PROMOTION_HEAL_PERMILLE, RANK_HEALTH_PERMILLE, VET_MASS_PERMILLE_BY_TIER, VET_MASS_PERMILLE_SUPPORT, VET_REGEN_ROWS};
    let constants = constants();
    let veterancy = &constants["veterancy"];
    assert_eq!(veterancy["max_rank"].as_integer(), Some(i64::from(MAX_RANK)));
    assert_eq!(integers(&veterancy["mass_permille_by_tier"]), VET_MASS_PERMILLE_BY_TIER);
    assert_eq!(veterancy["mass_permille_field_rig"].as_integer(), Some(VET_MASS_PERMILLE_SUPPORT));
    assert_eq!(integers(&veterancy["commander_mass"]), COMMANDER_VET_MASS);
    assert_eq!(veterancy["rank_health_permille"].as_integer(), Some(RANK_HEALTH_PERMILLE));
    assert_eq!(veterancy["promotion_heal_permille"].as_integer(), Some(PROMOTION_HEAL_PERMILLE));
    assert_eq!(integers(&veterancy["commander_promotion_heal_permille"]), COMMANDER_PROMOTION_HEAL_PERMILLE);
    assert_eq!(integers(&veterancy["regen_rows"]), VET_REGEN_ROWS);
    let wreckage = &constants["wreckage"];
    assert_eq!(wreckage["mass_permille"].as_integer(), Some(WRECK_MASS_PERMILLE));
    assert_eq!(integers(&wreckage["tech_permille"]), WRECK_TECH_PERMILLE);
    assert_eq!(wreckage["sunk_permille"].as_integer(), Some(WRECK_SUNK_PERMILLE));
    assert_eq!(wreckage["health_permille"].as_integer(), Some(WRECK_HEALTH_PERMILLE));
}

/// Every unit on the ground or at sea turns on its tier's line unit's circle (Pass 5, the design
/// owner's pick, 2026-11-28): the line unit's turn rate times its speed over the line unit's, to a
/// whole degree a second. The builders keep their own.
#[test]
fn hulls_turn_on_their_tiers_line_circle() {
    let (constants, db) = (constants(), BlueprintDb::standard());
    let table: toml::Table = TARGETS.parse().expect("data/balance_targets.toml is valid");
    let holds: Vec<&str> = constants["hull_turning"]["holds"].as_array().expect("the builders").iter().map(|key| key.as_str().expect("a key")).collect();
    let line = |domain: &str, tier: u8| db.get(db.id(table["price_list"]["line"][domain][usize::from(tier) - 1].as_str().expect("a line unit")));
    let mut turned = 0;
    for unit in db.iter().filter(|unit| unit.flight.is_none() && !unit.is_structure() && !holds.contains(&unit.key.as_str())) {
        let Some(turn) = unit.turn_rate else { continue };
        let domain = match domain_of(unit) {
            Domain::Navy => "navy",
            Domain::Land => "land",
            Domain::Air => continue,
        };
        let anchor = line(domain, unit.tier.clamp(1, 3));
        let wanted = (f64::from(anchor.turn_rate.expect("a line unit turns")) * unit.speed.to_num::<f64>() / anchor.speed.to_num::<f64>()).round();
        assert_eq!(f64::from(turn), wanted, "{} turns at {turn}, its tier's line circle asks {wanted}", unit.key);
        turned += 1;
    }
    assert!(turned >= 24, "{turned} hulls");
}

/// Every blast on death deals `[constants] death_blast_over_health` times the unit's own health.
#[test]
fn every_blast_on_death_deals_its_own_health() {
    let (constants, db) = (constants(), BlueprintDb::standard());
    let share = number(&constants["death_blast_over_health"]);
    let mut checked = 0;
    for unit in db.iter().filter(|unit| unit.death_explosion.is_some()) {
        assert_eq!(unit.death_explosion.unwrap().damage.to_num::<f64>(), (unit.health.to_num::<f64>() * share).round(), "{}'s blast on death", unit.key);
        checked += 1;
    }
    assert_eq!(checked, 6, "the two rigs, two fabricators and two generators");
}

/// Every unit on the move takes its tier's line unit's radius in its domain (`[radii]`, D2, the
/// design owner's pick, 2026-12-02), but the land roles, which keep their own.
#[test]
fn every_unit_has_its_tier_lines_radius() {
    use sim_engine::sim::blueprints::UnitClass;
    use sim_engine::sim::components::MoveClass;
    let targets: toml::Table = TARGETS.parse().expect("data/balance_targets.toml is valid");
    let radii = &targets["radii"];
    let db = BlueprintDb::standard();
    let roles: Vec<&str> = [sim_engine::balance::t1_land_roles(), sim_engine::balance::t2_land_roles(), sim_engine::balance::t3_land_roles()].into_iter().flatten().map(|role| role.unit).collect();
    let mut checked = 0;
    // An experimental takes the ground its cost of its T3 line stands on (tests/experimentals_test.rs).
    for unit in db.iter().filter(|unit| !unit.is_structure() && unit.radius.to_num::<f64>() > 0.0 && !roles.contains(&unit.key.as_str()) && !sim_engine::experimentals::is_experimental(&unit.key)) {
        let line = if matches!(unit.class, UnitClass::Commander | UnitClass::FieldRig) {
            "rig"
        } else if unit.move_class() == MoveClass::Submarine {
            "submarine"
        } else {
            match domain_of(unit) {
                Domain::Land => "land",
                Domain::Navy => "navy",
                Domain::Air => "air",
            }
        };
        let key = radii[line][format!("t{}", unit.tier)].as_str().unwrap_or_else(|| panic!("[radii] {line} has T{}", unit.tier));
        assert_eq!(unit.radius, db.get(db.id(key)).radius, "{} takes {key}'s radius", unit.key);
        checked += 1;
    }
    assert!(checked >= 30, "only {checked} were checked");
}

/// The rigs and builders (`[builders]`, 2026-12-04): an engineer's build range reaches the middle
/// of a T1 Land Factory from its edge; the Combat Engineer builds as the T2 Engineer does; the
/// Field Rig is the Command Rig a line up; the Rig Yard builds at the T3 Land Factory's power.
#[test]
fn builders_and_rigs_follow_their_rules() {
    let (constants, db) = (constants(), BlueprintDb::standard());
    let table: toml::Table = TARGETS.parse().expect("data/balance_targets.toml is valid");
    let builders = &table["builders"];
    let unit = |key: &str| db.get(db.id(key));
    let factory = unit(builders["build_range_reaches"].as_str().expect("a factory"));
    let half_side = f64::from(factory.footprint) * 20.0 / 2.0;
    for key in ["t1_engineer", "t2_engineer", "t3_engineer"] {
        let engineer = unit(key);
        assert_eq!(engineer.build_range.to_num::<f64>(), half_side + engineer.radius.to_num::<f64>(), "{key}'s build range");
    }
    for (key, like) in builders["builder_tier"].as_table().expect("builders by tier") {
        let (builder, like) = (unit(key), unit(like.as_str().expect("a key")));
        assert_eq!((builder.build_power, builder.build_range), (like.build_power, like.build_range), "{key} builds as {} does", like.key);
    }
    for (key, factory) in builders["factory_build_power"].as_table().expect("factories") {
        assert_eq!(unit(key).build_power, unit(factory.as_str().expect("a key")).build_power, "{key}'s build power");
    }
    let lines = &builders["rig_lines"];
    let (rig, field) = (unit(lines["t1"].as_str().expect("a rig")), unit(lines["t3"].as_str().expect("a rig")));
    let line = |tier: usize| unit(table["price_list"]["line"]["land"][tier - 1].as_str().expect("a line unit"));
    let range = |unit: &Blueprint| unit.weapon.expect("a gun").range;
    assert_eq!(range(field), range(rig), "the Field Rig reaches as far as the Command Rig");
    let share = number(&constants["builder_speed_over_anchor"]);
    assert!((field.speed.to_num::<f64>() - share * line(3).speed.to_num::<f64>()).abs() < 0.01, "the Field Rig's speed");
    let turn = number(&constants["command_rig_turn_rate"]) * f64::from(line(3).turn_rate.expect("turns")) / f64::from(line(1).turn_rate.expect("turns"));
    assert_eq!(f64::from(field.turn_rate.expect("turns")), turn.round(), "the Field Rig's turn rate");
    let multiple = number(&table["economy"]["engineer_build_power_tier_multiple"]);
    assert!((field.build_power.to_num::<f64>() - rig.build_power.to_num::<f64>() * multiple * multiple).abs() < 0.5, "the Field Rig's build power");
    assert_eq!((field.mass_income, field.energy_income, field.mass_storage, field.energy_storage, field.build_range), (rig.mass_income, rig.energy_income, rig.mass_storage, rig.energy_storage, rig.build_range), "the Field Rig keeps the Command Rig's economy");
}

/// The sensor buildings (`[sensors]`, 2026-12-04): the T1 Radar and T1 Sonar warn
/// `warning_seconds` ahead of their domain's T1 line unit, and each higher tier keeps its
/// multiple of its T1 building's reach.
#[test]
fn sensor_buildings_warn_by_their_rule() {
    use sim_engine::sim::blueprints::TICKS_PER_SECOND;
    let db = BlueprintDb::standard();
    let table: toml::Table = TARGETS.parse().expect("data/balance_targets.toml is valid");
    let sensors = &table["sensors"];
    let seconds = number(&sensors["warning_seconds"]);
    let unit = |key: &str| db.get(db.id(key));
    let reach = |key: &str| {
        let building = unit(key);
        building.radar.to_num::<f64>().max(building.sonar.to_num::<f64>())
    };
    for (key, line) in sensors["warns_against"].as_table().expect("anchors") {
        let speed = unit(line.as_str().expect("a key")).speed.to_num::<f64>() * TICKS_PER_SECOND as f64;
        assert!((reach(key) - seconds * speed).abs() < 1.0, "{key} sees {} for {seconds} s of {line}", reach(key));
    }
    for (key, rule) in sensors["tier_multiples"].as_table().expect("tiers") {
        let wanted = reach(rule["of"].as_str().expect("a key")) * number(&rule["times"]);
        assert!((reach(key) - wanted).abs() < 1.0, "{key} sees {}, not {wanted:.0}", reach(key));
    }
}

/// Domes with no health target of their own hold a whole number of their tier's line unit's
/// shots (`[constants.domes] health_hits`, 2026-12-04); every owned dome and aircraft is a real unit.
#[test]
fn domes_hold_whole_shots_and_owned_handling_names_real_units() {
    let (constants, db) = (constants(), BlueprintDb::standard());
    let domes = constants["domes"].as_table().expect("[constants.domes]");
    for (key, rule) in domes["health_hits"].as_table().expect("health hits") {
        let shield = db.get(db.id(key)).shield.expect("a dome");
        let shot = db.get(db.id(rule["by"].as_str().expect("a key"))).weapon.expect("a gun").damage.to_num::<f64>();
        let hits = number(&rule["hits"]);
        assert!((shield.health.to_num::<f64>() - (shot * hits).round()).abs() < 1.0, "{key}'s dome holds {hits} shots");
    }
    for list in [&domes["sizes_and_upkeep"], &constants["aircraft"]["handling"], &constants["sensors"]["unit_reaches"]] {
        for key in list.as_array().expect("a list") {
            assert!(db.find(key.as_str().expect("a key")).is_some(), "{key} is a unit");
        }
    }
}

/// The design owner's pick (2026-12-04, "Spread rule, own the rest"): each gun in `by_angle` misses
/// by the anchor's angle, its spread over its reach, to a whole unit; every owned key is a unit.
#[test]
fn direct_fire_spreads_miss_by_the_battleships_angle() {
    let (constants, db) = (constants(), BlueprintDb::standard());
    let spreads = constants["spreads"].as_table().expect("[constants.spreads]");
    let anchor = db.get(db.id(spreads["angle_anchor"].as_str().expect("a unit"))).weapon.expect("a gun");
    let angle = anchor.spread.to_num::<f64>() / anchor.range.to_num::<f64>();
    for key in spreads["by_angle"].as_array().expect("a list") {
        let unit = db.get(db.id(key.as_str().expect("a key")));
        for weapon in weapons(unit).filter(|weapon| weapon.spread > 0) {
            let wanted = (weapon.range.to_num::<f64>() * angle).round();
            assert_eq!(weapon.spread.to_num::<f64>(), wanted, "{key}'s gun misses by the anchor's angle");
        }
    }
    for (family, list) in constants["owned"].as_table().expect("[constants.owned]") {
        for key in list.as_array().expect("a list") {
            assert!(db.find(key.as_str().expect("a key")).is_some(), "{family}: {key} is a unit");
        }
    }
}

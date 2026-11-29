//! What income is worth (`[economy]` in data/balance_targets.toml, 2026-11-27): every extractor and
//! generator costs its tier's payback of what it makes, an upgrade of what it adds over what it
//! upgrades from, energy at the tier's rate; those in `payback_held`, their own payback. And
//! fabricators turn energy into materiel at their tier's rate.

use sim_engine::sim::blueprints::{Blueprint, BlueprintDb, TICKS_PER_SECOND};

fn economy() -> toml::Table {
    let mut table: toml::Table = sim_engine::balance::TARGETS.parse().expect("data/balance_targets.toml is valid");
    table.remove("economy").and_then(|value| value.as_table().cloned()).expect("[economy]")
}

fn number(value: &toml::Value) -> f64 {
    value.as_float().or_else(|| value.as_integer().map(|value| value as f64)).expect("a number")
}

fn by_tier(economy: &toml::Table, key: &str, tier: u8) -> f64 {
    number(&economy[key][usize::from(tier) - 1])
}

/// Materiel a second, its energy at `rate`.
fn income(unit: &Blueprint, rate: f64) -> f64 {
    let per_second = |income: sim_engine::sim::blueprints::Res| income.to_num::<f64>() * TICKS_PER_SECOND as f64;
    per_second(unit.mass_income) + per_second(unit.energy_income) / rate
}

/// A structure that spends far more energy than the materiel it makes: it converts one into the
/// other.
fn is_fabricator(unit: &Blueprint) -> bool {
    unit.is_structure() && unit.mass_income.to_num::<f64>() > 0.0 && unit.upkeep > unit.mass_income * 10
}

#[test]
fn every_extractor_and_generator_pays_back_in_its_tiers_payback() {
    let (economy, db) = (economy(), BlueprintDb::standard());
    let held = economy["payback_held"].as_table().expect("[economy] payback_held");
    let mut checked = 0;
    for unit in db.iter().filter(|unit| unit.is_structure() && !is_fabricator(unit)) {
        let rate = by_tier(&economy, "energy_per_materiel", unit.tier);
        let from = db.iter().find(|other| other.upgrades_to.is_some_and(|to| db.get(to).key == unit.key));
        let adds = income(unit, rate) - from.map_or(0.0, |from| income(from, rate));
        if adds <= 0.0 {
            continue;
        }
        let cost = unit.mass.to_num::<f64>() + unit.energy.to_num::<f64>() / rate;
        let wanted = held.get(&unit.key).map_or_else(|| by_tier(&economy, "payback_seconds", unit.tier), number);
        let pays_back = cost / adds;
        assert!((pays_back / wanted - 1.0).abs() < 0.01, "{} pays back in {pays_back:.1} s, not {wanted}", unit.key);
        checked += 1;
    }
    assert!(checked >= 7, "only {checked} extractors and generators");
    for key in held.keys() {
        assert!(db.find(key).is_some(), "{key} in payback_held is a unit");
    }
}

#[test]
fn fabricators_turn_energy_into_materiel_at_their_tiers_rate() {
    let (economy, db) = (economy(), BlueprintDb::standard());
    let mut checked = 0;
    for unit in db.iter().filter(|unit| is_fabricator(unit)) {
        let rate = by_tier(&economy, "energy_per_materiel", unit.tier);
        let income = number(&economy["fabricator_income_t2"]) * number(&economy["fabricator_tier_multiple"]).powi(i32::from(unit.tier) - 2);
        assert!((per_second(unit.mass_income) - income).abs() < 1e-6, "{} makes {} a second, not {income}", unit.key, per_second(unit.mass_income));
        let converts = unit.upkeep.to_num::<f64>() / unit.mass_income.to_num::<f64>();
        assert!((converts / rate - 1.0).abs() < 1e-4, "{} turns {converts} energy into a materiel, not {rate}", unit.key);
        checked += 1;
    }
    assert_eq!(checked, 2, "the two fabricators");
}

/// A second's worth of a per-tick amount.
fn per_second(amount: sim_engine::sim::blueprints::Res) -> f64 {
    amount.to_num::<f64>() * TICKS_PER_SECOND as f64
}

/// Incomes by tier (`[economy]`, Pass 7, 2026-11-28): each tier's extractor buys its tier's land
/// line unit's mass in the T1 extractor's time, and generators and extractor upkeep grow by their
/// multiples a tier from their T1 anchors.
#[test]
fn incomes_grow_by_their_tier_multiples() {
    let (economy, db) = (economy(), BlueprintDb::standard());
    let targets: toml::Table = sim_engine::balance::TARGETS.parse().expect("data/balance_targets.toml is valid");
    let line = targets["price_list"]["line"]["land"].as_array().expect("[price_list] line.land");
    let line_mass = |tier: u8| db.get(db.find(line[usize::from(tier) - 1].as_str().expect("a key")).expect("a line unit")).mass.to_num::<f64>();
    let close = |got: f64, wanted: f64, what: &str| assert!((got - wanted).abs() <= 0.05_f64.max(wanted * 0.002), "{what} is {got}, not {wanted}");
    let anchor = |key: &str| number(&economy[key]);
    let mut checked = 0;
    for unit in db.iter().filter(|unit| unit.is_structure() && !is_fabricator(unit)) {
        let tiers_up = i32::from(unit.tier) - 1;
        if unit.requires_deposit && unit.mass_income > sim_engine::sim::blueprints::Res::ZERO {
            close(per_second(unit.mass_income), anchor("extractor_income_t1") * line_mass(unit.tier) / line_mass(1), &format!("{}'s income", unit.key));
            let upkeep = (anchor("extractor_upkeep_t1") * anchor("extractor_upkeep_tier_multiple").powi(tiers_up) * 10.0).round() / 10.0;
            close(per_second(unit.upkeep), upkeep, &format!("{}'s upkeep", unit.key));
            if unit.upgrades_to.is_some() {
                let power = number(&economy["extractor_build_power_t1"]) * number(&economy["extractor_build_power_tier_multiple"]).powi(tiers_up);
                close(unit.build_power.to_num::<f64>(), power.round(), &format!("{}'s build power", unit.key));
            }
            checked += 1;
        } else if !unit.requires_vent && unit.energy_income > sim_engine::sim::blueprints::Res::ZERO && unit.class == sim_engine::sim::blueprints::UnitClass::Economy {
            let income = (anchor("generator_income_t1") * anchor("generator_tier_multiple").powi(tiers_up)).round();
            close(per_second(unit.energy_income), income, &format!("{}'s income", unit.key));
            checked += 1;
        }
    }
    assert_eq!(checked, 6, "three extractors and three generators");
}

/// Build power by tier (`[economy]`, Pass 7, 2026-11-28): each kind of factory, and the
/// engineers, build at their T1 anchor times their multiple a tier, in whole points, but for the
/// kinds held as the design owner's knob. The Combat Engineer is its own.
#[test]
fn build_power_grows_by_its_tier_multiples() {
    use sim_engine::sim::blueprints::{FactoryKind, UnitClass};
    let (economy, db) = (economy(), BlueprintDb::standard());
    let multiples = economy["factory_build_power_tier_multiple"].as_table().expect("[economy] factory_build_power_tier_multiple");
    let held: Vec<&str> = economy["factory_build_power_held"].as_array().expect("[economy] factory_build_power_held").iter().filter_map(toml::Value::as_str).collect();
    let mut checked = 0;
    for unit in db.iter() {
        let tiers_up = i32::from(unit.tier) - 1;
        let wanted = match (unit.factory_kind, unit.class) {
            (Some(kind), _) => {
                let kind = match kind {
                    FactoryKind::Land => "land",
                    FactoryKind::Air => "air",
                    FactoryKind::Naval => "naval",
                };
                if held.contains(&kind) {
                    continue;
                }
                number(&economy["factory_build_power_t1"]) * number(&multiples[kind]).powi(tiers_up)
            }
            (None, UnitClass::Engineer) if unit.key != "t2_combat_engineer" => number(&economy["engineer_build_power_t1"]) * number(&economy["engineer_build_power_tier_multiple"]).powi(tiers_up),
            _ => continue,
        };
        assert_eq!(unit.build_power.to_num::<f64>(), wanted.round(), "{}'s build power", unit.key);
        checked += 1;
    }
    assert_eq!(checked, 13, "the 10 land and air factories and three engineers");
}

/// The one-structure economy families are their own anchors (`[economy]`, Pass 7, 2026-11-28):
/// the storages' storage and the Geothermal Plant's income.
#[test]
fn single_structure_families_are_their_anchors() {
    let (economy, db) = (economy(), BlueprintDb::standard());
    let unit = |key: &str| db.get(db.find(key).expect("a unit"));
    assert_eq!(unit("mass_storage").mass_storage.to_num::<f64>(), number(&economy["mass_storage_t1"]));
    assert_eq!(unit("energy_storage").energy_storage.to_num::<f64>(), number(&economy["energy_storage_t1"]));
    assert_eq!(per_second(unit("geothermal_plant").energy_income), number(&economy["geothermal_income_t1"]));
}

/// Sensors' upkeep and the build power that drives their upgrades, and the artillery
/// installations' energy a shot (`[economy]`, Pass 7, 2026-11-29): each line's anchor times its
/// multiple a tier.
#[test]
fn sensors_and_artillery_grow_by_their_tier_multiples() {
    let (economy, db) = (economy(), BlueprintDb::standard());
    let unit = |key: &str| db.get(db.find(key).expect("a unit"));
    let close = |got: f64, wanted: f64, what: &str| assert!((got - wanted).abs() < 0.5, "{what} is {got}, not {wanted}");
    for (line, first) in [("radar", "radar"), ("sonar", "t1_sonar")] {
        let mut next = Some(db.find(first).expect("a unit"));
        let mut tiers_up = 0;
        while let Some(id) = next {
            let sensor = db.get(id);
            let upkeep = number(&economy["sensor_upkeep_t1"][line]) * number(&economy["sensor_upkeep_tier_multiple"][line]).powi(tiers_up);
            close(per_second(sensor.upkeep), upkeep.round(), &format!("{}'s upkeep", sensor.key));
            if sensor.upgrades_to.is_some() {
                let power = number(&economy["sensor_build_power_t1"]) * number(&economy["sensor_build_power_tier_multiple"]).powi(tiers_up);
                close(sensor.build_power.to_num::<f64>(), power.round(), &format!("{}'s build power", sensor.key));
            }
            next = sensor.upgrades_to;
            tiers_up += 1;
        }
    }
    close(per_second(unit("stealth_field_generator").upkeep), number(&economy["stealth_field_upkeep_t2"]), "the Stealth Field Generator's upkeep");
    let shot = |key: &str| unit(key).weapon.expect("a gun").energy_per_shot.to_num::<f64>();
    close(shot("t2_artillery"), number(&economy["artillery_energy_per_shot_t2"]), "the T2 Artillery Installation's energy a shot");
    close(shot("t3_artillery"), number(&economy["artillery_energy_per_shot_t2"]) * number(&economy["artillery_energy_tier_multiple"]), "the T3 Artillery Installation's energy a shot");
}

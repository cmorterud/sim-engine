//! Pass 9 of the stat audit (2026-11-29, the design owner's pick): the rules carried over from the
//! inspiration, each a rule where a fight or a tier sets it and the design owner's own number,
//! written down in `[inherited]` (data/balance_targets.toml), where nothing does.

use sim_engine::math::fp::Fp;
use sim_engine::price_list::{domain_of, Domain};
use sim_engine::sim::blueprints::{BlueprintDb, UnitClass, WeaponKind};
use sim_engine::sim::config::WRECK_TECH_PERMILLE;
use sim_engine::sim::world::{VET_MASS_PERMILLE_BY_TIER, VET_MASS_PERMILLE_SUPPORT};

fn targets() -> toml::Table {
    sim_engine::balance::TARGETS.parse().expect("data/balance_targets.toml is valid")
}

fn inherited() -> toml::Table {
    targets()["inherited"].as_table().cloned().expect("[inherited]")
}

fn number(value: &toml::Value) -> f64 {
    value.as_float().or_else(|| value.as_integer().map(|n| n as f64)).expect("a number")
}

fn whole(value: &toml::Value) -> i64 {
    value.as_integer().expect("a whole number")
}

/// The inner ring destroys every unit and structure short of an experimental, and the outer every T1
/// land unit; both rings at the design owner's sizes, on every strategic missile.
#[test]
fn a_nukes_rings_destroy_what_their_rules_say() {
    let table = inherited();
    assert_eq!(table["nuke_inner_kills_all_but_experimentals"].as_bool(), Some(true));
    assert_eq!(table["nuke_outer_kills_every_t1_land_unit"].as_bool(), Some(true));
    let db = BlueprintDb::standard();
    // Blasts pass through shields, so health alone counts.
    let toughest = db.iter().filter(|unit| unit.tier < 4).map(|unit| unit.health).max().expect("units");
    let t1_land = db
        .iter()
        .filter(|unit| unit.tier == 1 && !unit.is_structure() && domain_of(unit) == Domain::Land && unit.class != UnitClass::Commander)
        .map(|unit| unit.health)
        .max()
        .expect("T1 land units");
    let radii = table["nuke_ring_radii"].as_table().expect("nuke_ring_radii");
    let mut checked = 0;
    for unit in db.iter() {
        for weapon in unit.weapon.iter().chain(unit.extra_weapons.iter()).filter(|weapon| weapon.kind == WeaponKind::StrategicMissile) {
            assert_eq!(weapon.inner_damage, toughest, "{}'s inner ring", unit.key);
            assert_eq!(weapon.damage, t1_land, "{}'s outer ring", unit.key);
            assert_eq!(weapon.inner_radius, Fp::from_num(whole(&radii["inner"])), "{}'s inner ring's size", unit.key);
            assert_eq!(weapon.splash_radius, Fp::from_num(whole(&radii["outer"])), "{}'s outer ring's size", unit.key);
            checked += 1;
        }
    }
    assert_eq!(checked, 2, "the launcher and the missile submarine");
}

/// Missiles each launcher and defense holds are the design owner's.
#[test]
fn stock_limits_are_the_numbers_written_down() {
    let db = BlueprintDb::standard();
    let stock = inherited()["max_stock"].as_table().cloned().expect("max_stock");
    for (key, value) in &stock {
        assert_eq!(i64::from(db.get(db.id(key)).max_stock), whole(value), "{key}");
    }
    let stocked: Vec<_> = db.iter().filter(|unit| unit.max_stock > 0).map(|unit| unit.key.clone()).collect();
    for key in &stocked {
        assert!(stock.contains_key(key), "{key} holds missiles, and [inherited] max_stock does not say how many");
    }
}

/// A fabrication pack gives its tier's Land Factory's build power, and the Heavy Cannon doubles the
/// Command Rig's gun.
#[test]
fn enhancements_follow_their_rules() {
    let table = inherited();
    assert_eq!(table["fabrication_is_its_tiers_land_factory"].as_bool(), Some(true));
    let db = BlueprintDb::standard();
    let factory = |tier: u8| {
        let key = if tier == 1 { "land_factory_t1".to_string() } else { format!("land_factory_t{tier}") };
        db.get(db.id(&key)).build_power
    };
    let mut packs = 0;
    for enhancement in db.enhancements() {
        let Some(power) = enhancement.effects.build_power else { continue };
        let rig = db.get(enhancement.units[0]);
        let tier = enhancement.effects.build_tier.max(rig.tier);
        assert_eq!(power, factory(tier), "{} gives T{tier}'s Land Factory's build power", enhancement.key);
        packs += 1;
    }
    assert_eq!(packs, 3, "two fabrication packs and the Rapid Fabricator");
    let rig = db.get(db.id("command_rig")).weapon.expect("a gun").damage.to_num::<f64>();
    let cannon = db.enhancements().find(|enhancement| enhancement.key == "heavy_cannon").expect("the Heavy Cannon");
    let damage = cannon.effects.weapon_damage.expect("its damage").to_num::<f64>();
    assert!((damage - rig * number(&table["heavy_cannon_over_rig_gun"])).abs() < 1e-6, "{damage} over the rig's {rig}");
}

/// Each transport's room is the design owner's.
#[test]
fn transport_room_is_the_numbers_written_down() {
    let db = BlueprintDb::standard();
    let room = inherited()["transport_room"].as_table().cloned().expect("transport_room");
    let carriers = db.iter().filter(|unit| unit.transport.is_some()).count();
    assert_eq!(carriers, room.len(), "every transport is written down");
    for (key, slots) in &room {
        let slots: Vec<u32> = slots.as_array().expect("three sizes").iter().map(|n| whole(n) as u32).collect();
        assert_eq!(db.get(db.id(key)).transport.as_ref().expect("a transport").slots.to_vec(), slots, "{key}");
    }
}

/// The Discharge is the design owner's.
#[test]
fn discharge_is_the_numbers_written_down() {
    let db = BlueprintDb::standard();
    let written = inherited()["discharge"].as_table().cloned().expect("discharge");
    let discharge = db.get(db.id("command_rig")).discharge.expect("the commander's Discharge");
    let fp = |key: &str| Fp::from_num(whole(&written[key]));
    assert_eq!(discharge.energy_required.to_num::<i64>(), whole(&written["energy_required"]));
    assert_eq!(i64::from(discharge.energy_share_permille), whole(&written["energy_share_permille"]));
    assert_eq!(i64::from(discharge.energy_per_damage), whole(&written["energy_per_damage"]));
    assert_eq!(discharge.min_damage, fp("min_damage"));
    assert_eq!(discharge.max_damage, fp("max_damage"));
    assert_eq!(discharge.commander_damage, fp("commander_damage"));
    assert_eq!(discharge.structure_damage, fp("structure_damage"));
}

/// Every ship that drops anti-torpedo charges drops them as often as the Destroyer, but those its
/// rule has drop them more often.
#[test]
fn anti_torpedo_charges_follow_the_destroyers() {
    let table = inherited();
    let db = BlueprintDb::standard();
    let anchor = db.get(db.id(table["decoy_anchor"].as_str().expect("decoy_anchor"))).torpedo_defense.expect("its charges").reload_ticks;
    let more = table["decoy_more_often"].as_table().cloned().expect("decoy_more_often");
    let mut checked = 0;
    for unit in db.iter() {
        let Some(defense) = unit.torpedo_defense else { continue };
        let times = more.get(&unit.key).map_or(1, whole) as u32;
        assert_eq!(defense.reload_ticks, anchor / times, "{}", unit.key);
        checked += 1;
    }
    assert!(checked >= 3, "only {checked} ships drop charges");
}

/// A unit ranks by destroying T1's twice its own mass, one multiple less each tier up; field rigs as T1.
#[test]
fn the_mass_a_rank_falls_by_one_multiple_a_tier() {
    let constants = targets()["constants"]["veterancy"].as_table().cloned().expect("[constants.veterancy]");
    let anchor = number(&constants["mass_permille_t1"]);
    let multiple = number(&constants["mass_permille_tier_multiple"]);
    for (index, permille) in VET_MASS_PERMILLE_BY_TIER.iter().enumerate() {
        let rule = (anchor * multiple.powi(index as i32)).round() as i64;
        assert_eq!(*permille, rule, "T{}", index + 1);
    }
    assert_eq!(VET_MASS_PERMILLE_SUPPORT, VET_MASS_PERMILLE_BY_TIER[0], "field rigs take T1's");
}

/// A wreck keeps T1's 90% of the mass again, less 10 points each tier up.
#[test]
fn a_wrecks_share_falls_by_its_step_a_tier() {
    let constants = targets()["constants"]["wreckage"].as_table().cloned().expect("[constants.wreckage]");
    let (first, step) = (whole(&constants["tech_permille_t1"]), whole(&constants["tech_permille_step"]));
    for (index, permille) in WRECK_TECH_PERMILLE.iter().enumerate() {
        assert_eq!(*permille, first - step * index as i64, "tier {}", index + 1);
    }
}

/// Every held reload is the design owner's, written down by weapon, and every unit whose timing
/// cites them is written down.
#[test]
fn held_reloads_are_the_numbers_written_down() {
    let db = BlueprintDb::standard();
    let reloads = inherited()["reloads"].as_table().cloned().expect("[inherited.reloads]");
    let mut checked = 0;
    for (key, entries) in &reloads {
        let unit = db.get(db.id(key));
        let weapons: Vec<_> = unit.weapon.iter().chain(unit.extra_weapons.iter()).collect();
        for entry in entries.as_array().expect("weapons") {
            let pair = entry.as_array().expect("[index, ticks]");
            let (index, ticks) = (whole(&pair[0]) as usize, whole(&pair[1]));
            assert_eq!(i64::from(weapons[index].reload_ticks), ticks, "{key}'s weapon {index}");
            checked += 1;
        }
    }
    assert!(checked >= 40, "only {checked} reloads written down");
    for unit in db.iter() {
        let cites = sim_engine::stat_sources::stat_source(&unit.key, sim_engine::stat_sources::Family::Timing).is_some_and(|source| source.contains("[inherited] reloads"));
        assert_eq!(cites, reloads.contains_key(&unit.key), "{}'s timing and [inherited.reloads] disagree", unit.key);
    }
}

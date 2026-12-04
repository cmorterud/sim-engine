//! Adjacency by contact (`[adjacency]` in data/balance_targets.toml, Pass 7, 2026-11-28): every
//! giver's bonuses are its anchors, whole to a neighbor no bigger than itself and by the share of
//! its edge it touches to a bigger one.

use sim_engine::sim::blueprints::{by_contact, AdjacencyGiver, BlueprintDb};

fn name(giver: AdjacencyGiver) -> &'static str {
    match giver {
        AdjacencyGiver::T1Power => "t1_power",
        AdjacencyGiver::T2Power => "t2_power",
        AdjacencyGiver::T3Power => "t3_power",
        AdjacencyGiver::Geothermal => "geothermal",
        AdjacencyGiver::T1Extractor => "t1_extractor",
        AdjacencyGiver::T2Extractor => "t2_extractor",
        AdjacencyGiver::T3Extractor => "t3_extractor",
        AdjacencyGiver::T1Fabricator => "t1_fabricator",
        AdjacencyGiver::T3Fabricator => "t3_fabricator",
        AdjacencyGiver::MassStorage => "mass_storage",
        AdjacencyGiver::EnergyStorage => "energy_storage",
    }
}

#[test]
fn every_giver_gives_its_anchors_by_contact() {
    let targets: toml::Table = sim_engine::balance::TARGETS.parse().expect("data/balance_targets.toml is valid");
    let anchors = targets["adjacency"]["anchors"].as_table().expect("[adjacency] anchors");
    let db = BlueprintDb::standard();
    let mut checked = std::collections::BTreeSet::new();
    for unit in db.iter() {
        let Some(giver) = unit.adjacency_giver else { continue };
        let key = name(giver);
        assert_eq!(giver.size(), usize::from(unit.footprint), "{key} gives at {}'s footprint", unit.key);
        let effects = anchors.get(key).and_then(toml::Value::as_table).unwrap_or_else(|| panic!("[adjacency] anchors has {key}"));
        let bonus = giver.bonus();
        for (effect, got) in [("energy_active", bonus.energy_active), ("mass_active", bonus.mass_active), ("upkeep", bonus.upkeep), ("mass_output", bonus.mass_output), ("energy_output", bonus.energy_output), ("weapon_energy", bonus.weapon_energy), ("rate_of_fire", bonus.rate_of_fire)] {
            let anchor = effects.get(effect).map_or(0, |value| i32::try_from(value.as_integer().expect("a whole number")).expect("in range"));
            assert_eq!(got, by_contact(anchor, giver.size()), "{key}'s {effect}");
        }
        checked.insert(key);
    }
    assert_eq!(checked.len(), anchors.len(), "every anchored giver is a unit's");
}

/// One footprint a job (`[footprints]`, D3, the design owner's pick, 2026-12-02): a naval
/// factory's, a factory's, a listed support structure's, else a point structure's.
#[test]
fn every_structure_has_its_jobs_footprint() {
    use sim_engine::sim::blueprints::FactoryKind;
    let targets: toml::Table = sim_engine::balance::TARGETS.parse().expect("data/balance_targets.toml is valid");
    let table = &targets["footprints"];
    let size = |job: &str| table["size"][job].as_integer().expect("a whole size");
    let listed = |list: &str, key: &str| table[list].as_array().expect("a list").iter().any(|entry| entry.as_str() == Some(key));
    let db = BlueprintDb::standard();
    let mut checked = 0;
    for unit in db.iter().filter(|unit| unit.footprint > 0) {
        if let Some(own) = table["own"].get(&unit.key) {
            assert_eq!(i64::from(unit.footprint), own.as_integer().expect("a whole size"), "{}, the design owner's own", unit.key);
            checked += 1;
            continue;
        }
        let job = match unit.factory_kind {
            Some(FactoryKind::Naval) => "naval_factory",
            Some(_) => "factory",
            None if listed("factories_without_a_kind", &unit.key) => "factory",
            None if listed("support", &unit.key) => "support",
            None => "point",
        };
        assert_eq!(i64::from(unit.footprint), size(job), "{}, a {job} structure", unit.key);
        checked += 1;
    }
    assert_eq!(checked, 51, "every structure");
}

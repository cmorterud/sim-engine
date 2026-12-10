//! Fights between factions (`data/factions.toml`, `[factions]` in data/balance_targets.toml): each
//! faction's copy of a force against an equal cost of another faction's, and each faction's own
//! line against itself for the pace of a fight. The cap on the tempos is the widest spread at
//! which they all hold. Also the quality lean's side test: units that cost more and fight harder
//! by the same factor, against the Garrison Corps' at equal cost, over army sizes and tiers.

use std::sync::Arc;

use sim_core::sim::blueprints::{BlueprintDb, BlueprintId, FactionId, FACTION_DATA, STANDARD_DATA};
use sim_core::sim::grounds::Ground;

use crate::balance::{force_materiel, mirrored_on, squadrons, target_number, Field, Side, Tactics, TARGETS};

fn factions_table() -> toml::Table {
    let mut table: toml::Table = TARGETS.parse().expect("data/balance_targets.toml is valid");
    match table.remove("factions") {
        Some(toml::Value::Table(factions)) => factions,
        _ => panic!("data/balance_targets.toml has [factions]"),
    }
}

/// One fight of `[factions] fights`.
#[derive(Clone, Debug, PartialEq)]
pub struct FightSpec {
    pub force: String,
    pub tier: u8,
    pub ground: Ground,
    pub squadrons: u32,
}

/// The fights `[factions] fights` names.
pub fn fights() -> Vec<FightSpec> {
    factions_table()["fights"]
        .as_array()
        .expect("[factions] fights")
        .iter()
        .map(|fight| {
            let fight = fight.as_array().expect("a fight is [force, tier, ground, squadrons]");
            let ground = match fight[2].as_str().expect("a ground") {
                "land" => Ground::Land,
                "water" => Ground::Water,
                other => panic!("[factions] fights: no ground {other:?}"),
            };
            FightSpec {
                force: fight[0].as_str().expect("a force").to_string(),
                tier: fight[1].as_integer().expect("a tier") as u8,
                ground,
                squadrons: fight[3].as_integer().expect("a squadron count") as u32,
            }
        })
        .collect()
}

/// The spreads `[factions] cap_spreads` tries, in thousandths.
pub fn cap_spreads() -> Vec<u32> {
    factions_table()["cap_spreads"].as_array().expect("[factions] cap_spreads").iter().map(|value| value.as_integer().expect("a spread") as u32).collect()
}

/// A force by squadron, from `[factions.forces]` or `[domains.forces]`, as a faction fields it.
pub fn faction_force(db: &BlueprintDb, name: &str, faction: FactionId) -> Vec<(BlueprintId, u32)> {
    let own = factions_table();
    let squadron: Vec<(BlueprintId, u32)> = match own.get("forces").and_then(|forces| forces.get(name)).and_then(toml::Value::as_table) {
        Some(force) => force.iter().map(|(key, count)| (db.id(key), count.as_integer().expect("a count") as u32)).collect(),
        None => crate::balance::domain_force(db, name),
    };
    let mut squadron: Vec<(BlueprintId, u32)> = squadron.into_iter().map(|(unit, count)| (db.variant(unit, faction), count)).collect();
    squadron.sort_by_key(|&(unit, _)| db.base(unit).0);
    squadron
}

/// The standard unit data with the factions at these tempos, in thousandths, in the order of
/// `data/factions.toml`.
pub fn db_with_tempos(tempos: &[u32]) -> BlueprintDb {
    let standard: toml::Table = FACTION_DATA.parse().expect("data/factions.toml is valid");
    let names = standard["faction"].as_array().expect("factions");
    let mut text = String::from("version = 1\n");
    for (faction, &tempo) in names.iter().zip(tempos) {
        text.push_str(&format!("[[faction]]\nid = {}\nname = {}\ntempo_permille = {tempo}\n", faction["id"], faction["name"]));
    }
    BlueprintDb::parse(STANDARD_DATA).expect("data/units.toml is valid").with_factions(&text).expect("tempos within range")
}

/// The data with the faster and the slower faction this far either side of the baseline.
pub fn db_at_spread(spread_permille: u32) -> BlueprintDb {
    db_with_tempos(&[1000, 1000 - spread_permille, 1000 + spread_permille])
}

/// One fight's result between two factions: the first's mean score against an equal cost of the
/// second, both ways round, and how long it took.
#[derive(Clone, Debug)]
pub struct FactionFight {
    pub fight: FightSpec,
    pub first: FactionId,
    pub second: FactionId,
    pub score: f64,
    pub seconds: f64,
}

/// `fight` between two factions.
pub fn fight_between(db: &Arc<BlueprintDb>, fight: &FightSpec, first: FactionId, second: FactionId) -> FactionFight {
    let field = Field::new(fight.ground, fight.tier);
    let squadron = faction_force(db, &fight.force, first);
    let one = force_materiel(db, &squadrons(db, &squadron, 0.0, fight.tier, Tactics::AttackMove), fight.tier);
    let a = squadrons(db, &squadron, one * f64::from(fight.squadrons), fight.tier, Tactics::AttackMove);
    let b = squadrons(db, &faction_force(db, &fight.force, second), force_materiel(db, &a, fight.tier), fight.tier, Tactics::AttackMove);
    let result = mirrored_on(db, field, &a, &b, 1.0);
    FactionFight { fight: fight.clone(), first, second, score: result.score, seconds: result.seconds }
}

/// Every pair of factions, each once: the faster first.
pub fn faction_pairs(db: &BlueprintDb) -> Vec<(FactionId, FactionId)> {
    let mut ids: Vec<&sim_core::sim::blueprints::Faction> = db.factions().iter().collect();
    ids.sort_by_key(|faction| faction.tempo_permille);
    let mut pairs = Vec::new();
    for (index, first) in ids.iter().enumerate() {
        for second in &ids[index + 1..] {
            pairs.push((first.id, second.id));
        }
    }
    pairs
}

/// Every fight of `[factions] fights` between every pair of factions, and each faction's own line
/// against itself, each on a thread of its own. In the order given, so the same every run.
pub fn all_fights(db: &Arc<BlueprintDb>) -> (Vec<FactionFight>, Vec<FactionFight>) {
    let specs = fights();
    let pairs = faction_pairs(db);
    let between: Vec<(FightSpec, FactionId, FactionId)> = specs.iter().flat_map(|spec| pairs.iter().map(move |&(a, b)| (spec.clone(), a, b))).collect();
    let mirrors: Vec<(FightSpec, FactionId, FactionId)> =
        specs.iter().filter(|spec| spec.force.ends_with("_line")).flat_map(|spec| db.factions().iter().map(move |faction| (spec.clone(), faction.id, faction.id))).collect();
    let run = |list: &[(FightSpec, FactionId, FactionId)]| -> Vec<FactionFight> {
        std::thread::scope(|scope| {
            let runs: Vec<_> = list.iter().map(|(spec, a, b)| scope.spawn(move || fight_between(db, spec, *a, *b))).collect();
            runs.into_iter().map(|run| run.join().expect("a fight finishes")).collect()
        })
    };
    (run(&between), run(&mirrors))
}

/// `[pace] fight_seconds_t<tier>`.
pub fn pace_range(tier: u8) -> (f64, f64) {
    crate::balance::target_number_range("pace", &format!("fight_seconds_t{tier}"))
}

/// Whether every fight between factions is even, and every line's pace within range.
pub fn all_hold(between: &[FactionFight], mirrors: &[FactionFight]) -> bool {
    let margin = target_number("counters", "even_margin");
    between.iter().all(|fight| fight.score.abs() <= margin)
        && mirrors.iter().all(|fight| {
            let (low, high) = pace_range(fight.fight.tier);
            (low..=high).contains(&fight.seconds)
        })
}

fn print_fights(db: &BlueprintDb, between: &[FactionFight], mirrors: &[FactionFight]) {
    let margin = target_number("counters", "even_margin");
    let name = |id: FactionId| db.faction(id).key.clone();
    println!("  Between factions, equal cost (even within {margin}):");
    for fight in between {
        let mark = if fight.score.abs() <= margin { "ok" } else { "MISS" };
        println!("    {:<14} T{} {:>11} vs {:<11} score {:+.3}  {:>5.1} s  {mark}", fight.fight.force, fight.fight.tier, name(fight.first), name(fight.second), fight.score, fight.seconds);
    }
    println!("  Each faction's own line ([pace] fight_seconds):");
    for fight in mirrors {
        let (low, high) = pace_range(fight.fight.tier);
        let mark = if (low..=high).contains(&fight.seconds) { "ok" } else { "MISS" };
        println!("    {:<14} T{} {:>11} {:>5.1} s in [{low}, {high}]  {mark}", fight.fight.force, fight.fight.tier, name(fight.first), fight.seconds);
    }
}

/// The `--balance-derive factions` report: the fights at the tempos as they are, then the cap,
/// the widest of `[factions] cap_spreads` at which every check holds.
pub fn derive_factions_report() {
    let db = Arc::new(BlueprintDb::standard());
    let tempos: Vec<String> = db.factions().iter().map(|faction| format!("{} {:.2}", faction.key, f64::from(faction.tempo_permille) / 1000.0)).collect();
    println!("Factions as they are: {}", tempos.join(", "));
    let (between, mirrors) = all_fights(&db);
    print_fights(&db, &between, &mirrors);
    println!("  All hold: {}", all_hold(&between, &mirrors));
    let mut cap = None;
    for spread in cap_spreads() {
        let db = Arc::new(db_at_spread(spread));
        let (between, mirrors) = all_fights(&db);
        println!("Spread {:.2} either side:", f64::from(spread) / 1000.0);
        print_fights(&db, &between, &mirrors);
        let holds = all_hold(&between, &mirrors);
        println!("  All hold: {holds}");
        if !holds {
            break;
        }
        cap = Some(spread);
    }
    match cap {
        Some(spread) => println!("Cap: tempos may go {:.2} either side of the Garrison Corps' 1 of those tried", f64::from(spread) / 1000.0),
        None => println!("Cap: none of the spreads tried holds"),
    }
}

// The quality lean, a side test (the design owner, 2026-12-09): a faction's units cost `k` times
// as much and have `k` times the health and the damage a shot, so strength per materiel is the
// same, and fight an equal cost of the Garrison Corps' over army sizes and tiers. Kept only if
// every fight comes out even.

/// The line units and the sizes, in quality units a side, the side test fights at. Whole units
/// make the cost equal only where `k` times the size is whole too: at 0.9 and 1.1, from ten up
/// (ten against nine or eleven). Five a side was tried first and rounded a side a tenth or more
/// off equal cost, which swung the score by more than the margin.
pub const QUALITY_LINES: [(&str, u8); 3] = [("t1_medium_tank", 1), ("t2_heavy_tank", 2), ("t3_heavy_walker", 3)];
pub const QUALITY_SIZES: [u32; 4] = [10, 20, 40, 80];

/// A unit `k` times the cost, health and damage a shot of the data's: strength per materiel the
/// same, as `sqrt(k health x k damage)` is `k` times the strength for `k` times the cost.
fn at_quality(unit: &sim_core::sim::blueprints::Blueprint, k: f64) -> sim_core::sim::blueprints::Blueprint {
    use sim_core::math::fp::Fp;
    use sim_core::sim::blueprints::Res;
    let fp = |value: Fp| Fp::from_num(value.to_num::<f64>() * k);
    let res = |value: Res| Res::from_num(value.to_num::<f64>() * k);
    let mut copy = unit.clone();
    copy.mass = res(unit.mass);
    copy.energy = res(unit.energy);
    copy.build_time = res(unit.build_time);
    copy.health = fp(unit.health);
    for weapon in copy.weapon.iter_mut().chain(copy.extra_weapons.iter_mut()) {
        weapon.damage = fp(weapon.damage);
        weapon.inner_damage = fp(weapon.inner_damage);
    }
    copy
}

/// One quality fight: `k`-times units against an equal cost of the standard ones.
#[derive(Clone, Debug)]
pub struct QualityFight {
    pub key: &'static str,
    pub tier: u8,
    pub size: u32,
    pub k: f64,
    pub score: f64,
}

/// The quality units against an equal cost of the standard ones, `size` quality units a side.
/// The two are different units only in the copy, so the standard side is fought on the standard
/// data and the quality side on the changed data, in one world each way round: the changed unit
/// is added as a faction's copy, with the quality as its "faction".
pub fn quality_fight(key: &'static str, tier: u8, size: u32, k: f64) -> QualityFight {
    let base = BlueprintDb::standard();
    // The quality unit: the standard one scaled; fought as the Directorate's copy of it, so that
    // both stand in one world.
    let id = base.id(key);
    let quality = at_quality(base.get(id), k);
    let directorate = base.find_faction("directorate").expect("the Directorate");
    let copy = base.variant(id, directorate);
    let db = base.with_unit(copy, |unit| {
        let keep = (unit.id, unit.base, unit.faction);
        *unit = quality.clone();
        (unit.id, unit.base, unit.faction) = keep;
    });
    let db = Arc::new(db);
    let standard_count = (f64::from(size) * k).round() as u32;
    assert!((f64::from(standard_count) - f64::from(size) * k).abs() < 1e-6, "{size} quality units at {k} are not a whole number of standard ones");
    let standard = [Side { unit: id, count: standard_count, tactics: Tactics::AttackMove }];
    let quality_side = [Side { unit: copy, count: size, tactics: Tactics::AttackMove }];
    let result = mirrored_on(&db, Field::new(Ground::Land, tier), &quality_side, &standard, 1.0);
    QualityFight { key, tier, size, k, score: result.score }
}

/// The `--balance-derive quality` report: the side test over sizes and tiers, k at 0.9 and 1.1.
pub fn derive_quality_report() {
    let margin = target_number("counters", "even_margin");
    println!("Quality lean: units k times the cost, health and damage a shot, against an equal cost of the Garrison Corps' (even within {margin})");
    let cases: Vec<(&'static str, u8, u32, f64)> =
        [0.9, 1.1].iter().flat_map(|&k| QUALITY_LINES.iter().flat_map(move |&(key, tier)| QUALITY_SIZES.iter().map(move |&size| (key, tier, size, k)))).collect();
    let results: Vec<QualityFight> = std::thread::scope(|scope| {
        let runs: Vec<_> = cases.iter().map(|&(key, tier, size, k)| scope.spawn(move || quality_fight(key, tier, size, k))).collect();
        runs.into_iter().map(|run| run.join().expect("a fight finishes")).collect()
    });
    for fight in &results {
        let mark = if fight.score.abs() <= margin { "ok" } else { "MISS" };
        println!("  k {:.1} {:<16} T{} {:>3} against {:>3}  score {:+.3}  {mark}", fight.k, fight.key, fight.tier, fight.size, (f64::from(fight.size) * fight.k).round(), fight.score);
    }
    println!("All even: {}", results.iter().all(|fight| fight.score.abs() <= margin));
}

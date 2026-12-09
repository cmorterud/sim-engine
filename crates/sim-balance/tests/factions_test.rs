//! Fights between factions (`data/factions.toml`, `[factions]` in data/balance_targets.toml): no
//! faction is better at any tier (the design owner's rule, 2026-12-05). Each named force against
//! an equal cost of the same force of every other faction comes out even, and each faction's own
//! line units fight each other at the tier's pace. `--balance-derive factions` prints them all.

use std::sync::Arc;

use sim_balance::factions::{all_fights, all_hold, db_at_spread, pace_range};
use sim_balance::balance::target_number;
use sim_core::sim::blueprints::BlueprintDb;

#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn no_faction_is_better_at_any_tier_and_every_line_keeps_its_pace() {
    let db = Arc::new(BlueprintDb::standard());
    let (between, mirrors) = all_fights(&db);
    let margin = target_number("counters", "even_margin");
    let mut misses = Vec::new();
    for fight in &between {
        if fight.score.abs() > margin {
            misses.push(format!("{} T{}: {} against {} scores {:+.3}", fight.fight.force, fight.fight.tier, db.faction(fight.first).key, db.faction(fight.second).key, fight.score));
        }
    }
    for fight in &mirrors {
        let (low, high) = pace_range(fight.fight.tier);
        if !(low..=high).contains(&fight.seconds) {
            misses.push(format!("{} T{}: {} against itself takes {:.1} s, outside [{low}, {high}]", fight.fight.force, fight.fight.tier, db.faction(fight.first).key, fight.seconds));
        }
    }
    assert!(misses.is_empty(), "fights between factions that miss:\n{}", misses.join("\n"));
}

/// The cap written down in data/factions.toml: 0.10 either side of 1 holds, and the next spread
/// tried, 0.15, does not. If this changes, so does the cap: say so there.
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn the_cap_is_a_tenth_either_side() {
    let at = |spread: u32| {
        let db = Arc::new(db_at_spread(spread));
        let (between, mirrors) = all_fights(&db);
        all_hold(&between, &mirrors)
    };
    assert!(at(100), "0.10 either side no longer holds");
    assert!(!at(150), "0.15 either side holds now: the cap in data/factions.toml can go up");
}

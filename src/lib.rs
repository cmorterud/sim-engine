//! Deterministic high-scale RTS simulation engine. See `SPECIFICATION.md`.
//!
//! The simulation itself lives in `crates/sim-core` and is re-exported here, so `sim_engine::sim`
//! and `crate::sim` keep working. The balance tooling lives in `crates/sim-balance`, re-exported
//! the same way.

pub use sim_core::{ai, ai_strategy, campaign, fuzz, invariants, math, replay, sim};
pub use sim_balance::{balance, experimentals, factions, fuzz_runs, price_list, set_pieces, soak, stat_sources};

pub mod audio;
pub mod campaign_panel;
pub mod game_menu;
pub mod driver;
pub mod hud;
pub mod icons;
pub mod input;
pub mod match_summary;
pub mod minimap;
pub mod observer;
pub mod player_colors;
pub mod render;
pub mod replay_vault;
pub mod net;
pub mod scenario_page;
pub mod settings;
pub mod sim_worker;
pub mod site;
pub mod tutorial;
pub mod ui;
pub mod unit_database;
pub mod world_tally;

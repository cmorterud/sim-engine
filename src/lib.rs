//! Deterministic high-scale RTS simulation engine. See `SPECIFICATION.md`.
//!
//! The simulation itself lives in `crates/sim-core` and is re-exported here, so `sim_engine::sim`
//! and `crate::sim` keep working.

pub use sim_core::{ai, ai_strategy, campaign, math, replay, sim};

pub mod audio;
pub mod balance;
pub mod campaign_panel;
pub mod driver;
pub mod experimentals;
pub mod hud;
pub mod icons;
pub mod input;
pub mod minimap;
pub mod observer;
pub mod player_colors;
pub mod price_list;
pub mod render;
pub mod net;
pub mod scenario_page;
pub mod set_pieces;
pub mod sim_worker;
pub mod soak;
pub mod stat_sources;
pub mod tutorial;
pub mod ui;
pub mod unit_database;

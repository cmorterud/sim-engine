//! The deterministic simulation core: everything that decides what happens in a match. The game
//! crate (the repository root) draws it, plays it and takes input for it. See `SPECIFICATION.md`.

pub mod ai;
pub mod ai_strategy;
pub mod campaign;
pub mod math;
pub mod replay;
pub mod sim;

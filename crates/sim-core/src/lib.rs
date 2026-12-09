//! The deterministic simulation core: everything that decides what happens in a match. The game
//! crate (the repository root) draws it, plays it and takes input for it. See `SPECIFICATION.md`.

// No floating-point arithmetic anywhere in the simulation (SPECIFICATION.md §4.1): it can round
// differently across CPUs and compilers. Each module used to opt in on its own.
#![deny(clippy::float_arithmetic)]

pub mod ai;
pub mod ai_strategy;
pub mod campaign;
pub mod fuzz;
pub mod invariants;
pub mod math;
pub mod replay;
pub mod sim;

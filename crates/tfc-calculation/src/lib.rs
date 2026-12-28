//! Rust re-implementation of the TypeScript calculation engine
//! (`src/services/calculation`). This crate currently covers the input
//! normalization, validation, chunk-splitting and per-component knapsack DP
//! stages; the combinatorial search, strategies and the WASM boundary arrive
//! with the dependent units.
//!
//! # Status model
//!
//! [`CalculationStatus`] replaces the TypeScript `OutputCode` plus
//! `statusContext` pair: each variant carries its own context data (the
//! offending component, the measured shortfall) instead of a preformatted
//! string. The user-facing message is recoverable through [`std::fmt::Display`],
//! which reproduces the TypeScript `statusContext` verbatim so the UI keeps
//! rendering the same text.
//!
//! At the WASM boundary the status maps onto the ordinal values of the
//! TypeScript `OutputCode` enum, which the existing UI compares against:
//!
//! | Ordinal | `CalculationStatus` variant                        | TS `OutputCode`                    |
//! |---------|------------------------------------------------------|------------------------------------|
//! | 0       | `Success`                                            | `SUCCESS`                          |
//! | 1       | `TargetMbNotPositiveInteger`, `ComponentsRequired`   | `BAD_REQUEST`                      |
//! | 2       | `InsufficientTotalMb`                                | `INSUFFICIENT_TOTAL_MB`            |
//! | 3       | `InsufficientSpecificMineralMb`                      | `INSUFFICIENT_SPECIFIC_MINERAL_MB` |
//! | 4       | `Unfeasible`                                         | `UNFEASIBLE`                       |
//!
//! That mapping is exposed as [`CalculationStatus::output_code`] and
//! [`OutputCode::ordinal`]; emitting it over the wire is the boundary's job,
//! not this crate's.

mod chunking;
mod dp;
mod error;
mod normalization;
mod validation;

pub use chunking::{Chunk, split_all_into_chunks, split_into_chunks};
pub use dp::ComponentDp;
pub use error::{CalculationStatus, OutputCode, Shortfall};
pub use normalization::{
    InventoryEntry, NormalizedComponent, NormalizedInventory, normalize_components, normalize_key,
};
pub use validation::validate_input;

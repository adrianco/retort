//! Model filter (ADR 15, R33).
//!
//! A controller's process model cannot be read directly, so this crate
//! watches proxies for it, per controller:
//! - expected effect (from the contract) against the verdict-weighted observed
//!   change from `end_action` (low-confidence samples excluded);
//! - prediction error, tested with a two-sided CUSUM (the same test as ADR 14);
//! - the eight model hazards of DESIGN.md, as flag bits in [`flags`].
//!
//! Expected effects not declared in a contract are learned as running means
//! of observed change, and marked `learned` with a lower confidence.
//! This is the cold side: `f64` arithmetic is used.
//!
//! Not implemented: a human controller's model from its declared runbook and
//! dashboard (ADR 15, version 1). The contract declares only the runbook
//! version, so there is nothing to compare against.

pub mod cusum;
pub mod flags;
pub mod tracker;

pub use cusum::TwoSidedCusum;
pub use flags::names;
pub use tracker::{Config, LearnedEffect, ModelTracker};

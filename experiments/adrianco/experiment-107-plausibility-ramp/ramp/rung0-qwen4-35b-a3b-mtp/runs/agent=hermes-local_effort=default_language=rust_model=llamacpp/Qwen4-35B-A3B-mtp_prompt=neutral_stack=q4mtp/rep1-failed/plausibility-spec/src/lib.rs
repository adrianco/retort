//! # plausibility-spec — the golden corpus (ADR 4) and spec conformance
//!
//! This crate owns the shared conformance artifact between the Rust reference
//! hot path and the native Go port:
//!
//! - [`table`]: serialisation of the threshold table (`table.json`, SPEC.md
//!   §9.3 / §7.1) — every implementation must load it identically.
//! - [`driver`]: the §8 driver contract — a strict reader for the corpus input
//!   stream (`input.jsonl`, §9.1) that runs any hot path implementation over
//!   it and renders the emitted records in the §9.2 expected-output shape.
//! - [`corpus`]: generation, verification and updating of the golden corpus
//!   plus the checked-in manifest (§9.4).
//!
//! The executable model that *generates* `expected.jsonl` is the Rust
//! reference hot path (plausibility-core) driven through the simulator's
//! record stream; SPEC.md §12 records the status of the Lean-model
//! substitution named by ADR 4. The independent Lean model (spec/lean) checks
//! the same rules separately.
//!
//! Dependency-free (std + workspace crates only), like the rest of the build.

#![forbid(unsafe_code)]

pub mod corpus;
pub mod driver;
pub mod table;

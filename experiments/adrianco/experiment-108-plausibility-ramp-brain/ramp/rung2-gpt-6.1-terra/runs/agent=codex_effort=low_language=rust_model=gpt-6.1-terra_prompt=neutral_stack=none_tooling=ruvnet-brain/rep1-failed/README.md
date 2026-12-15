# Plausibility prototype

Build with `cargo build --workspace` and test with `cargo test --workspace`.
Run `cargo run -p plausibility-sim -- --scenario delay --seed 42` (or use
`clean`). The simulator prints detection and false-positive counts.

This is an incomplete prototype, not a Collector processor or production
filter. It includes a dependency-free Rust verdict and basic per-series checks,
a bounded series table, stale notifications, advisory ladder state, and a
small deterministic three-series simulator and scorer. SPEC.md documents its
choices and current ladder limitation. The table is linearly scanned; there is
no timer wheel or concurrent threshold publication.

The complete simulator scenarios and JSONL corpus, aggregation and sampling,
Go Collector processor, C ABI, cold path and ruVector integration, control and
model filters, visualisation, formal model, and performance validation remain
to be implemented. In particular, the simulator does not yet model the full
payment topology or read scenario files. Do not rely on it for the release
acceptance claims in the design documents.

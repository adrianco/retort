# Lean model (ADR 9)

`Plausibility.lean` is checked with `lean spec/lean/Plausibility.lean` and runs with `lean --run`.

Proved: confidence bound and examples, ladder rung bound and monotonicity (escalation), reserved-bit masking,
u16 little-endian round trip, accounting identity for a kept sample plus its drop run.

Open (not proved, not removed): full state-machine model, determinism and fail-open for the whole machine,
flag soundness/completeness and "no hidden hazards" over streams, summary exactness, executable producing
`expected.jsonl`. These are covered meanwhile by the Rust property tests (`plausibility-sim/tests/properties.rs`)
and the Rust/Go differential harness. Kani is intentionally not used; loom checks wait on the lock-free table swap.

# 9. Formal verification of the hot path

Status: accepted · 10 December 2026

## Context

The filter's value depends on properties that fail in edge cases: never hiding a hazard, never losing count, never dropping a sample, and identical behaviour across languages. AWS Cedar showed the pattern of a Lean model with proofs plus differential testing of production code against it.

## Decision

- `spec/lean` holds a Lean 4 executable model of the hot-path specification. It is the tie-breaker between the prose specification and the implementations.
- Proved in Lean: accounting, fail-open, determinism, flag soundness and completeness, no hidden hazards, summary exactness. Properties not yet proved are listed in `spec/lean/README.md` as open, never removed.
- The Lean model is compiled to a native executable used for the golden corpus and differential tests (ADR 4).
- Kani proves that Rust `observe`, `tick` and `flush` cannot panic, overflow or index out of bounds for bounded inputs.
- loom checks the threshold-table swap and the series table under all interleavings.
- The Go implementation is covered by differential testing and the race detector.

## Consequences

The model costs about as much effort as the Rust core. It must be kept in step with the specification, which is the point: a change to behaviour starts as a change to the model.

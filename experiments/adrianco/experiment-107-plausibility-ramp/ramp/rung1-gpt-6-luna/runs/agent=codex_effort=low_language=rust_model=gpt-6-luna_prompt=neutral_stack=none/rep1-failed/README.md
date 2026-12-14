# Plausibility

This workspace contains the dependency-free Rust hot-path reference (`plausibility-core`), deterministic simulator/scorer (`plausibility-sim`), and cold-path primitives. `SPEC.md` records the fixed wire format and defaults selected for underspecified values.

## Build and test

```sh
cargo build --workspace
cargo test --workspace
```

The hot path itself has no crate dependencies and allocates its fixed-capacity state table at construction; `observe` performs no per-sample allocation.

## Simulator

```sh
cargo run -p plausibility-sim -- all 42
cargo run -p plausibility-sim -- delayed 42
```

Scenario names are the ten hazard names listed by `plausibility-sim -- all`. The library exposes deterministic JSONL input generation, ground truth and scoring. Tests cover determinism, the wire record, bounded fail-open behavior, hot checks, cold expiry, and scenario scoring.

The Go native port is in `go/core`; the `plausibility-memory` crate supplies dependency-free cold-path building blocks. No Kani harness or invocation is included.

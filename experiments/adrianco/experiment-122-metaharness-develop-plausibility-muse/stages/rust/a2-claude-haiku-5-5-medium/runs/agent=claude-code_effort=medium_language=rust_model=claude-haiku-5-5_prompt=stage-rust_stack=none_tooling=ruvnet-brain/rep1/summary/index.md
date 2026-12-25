# Summary: a2-claude-haiku-5-5-medium · rep 1

- **Shape:** Rust Cargo workspace implementing the Plausibility hot-path filter (no-dep, no-alloc) plus a deterministic discrete-event simulator, golden corpus and scorer. Stage 1 of 3 (Rust milestones 1–2 only).
- **Structure:** 3 crates, 25 source files, 5 integration test files + inline unit tests (61 `#[test]`s total), 1 benchmark.
- **Interfaces:** library API (`Filter::observe/tick/retire/flush`, 16-byte `Verdict`, versioned `Table`), a JSON Lines stream codec, and a `plausibility-sim` CLI (`run` / `scenarios` / `score` / `corpus verify|update`).
- **Notable:** hot path is dependency-free and allocation-free in steady state (verified by a counting-allocator test); clusters (ADR 20), spike ladder (ADR 6) and cold-path UNCHECKED handling all implemented; Go port, FFI, Lean and cold-path service correctly deferred to later stages per the `stage-rust` prompt.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

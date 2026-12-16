# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| crates/plausibility-core/src/lib.rs | Crate root; re-exports and `series_id` (FNV-1a) | `series_id()` |
| crates/plausibility-core/src/verdict.rs | 16-byte verdict record, flag bits, penalties, confidence | `Verdict`, `flags`, `Action`, `Rung`, `confidence()` |
| crates/plausibility-core/src/filter.rs | Hot path state machine: `observe`/`tick`/`flush`, checks, ladder, bounded state, timer wheel | `Filter`, `Sample`, `Record`, `Sink`, `Stats` |
| crates/plausibility-core/src/table.rs | Threshold tables and per-series config, budget derivation | `ThresholdTable`, `SeriesConfig`, `Kind`, `ColdMode` |
| crates/plausibility-core/src/sketch.rs | Bit-indexed quantile sketch (16 slots) | `Sketch`, `key()`, `bucket_lower()` |
| crates/plausibility-core/tests/hot_path.rs | Per-hazard, ladder, cap, cold-expiry, property tests | 14 test functions |
| crates/plausibility-core/tests/no_alloc.rs | Counting allocator proves no per-sample alloc | 1 test function |
| crates/plausibility-core/benches/latency.rs | p50/p99 observe latency at 100k series | `main()` |
| crates/plausibility-sim/src/lib.rs | Sim crate root | module re-exports |
| crates/plausibility-sim/src/rng.rs | In-crate SplitMix64 + xoshiro256** PRNG | `Rng`, `SplitMix64` |
| crates/plausibility-sim/src/scenario.rs | TOML scenario + injection model, glob matcher, Hazard enum | `Scenario`, `Injection`, `Hazard`, `glob()` |
| crates/plausibility-sim/src/sim.rs | Discrete-event three-zone simulator, ground truth, injectors | `simulate()`, `model_series()`, `Truth`, `SimOutput` |
| crates/plausibility-sim/src/jsonl.rs | JSON Lines input/output, run_stream, record diff/compare | `InputLine`, `run_stream()`, `record_diff()`, `compare_records()` |
| crates/plausibility-sim/src/score.rs | Scorer: detection rate, FP rate, time-to-detect | `score()`, `Score`, `InjectionScore` |
| crates/plausibility-sim/src/corpus.rs | Golden corpus manifest generate/verify with SHA-256 | `update()`, `verify()`, `generate()`, `Row` |
| crates/plausibility-sim/src/sha256.rs | In-crate SHA-256 for manifest hashing | `sha256_hex()` |
| crates/plausibility-sim/src/main.rs | CLI: run/all/generate/filter/score/compare/corpus | `main()` |
| crates/plausibility-sim/tests/sim.rs | Determinism, round-trip, detection, corpus verify | 8 test functions |

# Modules

## `crates/plausibility-core` (hot path, no dependencies)

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/lib.rs | Crate root; re-exports the public modules | `verdict`, `filter`, `sketch`, `table`, `config` |
| src/verdict.rs | 16-byte little-endian verdict, flag bits, confidence penalty table | `Verdict`, `flag::*`, `action::*`, `confidence()`, `FORMAT_VERSION` |
| src/filter.rs | The hot path: `observe`, `tick`, staleness, spike ladder, accounting | `Filter`, `Sample`, `Record`, `Kind`, `Sink`, `Stats` |
| src/sketch.rs | Fixed-capacity bucket sketch keyed on IEEE-754 exponent/mantissa bits | `Sketch`, `SKETCH_CAP`, `key_of`, `value_of`, `quantile` |
| src/table.rs | Immutable versioned threshold tables; cluster→representative resolution | `Table`, `TableSpec`, `Entry`, `Resolved`, `TableError` |
| src/config.rs | Per-series and engine configuration with validation | `SeriesConfig`, `EngineConfig`, `ConfigError` |
| src/hash.rs | Small FNV-style id map used on the hot path | `IdMap` |
| examples/bench.rs | Per-sample `observe` latency benchmark (mean/p50/p99/p99.9/max) | `main` |
| tests/hot_path.rs | 57 hot-path behaviour tests (checks, ladder, clusters, staleness) | test fns |
| tests/accounting.rs | 10 tests: suppression counts, 1+suppressed == inputs | test fns |
| tests/alloc.rs | 2 tests: no per-sample allocation | test fns |

## `crates/plausibility-sim` (simulator, scorer, corpus; CLI)

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/lib.rs | Crate root; re-exports simulator modules | module re-exports |
| src/rng.rs | In-crate SplitMix64-seeded xoshiro256** PRNG (no `rand`) | `Rng::new`, `next_u64`, `unit`, `below` |
| src/scenario.rs | TOML scenario parsing: series specs, injections, load | `Scenario`, `SeriesSpec`, `InjectionSpec` |
| src/topology.rs | Payment topology (4 components × zones a,b,c), observability path, controllers, declared graph | `payment_series()`, `declared()`, `ZONES`, `CHAIN` |
| src/telemetry.rs | Correlated logs + traces stream (`telemetry.jsonl`), pure function of scenario | `telemetry()` |
| src/generate.rs | Discrete-event generator, ten hazard injectors, ground-truth log | `generate()`, `Hazard`, `Injection` |
| src/runner.rs | Drives the Rust core over an input stream to produce expected output | `run()` |
| src/score.rs | Detection rate, false-positive rate, median time-to-detect per hazard | `score()`, `Report`, `HazardScore` |
| src/codec.rs | JSON Lines encode/decode (NaN/±Inf, decimal-string ids > 2^53) | `encode_*`, `decode_*` |
| src/corpus.rs | Golden-corpus generate + verify against a sha256 manifest | `update()`, `verify()` |
| src/bin/plausibility-sim.rs | CLI: `gen`, `run`, `score`, `score-all`, `corpus update/verify` | `main` |
| tests/sim.rs | 21 tests: generator determinism, ground truth, scorer, committed corpus | test fns |
| tests/topology.rs | 15 tests: payment topology, declared graph, spans, cluster flood fixture, sketch | test fns |

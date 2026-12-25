# Modules

## crate `plausibility-core` (hot path, no dependencies)

| Path | Purpose | Entry points |
|------|---------|--------------|
| crates/plausibility-core/src/lib.rs | Crate root, re-exports | `Filter`, `Verdict`, `Sample`, `Record`, `flags` |
| crates/plausibility-core/src/verdict.rs | 16-byte verdict, flag bits, confidence penalty table | `Verdict`, `flags`, `action`, `PENALTY`, `confidence_for()` |
| crates/plausibility-core/src/filter.rs | Hot-path state machine: 7 checks, spike ladder, deadline heap, cap | `Filter`, `Filter::observe()`, `tick()`, `retire()`, `flush()`, `Stats` |
| crates/plausibility-core/src/config.rs | Versioned immutable threshold tables + cluster rep map | `Params`, `SeriesConfig`, `Table`, `TableBuilder` |
| crates/plausibility-core/src/sketch.rs | Bounded 16-bucket quantile sketch from float bits (no log) | `Sketch`, `key_of()`, `bucket_value()`, `quantile()` |
| crates/plausibility-core/src/record.rs | Input `Sample` and output `Record`/`RecordKind`, `Sink` trait | `Sample`, `Record`, `RecordKind`, `Sink`, `VecSink` |
| crates/plausibility-core/src/hash.rs | Minimal FNV-style map so the crate needs no deps | `FastMap` |
| crates/plausibility-core/benches/observe.rs | Per-sample latency benchmark (mean/p50/p99/p99.9) | `main()` |
| crates/plausibility-core/tests/hot_path.rs | Behaviour tests for every check, ladder, retire, cap | 20+ test fns |
| crates/plausibility-core/tests/properties.rs | Randomised invariant tests over 400 streams | accounting / reserved-bits / confidence / suppression |
| crates/plausibility-core/tests/no_alloc.rs | Zero-allocation steady-state test via counting allocator | `steady_state_observe_does_not_allocate` |

## crate `plausibility-stream` (JSON Lines codec, ADR 4)

| Path | Purpose | Entry points |
|------|---------|--------------|
| crates/plausibility-stream/src/lib.rs | Encode/decode stream items and records; NaN/±Inf strings, >2^53 ids as decimal strings; drive a filter | `StreamItem`, `OutRecord`, `format_item()`, `parse_item()`, `format_record()`, `parse_record()`, `apply()`, `run_lines()` |

## crate `plausibility-sim` (simulator, corpus, scorer, CLI)

| Path | Purpose | Entry points |
|------|---------|--------------|
| crates/plausibility-sim/src/lib.rs | Crate root | module re-exports |
| crates/plausibility-sim/src/prng.rs | In-crate SplitMix64 → xoshiro256** PRNG (not `rand`) | `SplitMix64`, `Xoshiro256` |
| crates/plausibility-sim/src/des.rs | Discrete-event priority queue ordered by (time, sequence) | `Queue`, `Kind`, `schedule()`, `pop()` |
| crates/plausibility-sim/src/model.rs | Three-zone (a/b/c) payment topology truth signals | `Model`, `series_id()`, `series_config()`, `table()`, `SIGNALS` |
| crates/plausibility-sim/src/hazards.rs | The ten hazards, their numbers and flag bits | `Hazard`, `ALL` |
| crates/plausibility-sim/src/scenario.rs | TOML scenario loader + sha256 | `Scenario`, `Injection`, `load()`, `sha256_hex()`, `S` |
| crates/plausibility-sim/src/generate.rs | Injectors for all 10 hazards; emits stream + ground truth | `generate()`, `ground_truth()`, `GroundTruth`, `Generated` |
| crates/plausibility-sim/src/pipeline.rs | Run a scenario through the reference core end to end | `run_scenario()` |
| crates/plausibility-sim/src/score.rs | Detection rate, false-positive rate, time-to-detect | `score()`, `render()`, `Report`, `Outcome` |
| crates/plausibility-sim/src/corpus.rs | Golden corpus: build / update / verify against hash manifest | `update()`, `verify()`, `Row`, `render_manifest()`, `parse_manifest()` |
| crates/plausibility-sim/src/main.rs | CLI entry point | `main()` (`run`/`scenarios`/`score`/`corpus`) |
| crates/plausibility-sim/tests/scenarios.rs | Every scenario meets its expectation; determinism | `every_scenario_meets_its_expectation`, `the_same_scenario_generates_identical_bytes` |
| crates/plausibility-sim/tests/corpus.rs | Golden corpus matches manifest | `golden_corpus_matches_its_manifest` |

Non-source, kept for context: `SPEC.md` (hot-path spec written by the agent), `README.md`, `scenarios/*.toml` (11), `corpus/<scenario>/*.jsonl` + `corpus/manifest.tsv`, `docs/` (seed PRFAQ/DESIGN/ADRs).

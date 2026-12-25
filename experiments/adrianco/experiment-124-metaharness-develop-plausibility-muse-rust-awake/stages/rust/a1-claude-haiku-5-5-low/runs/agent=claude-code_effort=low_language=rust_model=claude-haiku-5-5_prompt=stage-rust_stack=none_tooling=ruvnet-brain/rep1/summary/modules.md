# Modules

## crate `plausibility-core` (zero external dependencies)

| Path | Purpose | Entry points |
|------|---------|--------------|
| crates/plausibility-core/src/lib.rs | Crate root, re-exports | `Filter`, `Verdict`, `Config`, `ThresholdTable`, `Record` |
| crates/plausibility-core/src/verdict.rs | 16-byte LE verdict, flag bits, penalty/confidence | `Verdict`, `Action`, `penalty()`, `confidence_for_flags()`, `FLAG_*` |
| crates/plausibility-core/src/filter.rs | Hot path: fixed series table, 7 checks, spike ladder, staleness, clusters | `Filter::observe/observe_into`, `tick`, `flush`, `retire`, `publish`, `process_line` |
| crates/plausibility-core/src/config.rs | Per-series threshold config + JSON (de)serialize | `Config`, `Config::from_json/to_json` |
| crates/plausibility-core/src/table.rs | Versioned threshold table, cluster rep map | `ThresholdTable`, `rep()`, `resolve()`, `table_from_json/to_json` |
| crates/plausibility-core/src/record.rs | Output record model + JSON (value/dedup/summary) | `Record`, `RecordKind`, `Summary`, `record_from_json/to_json` |
| crates/plausibility-core/src/sample.rs | Input sample model | `Sample`, `Sample::from_json` |
| crates/plausibility-core/src/json.rs | Hand-rolled zero-dep JSON parser/serializer, ADR 4 f64 encoding | `parse()`, `format_f64_json()`, `parse_special_f64()` |
| crates/plausibility-core/examples/latency.rs | Per-sample `observe` latency probe (p50/p99) | `main()` |
| crates/plausibility-core/tests/hot_path.rs | Integration tests for every check, ladder, clusters, cold flags | 18 test functions |

## crate `plausibility-sim` (serde, serde_json, sha2, toml)

| Path | Purpose | Entry points |
|------|---------|--------------|
| crates/plausibility-sim/src/lib.rs | Crate root | module re-exports |
| crates/plausibility-sim/src/main.rs | CLI: gen / gen-all / verify / score | `main()` |
| crates/plausibility-sim/src/scenario.rs | TOML scenario schema + loader + validation | `Scenario`, `Load`, `Injection`, `load_dir/load_file/from_toml` |
| crates/plausibility-sim/src/model.rs | 3-zone payment model, diurnal load, observability path, controllers, scheduler | `simulate()`, `series_defs()`, `make_table()`, `Scheduler`, `topology_json()` |
| crates/plausibility-sim/src/hazards.rs | Ten-hazard catalogue, injector effects, ground-truth records | `HAZARDS`, `Effect`, `effect_for()`, `truth_json()` |
| crates/plausibility-sim/src/rng.rs | In-crate SplitMix64 + xoshiro256**, FNV-1a | `SplitMix64`, `Xoshiro256StarStar`, `fnv1a_64()` |
| crates/plausibility-sim/src/score.rs | ADR-12 scorer: detection/FP/time-to-detect; runs hot path | `run_filter()`, `score()` |
| crates/plausibility-sim/src/corpus.rs | Golden corpus generation + SHA-256 manifest + verify | `gen_to()`, `gen_all()`, `verify()` |
| crates/plausibility-sim/tests/sim.rs | Integration tests for scenarios, model, scorer, corpus | 19 test functions |

Non-source assets: `SPEC.md` (hot-path spec), `README.md`, `scenarios/*.toml` (11), `corpus/<scenario>/` (11 dirs + manifest.csv), `docs/` (seed PRFAQ/DESIGN/ADRs, pre-existing).

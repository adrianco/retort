# Modules

## Go — added/owned by this stage (milestone 3)

| Path | Purpose | Entry points |
|------|---------|--------------|
| go/core/verdict.go | Flag bits, 16-byte verdict wire format, confidence penalties | `Verdict`, `Confidence()`, flag consts |
| go/core/filter.go | The hot-path filter: observe/tick/flush, seven checks, spike ladder, bounded series table | `Filter`, `Sample`, `Record`, `NewFilter()`, `Observe`, `Tick`, `Flush`, `Register`, `Contains` |
| go/core/arith.go | Integer EWMA / power-of-two-shift arithmetic helpers | arithmetic helpers |
| go/core/sketch.go | Bucketed summary sketch (exponent/mantissa indexed) | `Sketch` |
| go/core/table.go | Versioned threshold table + per-series config | `ThresholdTable` |
| go/core/jsonl.go | JSON Lines input parser + record encoder (NaN/Inf, big series ids) | `ParseInput`, `ParseRecord`, `RecordJSON`, `Replay` |
| go/core/compare.go | Field-by-field record comparison (floats by bit pattern) | `RecordDiff`, `CompareRecords`, `sameFloat` |
| go/core/cmd/plausibility-go/main.go | CLI running the Go hot path over a JSONL stream | `main`, `filter` subcommand |
| go/processor/plausibilityprocessor/processor.go | OTel Collector metrics processor wrapping `core.Filter`; emits verdicts as OTLP attributes | `hotProcessor`, `consume`, `shutdown`, `emit` |
| go/processor/plausibilityprocessor/config.go | Processor config (max_series, window, intervals, budgets) | `Config`, `Validate` |
| go/processor/plausibilityprocessor/factory.go | Collector processor factory registration | `NewFactory` |

## Go — tests

| Path | Purpose | Entry points |
|------|---------|--------------|
| go/core/core_test.go | Unit + property tests of the Go hot path | 21 test functions |
| go/core/corpus_test.go | Golden-corpus conformance vs. Rust `expected.jsonl` | `TestGoldenCorpus` |
| go/processor/plausibilityprocessor/processor_test.go | Processor behaviour (clean/NaN/burst/missing/config/factory) | 6 test functions |

## Rust — seed (milestones 1–2, unchanged this stage)

| Path | Purpose | Entry points |
|------|---------|--------------|
| crates/plausibility-core/src/verdict.rs | Reference verdict format and confidence | `Verdict` |
| crates/plausibility-core/src/filter.rs | Reference hot path (seven checks, ladder, bounded state) | `Filter`, `observe`, `tick`, `flush` |
| crates/plausibility-core/src/sketch.rs | Summary sketch | `Sketch` |
| crates/plausibility-core/src/table.rs | Versioned threshold table | `ThresholdTable` |
| crates/plausibility-core/benches/latency.rs | Per-sample `observe` latency benchmark (R22) | `latency` bench |
| crates/plausibility-core/tests/{hot_path,no_alloc}.rs | Hazard + no-allocation tests | test fns |
| crates/plausibility-sim/src/sim.rs | Deterministic discrete-event simulator | `Sim` |
| crates/plausibility-sim/src/rng.rs | In-crate SplitMix64-seeded xoshiro256** PRNG | `Rng` |
| crates/plausibility-sim/src/{scenario,score,corpus,jsonl,sha256}.rs | Scenario loader, scorer, corpus tooling, JSONL, hashing | — |
| crates/plausibility-sim/src/main.rs | `plausibility-sim` CLI | run/generate/filter/score/compare/corpus |

## Data

| Path | Purpose |
|------|---------|
| scenarios/*.toml | 11 single-hazard + clean scenarios (R6) |
| corpus/<scenario>/{input,expected,ground_truth}.jsonl | Golden corpus (gitignored, materialised in archive) |
| corpus/manifest.tsv | Golden corpus hashes + record counts (R21) |
| SPEC.md | Normative verdict format, checks, ladder, penalties, defaults (R2, R3) |
| docs/ | Seed design docs (PRFAQ, DESIGN, ADRs 1–16) |

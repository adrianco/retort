# Modules

## Rust: `crates/plausibility-core` (dependency-free reference hot path)

| Path | Purpose | Entry points |
|------|---------|--------------|
| crates/plausibility-core/src/lib.rs | Crate root; re-exports and the FNV-1a series id | `series_id()`, re-exports |
| crates/plausibility-core/src/verdict.rs | 16-byte verdict record, flag bits, actions, rungs, confidence | `Verdict`, `Action`, `Rung`, `flags`, `confidence()`, `DEFAULT_PENALTIES`, `FORMAT_VERSION` |
| crates/plausibility-core/src/table.rs | Threshold table and per-series config | `ThresholdTable`, `SeriesConfig`, `Kind`, `ColdMode` |
| crates/plausibility-core/src/sketch.rs | Fixed 16-slot bit-indexed quantile sketch | `Sketch`, `key()`, `bucket_lower()`, `SKETCH_SLOTS` |
| crates/plausibility-core/src/filter.rs | Hot-path state machine: observe/tick/flush, spike ladder, timer wheel | `Filter`, `Sample`, `Record`, `RecordKind`, `Sink`, `Stats` |
| crates/plausibility-core/tests/hot_path.rs | Hot-path behaviour tests | 15 test functions |
| crates/plausibility-core/tests/no_alloc.rs | Asserts no per-sample allocation | 1 test function |
| crates/plausibility-core/benches/latency.rs | Per-sample latency benchmark | bench harness |

## Rust: `crates/plausibility-sim` (simulator, stream format, scorer, corpus)

| Path | Purpose | Entry points |
|------|---------|--------------|
| crates/plausibility-sim/src/lib.rs | Crate root; module declarations | module re-exports |
| crates/plausibility-sim/src/main.rs | CLI: run/all/generate/filter/score/compare/corpus | `main()` |
| crates/plausibility-sim/src/scenario.rs | TOML scenario files and hazard definitions | `Scenario`, `Injection`, `Hazard`, `glob()` |
| crates/plausibility-sim/src/sim.rs | Deterministic 3-zone payment-system simulator and ground truth | `simulate()`, `Truth`, `SimOutput`, `model_series()`, `input_text()`, `truth_text()` |
| crates/plausibility-sim/src/score.rs | Scores verdicts against ground truth | `score()`, `Score`, `InjectionScore` |
| crates/plausibility-sim/src/jsonl.rs | JSON Lines input/output parse+emit, run_stream, record diffing | `run_stream()`, `record_json()`, `parse_record()`, `compare_records()`, `InputLine` |
| crates/plausibility-sim/src/corpus.rs | Golden-corpus manifest generate/hash/verify | `generate()`, `update()`, `verify()`, `read_manifest()`, `Row` |
| crates/plausibility-sim/src/rng.rs | SplitMix64 + xoshiro256** deterministic RNG | `Rng`, `SplitMix64` |
| crates/plausibility-sim/src/sha256.rs | Minimal SHA-256 for manifest hashing | `sha256()`, `sha256_hex()`, `hex()` |
| crates/plausibility-sim/tests/sim.rs | Simulator/scorer tests | 8 test functions |

## Go: `go/core` (native hot-path port)

| Path | Purpose | Entry points |
|------|---------|--------------|
| go/core/verdict.go | 16-byte verdict encode/decode, flags, actions, rungs, confidence | `Verdict`, `Action`, `Rung`, `Confidence()`, `DecodeVerdict()`, `FlagNames`, `DefaultPenalties` |
| go/core/table.go | Threshold table and series config | `Table`, `SeriesConfig`, `Kind`, `ColdMode`, `DefaultTable()`, `DefaultSeriesConfig()` |
| go/core/sketch.go | 16-slot quantile sketch | `Sketch`, `SketchKey()`, `SketchSlots` |
| go/core/filter.go | Hot-path state machine (binary-heap timer): Observe/Tick/Flush | `Filter`, `NewFilter()`, `Sample`, `Record`, `RecordKind`, `Sink`, `Stats` |
| go/core/util.go | Saturating integer math, FNV-1a series id | `SeriesID()`, saturating helpers |
| go/core/internal/stream/stream.go | JSON Lines read/write, Run over a stream, record diff | `ReadInput()`, `Run()`, `WriteRecords()`, `ParseRecords()`, `CompareRecords()`, `Input` |
| go/core/cmd/plausibility-filter/main.go | CLI reference runner matching Rust `sim filter` | `main()` |
| go/core/hot_path_test.go | Hot-path behaviour tests | 16 test functions |
| go/core/unit_test.go | Verdict/sketch/table unit tests | 11 test functions |
| go/core/corpus_test.go | Golden-corpus conformance vs Rust | 2 test functions |
| go/core/differential_test.go | Rust/Go differential test | 1 test function |
| go/core/bench_test.go | Per-sample benchmark | 1 benchmark |

## Go: `go/processor` (OpenTelemetry Collector processor)

| Path | Purpose | Entry points |
|------|---------|--------------|
| go/processor/factory.go | Collector processor factory registration | `NewFactory()`, `TypeStr` |
| go/processor/config.go | Processor config + validation | `Config`, `Validate()` |
| go/processor/processor.go | Metrics processor: judges OTLP data points, emits verdict attributes | `plausibilityProcessor`, `ConsumeMetrics()`, `Start()`, `Shutdown()` |
| go/processor/processor_test.go | Processor tests | 11 test functions |

Non-source files present at the run root: `SPEC.md`, `README.md`, `docs/` (PRFAQ, DESIGN, 16 ADRs), `scenarios/*.toml` (11 scenarios), `corpus/` (generated golden fixtures), `Cargo.toml`/`Cargo.lock`, `go.mod`/`go.sum`. Build artifacts (`target/`) excluded.

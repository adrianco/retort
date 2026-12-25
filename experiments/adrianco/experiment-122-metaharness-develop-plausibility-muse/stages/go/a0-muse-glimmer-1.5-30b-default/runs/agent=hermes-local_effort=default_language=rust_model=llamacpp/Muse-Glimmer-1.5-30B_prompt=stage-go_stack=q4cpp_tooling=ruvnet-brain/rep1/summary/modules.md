# Modules

## Surface

The task is the "Plausibility" observability filter described in `docs/` (PRFAQ, DESIGN, ADRs 1-21). It judges each incoming metric/log sample against ten hazards (missing, zeroed, overflow, corrupt, out-of-order, too-rapid, infrequent, delayed, coordination, degradation), emitting a fixed 16-byte verdict and spending a shrinking output budget via a four-rung "spike ladder" (pass -> dedup runs -> summarise -> sample). This replicate is the `stage-go` session: it carries forward the Rust hot path (`plausibility-core`), the deterministic simulator (`plausibility-sim`) and the JSON-lines codec (`plausibility-stream`), and adds a native Go port (`go/core`, `go/stream`) wired into an OpenTelemetry Collector processor (`go/processor`) that must produce byte-identical verdicts to the Rust core on the shared golden corpus.

## Rust crates

| Path | Purpose | Entry points |
|------|---------|--------------|
| crates/plausibility-core/src/lib.rs | Crate root; re-exports the hot-path API | `Params`, `Table`, `Filter`, `Record`, `Sample`, `Sink`, `Verdict`, `flags`, `action` |
| crates/plausibility-core/src/filter.rs | Hot-path state machine: 7 checks, spike ladder, deadline heap, per-series slots | `Filter`, `Filter::observe`, `tick`, `retire`, `flush`, `install_table`, `Stats` |
| crates/plausibility-core/src/verdict.rs | 16-byte verdict, flag bits, confidence penalty table | `Verdict`, `flags`, `action`, `PENALTY`, `confidence_for`, `FORMAT_VERSION` |
| crates/plausibility-core/src/record.rs | Input samples and fixed-size output records | `Sample`, `Record`, `RecordKind`, `Sink`, `VecSink` |
| crates/plausibility-core/src/config.rs | Immutable versioned threshold tables + validation | `Params`, `SeriesConfig`, `Table`, `TableBuilder`, `TableError` |
| crates/plausibility-core/src/sketch.rs | Bounded 16-bucket quantile sketch for summary records | `Sketch`, `key_of`, `bucket_value`, `add`, `quantile` |
| crates/plausibility-core/src/hash.rs | Deterministic no-seed hasher for hot-path maps | `IdHasher`, `FastMap` |
| crates/plausibility-core/benches/observe.rs | Hot-path latency/allocation benchmark (no deps) | `main`, `bench`, `workload` |
| crates/plausibility-core/tests/hot_path.rs | Hot-path behaviour tests | 35 `fn` |
| crates/plausibility-core/tests/no_alloc.rs | Steady-state no-allocation assertions | 5 `fn` |
| crates/plausibility-core/tests/properties.rs | Property tests (flag soundness, round-trips) | 10 `fn` |
| crates/plausibility-stream/src/lib.rs | JSON-lines codec feeding/reading the filter (ADR 4) | `StreamItem`, `format_item`, `parse_item`, `format_record`, `parse_record`, `OutRecord`, `apply`, `run_lines` |
| crates/plausibility-sim/src/lib.rs | Simulator crate root | modules `corpus`, `des`, `generate`, `hazards`, `model`, `pipeline`, `prng`, `scenario`, `score` |
| crates/plausibility-sim/src/main.rs | CLI: `run`, `scenarios`, `score`, `corpus update/verify` | `main` |
| crates/plausibility-sim/src/model.rs | Three-zone model system + per-series config/table | `Model::build`, `series_id`, `series_config`, `table`, `TOTAL_SIGNALS` |
| crates/plausibility-sim/src/hazards.rs | The ten hazards and their flag bits | `Hazard`, `ALL`, `parse`, `flag`, `hot_checkable` |
| crates/plausibility-sim/src/generate.rs | DES loop producing input stream + ground truth | `generate`, `GroundTruth`, `GRACE_NS` |
| crates/plausibility-sim/src/scenario.rs | TOML scenario loader (seed, duration, injections) | `Scenario`, `Injection`, `load` |
| crates/plausibility-sim/src/des.rs | Discrete-event queue over integer ns | `Queue`, `Event`, `Kind` |
| crates/plausibility-sim/src/prng.rs | SplitMix64 + xoshiro256** PRNG | `SplitMix64`, `Xoshiro256` |
| crates/plausibility-sim/src/pipeline.rs | Runs a scenario through the core and scores it | `run_scenario`, `Run` |
| crates/plausibility-sim/src/score.rs | Scores verdicts vs ground truth (detect/TTD/FP) | `score`, `render`, `Report`, `Outcome` |
| crates/plausibility-sim/src/corpus.rs | Golden-corpus generation + SHA-256 manifest | `update`, `verify`, `build`, `render_manifest`, `parse_manifest`, `Row` |
| crates/plausibility-sim/tests/corpus.rs | Corpus verify test | 2 `fn` |
| crates/plausibility-sim/tests/scenarios.rs | Per-scenario expectation tests | 9 `fn` |

## Go workspace (`go/`, module `plausibility.local/plausibility`)

| Path | Purpose | Entry points |
|------|---------|--------------|
| go/core/filter.go | Port of the Rust hot-path state machine | `Filter`, `New`, `Observe`, `Tick`, `Retire`, `Flush`, `InstallTable`, `Stats` |
| go/core/verdict.go | Verdict, flag bits, confidence penalty table | `Verdict`, flag/action consts, `Penalty`, `ConfidenceFor`, `ToBytes`, `FromBytes` |
| go/core/record.go | Sample and output Record types | `Sample`, `Record`, `RecordKind`, `Sink` |
| go/core/config.go | Threshold tables, builder, validation | `Params`, `SeriesConfig`, `Table`, `TableBuilder`, `DefaultTable`, `DefaultParams`, `DefaultSeriesConfig`, `NewTableBuilder` |
| go/core/sketch.go | 16-bucket quantile sketch (matches Rust bit layout) | `Sketch`, `NewSketch`, `SketchKeyOf`, `SketchBucketValue`, `Add`, `Buckets` |
| go/core/core_test.go | Verdict/sketch/config unit tests | 3 `Test` funcs |
| go/stream/stream.go | JSON-lines codec + serde-compatible float parser | `StreamItem`, `ParseItem`, `FormatItem`, `FormatRecord`, `ParseRecord`, `Apply`, `RunLines`, `OutRecord` |
| go/stream/stream_test.go | Golden-corpus parity vs Rust, ladder/missing tests | `TestGoldenCorpus`, `TestParseItemBasics`, `TestSpikeLadderAndMissing` |
| go/processor/processor.go | OTel Collector processor (metrics + logs) | `plausibilityProcessor`, `ConsumeMetrics`, `ConsumeLogs`, `Capabilities` |
| go/processor/factory.go | Processor factory + config/table loading | `NewFactory`, `newProcessor`, `loadTableFile` |
| go/processor/config.go | Processor configuration | `Config`, `Validate` |
| go/processor/series.go | Series-id hashing + OTel point-value extraction | `metricSeriesID`, `logSeriesID`, `numberPointValue`, `copyMap`, `removePlausibilityAttrs` |
| go/processor/processor_test.go | Processor behaviour tests | 5 `Test` funcs |

## Other source

| Path | Purpose |
|------|---------|
| scenarios/*.toml | 11 scenario definitions (clean + one per hazard family) consumed by the simulator |
| corpus/*/{input,truth,expected}.jsonl + manifest.tsv | Golden corpus: recorded streams, ground truth, reference output, SHA-256 manifest |
| SPEC.md | The behaviour specification written alongside the code (parameter values, hot-path rules) |

`Cargo.lock`, `go.sum`, `target/`, `node_modules/` and build artifacts are excluded.

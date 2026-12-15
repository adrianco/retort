# Modules

The "surface": a telemetry plausibility-scoring system. A dependency-free Rust hot path judges each metric sample against seven cheap checks and a spike-suppression ladder, emitting a 16-byte verdict; a byte-identical Go port runs as an OpenTelemetry Collector processor; a deterministic discrete-event simulator injects known hazards, runs the hot+cold pipeline, and scores detection against ground truth; cold-path, control-contract, model-contract, FFI, visualisation and a Lean model surround it.

## Rust — hot path and I/O

| Path | Purpose | Entry points |
|------|---------|--------------|
| crates/plausibility-core/src/lib.rs | Hot-path filter: 7 checks, spike ladder, 16-byte verdict, no deps/alloc | `Filter`, `Verdict`, `Output`, `Sample`, `Params`, `SeriesConfig`, `flags`, `confidence()`, `ladder_target()`, `sketch` |
| crates/plausibility-core/src/tests.rs | Core unit tests | test fns |
| crates/plausibility-core/benches/latency.rs | Per-sample latency micro-benchmark | `main` |
| crates/plausibility-io/src/lib.rs | JSON-Lines corpus read/write, `run_stream`, output compare, SHA-256 | `Input`, `write_input/parse_input`, `write_output/parse_output`, `run_stream()`, `compare()`, `sha256_hex()` |
| crates/plausibility-io/src/json.rs | Minimal dependency-free JSON reader/writer | `Json`, `parse()`, `esc()` |

## Rust — cold path (`plausibility-memory`)

| Path | Purpose | Entry points |
|------|---------|--------------|
| crates/plausibility-memory/src/lib.rs | Cold path: micro-batch ingest, cold-hazard flags, threshold-table publish; ruVector roles as traits | `ColdPath`, `Topology`, `DeclaredTopology`, `Coherence`, `Absence`, `ThresholdTable`, `ColdEntry`, `SeriesMeta` |
| crates/plausibility-memory/src/drift.rs | Two-sided CUSUM drift detector behind `Drift` trait | `Drift`, `Cusum` |
| crates/plausibility-memory/src/drain.rs | Online log-template mining (Drain algorithm) | `Drain`, `Template` |
| crates/plausibility-memory/src/cluster.rs | Near-duplicate template clustering (HNSW role, cosine) | `Clusterer`, `embed_tokens()` |
| crates/plausibility-memory/src/state.rs | Window feature embedding and operator `Feedback` | `embed_window()`, `Feedback` |
| crates/plausibility-memory/src/ring.rs | Bounded drop-oldest batch ring between hot/cold | `BatchRing` |
| crates/plausibility-memory/src/tests.rs | Cold-path tests | test fns |

## Rust — simulator (`plausibility-sim`)

| Path | Purpose | Entry points |
|------|---------|--------------|
| crates/plausibility-sim/src/lib.rs | Discrete-event payment-system sim, hazard injectors, topology, `simulate()` | `Scenario`, `Injection`, `Hazard`, `Run`, `simulate()`, `topology()`, `series_id()` |
| crates/plausibility-sim/src/rng.rs | Deterministic SplitMix/xorshift RNG | `Rng` |
| crates/plausibility-sim/src/toml.rs | Minimal TOML parser for scenarios | `parse()`, `get()`, `Val` |
| crates/plausibility-sim/src/score.rs | Scorer: detection rate, time-to-detect, false-positive rate | `Score`, `HazardScore`, `score()`, `grace()` |
| crates/plausibility-sim/src/diffgen.rs | Random differential input-stream generator | `stream()` |
| crates/plausibility-sim/src/bin/main.rs | `plausibility-sim` CLI | `main` (run/replay/compare/score/corpus/verify-corpus/diffgen) |
| crates/plausibility-sim/src/tests.rs | Simulator tests | test fns |
| crates/plausibility-sim/tests/golden.rs | Golden-corpus reproducibility + no-deps test | `golden_corpus_matches_rust_and_regeneration`, `hot_path_has_no_dependencies` |

## Rust — control, model, viz, FFI

| Path | Purpose | Entry points |
|------|---------|--------------|
| crates/plausibility-control/src/lib.rs | Control filter: 10 control-hazard checks, gate, hash-chained receipts | `ControlFilter`, `Gate`, `RuleGate`, `Request`, `Outcome`, `Decision`, `cflags` |
| crates/plausibility-control/src/contract.rs | Control-contract types and JSON parse/validate | `Contract`, `ActionSpec`, `Effect`, `parse_contract()`, `Direction` |
| crates/plausibility-control/src/importers.rs | Derive contracts from k8s HPA / OpenSLO JSON | `from_hpa()`, `from_openslo()` |
| crates/plausibility-control/src/mcp.rs | MCP JSON-RPC `tools/call` proxy gated by contracts | `handle()` |
| crates/plausibility-control/src/tests.rs | Control tests | test fns |
| crates/plausibility-model/src/lib.rs | Model filter: 8 model-hazard checks on controller process models | `ModelFilter`, `Report`, `mflags` |
| crates/plausibility-model/src/tests.rs | Model-filter tests | test fns |
| crates/plausibility-viz/src/lib.rs | Build JSON event stream for a run; embed into HTML | `events()`, `events_from_files()`, `render()`, `PAGE` |
| crates/plausibility-viz/src/bin/main.rs | `plausibility-viz` CLI (render / serve over SSE) | `main` |
| crates/plausibility-ffi/src/lib.rs | C ABI over the core filter, batch calls, panic-safe | `plaus_new/free/configure/set_cold/observe_batch/tick/flush`, `PlausSample`, `PlausOutput` |
| crates/plausibility-ffi/plausibility.h | C header for the FFI | C declarations |

## Go — hot-path port and OTel processor

| Path | Purpose | Entry points |
|------|---------|--------------|
| go/core/core.go | Native Go port of the hot path (verdict-identical to Rust) | `Filter`, `Verdict`, `Output`, `Sample`, `Confidence()`, `LadderTarget()` |
| go/core/core_test.go | Go core tests | test fns |
| go/corpus/corpus.go | JSON-Lines corpus read/write and `RunStream` for Go | `ParseInputs()`, `RunStream()`, `WriteOutput()`, `ParseOutput()`, `Compare()` |
| go/corpus/corpus_test.go | Corpus-IO tests | test fns |
| go/processor/processor.go | OpenTelemetry Collector processor (ConsumeMetrics/Logs, panic→UNCHECKED) | `Processor`, `New()`, `ConsumeMetrics()`, `ConsumeLogs()`, `SeriesID()`, `Fingerprint()` |
| go/processor/processor_test.go | Processor tests | test fns |
| go/cmd/plausibility-replay/main.go | Go replay CLI over an input stream | `main` |

## Spec, schema, scripts

| Path | Purpose | Entry points |
|------|---------|--------------|
| spec/lean/Plausibility.lean | Lean 4 model: flags/confidence, ladder, aggregate accounting invariant | `Plausibility` namespace, theorems |
| schemas/control-contract.schema.json | JSON Schema (v1) for control contracts | schema |
| viz/index.html | Self-contained viz page (inline SVG, reads embedded or live events) | HTML/JS |
| scripts/test_all.sh | Build + run all Rust and Go tests | shell |
| scripts/differential.sh | Rust-vs-Go differential check over generated streams | shell |
| scripts/update_corpus.sh | Regenerate the golden corpus + manifest | shell |
| scripts/verify_corpus.sh | Verify checked-in corpus reproduces byte-for-byte | shell |

SPEC.md (16 sections) is the author-written specification required by TASK.md; docs/ holds the pre-supplied PRFAQ, DESIGN and 16 ADRs (inputs, not generated code).

# Modules

The project is a Cargo workspace (four Rust crates) plus two Go modules, implementing a telemetry "Plausibility" filter: a hot path, a deterministic simulator, a C ABI, a cold path, and an OpenTelemetry Collector processor.

| Path | Purpose | Entry points |
|------|---------|--------------|
| plausibility-core/src/lib.rs | Hot-path reference: 16-byte `Verdict`, seven checks, four-rung spike ladder, bounded series table; no deps, no per-sample alloc | `Filter::new`, `Filter::observe`, `Filter::tick`, `Verdict`, `Config`, `Record`, `Sample`, `confidence_for`, `flag`, `action` |
| plausibility-core/examples/bench.rs | Per-sample `observe` latency benchmark (p50/p99/p99.9 ns) | `main()` |
| plausibility-core/tests/no_alloc.rs | Steady-state no-allocation test for the hot path | 1 test fn |
| plausibility-core/tests/properties.rs | Property tests (accounting, fail-open invariants) | 2 test fns |
| plausibility-sim/src/lib.rs | Deterministic simulator, scenarios, injectors, ground truth, scorer, JSONL corpus writer | `generate`, `run_filter`, `scenarios`, `score`, `scoreboard`, `write_corpus`, `input_line`, `expected_line`, `ground_truth_line`, `Scenario`, `Injection`, `Event`, `Score` |
| plausibility-sim/src/main.rs | CLI front end for the simulator | `main()` (`list`/`score`/`corpus`/`truth`/`stream`) |
| plausibility-sim/src/rng.rs | In-crate SplitMix64-seeded xoshiro256** PRNG (no `rand`) | `Rng::new`, `next_u64`, `below`, `unit`, `chance` |
| plausibility-sim/tests/corpus_determinism.rs | Regenerates checked-in corpus byte-for-byte | 1 test fn |
| plausibility-ffi/src/lib.rs | C ABI (cdylib/staticlib/rlib) over the core; batch observe; panic-catching fail-open | `plz_filter_new`, `plz_filter_free`, `plz_observe_batch`, `plz_tick`, `plz_unchecked_samples`, `plz_verdict_size`, `PlzSample`, `PlzRecord` |
| plausibility-memory/src/lib.rs | Cold-path crate root; re-exports service, table, topology | `MemoryService`, `MemoryConfig`, `ThresholdTable`, `cold_outcome`, `ColdOutcome`, `GraphTopology`, `StaticTopology` |
| plausibility-memory/src/ring.rs | Bounded micro-batch ring; oldest dropped and counted | `BatchRing::new`, `push`, `drain`, `dropped` |
| plausibility-memory/src/table.rs | Versioned immutable threshold table; cold-outcome evaluation | `ThresholdTable`, `ColdOutcome`, `cold_outcome`, `COLD_MASK` |
| plausibility-memory/src/traits.rs | Cold-path abstraction traits + relative coherence impl | `Topology`, `Coherence`, `Drift`, `EdgeKind`, `RelativeCoherence` |
| plausibility-memory/src/topology.rs | ruVector-graph-backed topology (pinned 36563ff) + in-memory variant | `GraphTopology`, `StaticTopology` |
| plausibility-memory/src/drift.rs | Two-sided CUSUM drift detector (ADR 14) | `Cusum`, `CusumParams` |
| plausibility-memory/src/service.rs | Cold-path service: consumes batches, runs hazards 2/4-cross/9/10, publishes table | `MemoryService::new`, `submit`, `run`, `table_handle`, `dropped_batches`, `MemoryConfig` |
| plausibility-memory/tests/cold.rs | Cold-path hazard and ring tests | 12 test fns |
| go/core/plausibility.go | Native Go port of the hot path (no cgo): checks, ladder, verdict | `New`, `Filter.Observe`, `Filter.Tick`, `Verdict`, `Config`, `DefaultConfig`, `ConfidenceFor`, `Record`, `Sample` |
| go/core/conformance_test.go | Runs Go core over the golden corpus; verdict byte-layout test | `TestGoldenCorpus`, `TestVerdictBytesLayout` |
| go/processor/processor.go | OTel Collector processor: judges data points, emits `plausibility.*` attributes, fail-open on panic | `plausProc`, `createMetrics`, `processMetrics`, `judge`, `annotate`, `appendSynthetic` |
| go/processor/config.go | Processor config and factory | `Config`, `NewFactory`, `defaultConfig`, `coreConfig` |
| go/processor/processor_test.go | Processor behaviour tests (clean/corrupt/ladder/panic/factory) | 5 test fns |
| schemas/control-contract.schema.json | Control-contract JSON Schema (ADR 13 fields) | JSON Schema document |

Notes:
- Not present in this run: `scenarios/` TOML files (R6 — scenarios are defined in Rust code in `plausibility-sim/src/lib.rs::scenarios()` instead), `viz/` + `plausibility-viz` (R27), `plausibility-control` (R32), `plausibility-model` (R33), and `spec/lean` (R34). The golden corpus lives under `corpus/<scenario>/{input,expected,ground_truth}.jsonl`.
- Skipped per skill constraints: `target/`, `Cargo.lock`, `Cargo.toml` manifests, `*.jsonl` corpus data, docs/, and generated artifacts.

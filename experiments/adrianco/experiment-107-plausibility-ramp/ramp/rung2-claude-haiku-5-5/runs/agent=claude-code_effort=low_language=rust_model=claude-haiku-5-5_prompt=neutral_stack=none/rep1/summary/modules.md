# Modules

All non-generated source modules across the 7 Rust crates, the Go module, the TypeScript SPA, and the Lean 4 model. Build artifacts (`target/`, `node_modules/`, `.lake/`), lock files, scenarios, schemas and the generated corpus are omitted. **Table truncated to 50 rows per the run-summary cap:** the ~15 standalone test/bench files are consolidated into the three grouped rows at the bottom rather than listed individually.

| Path | Purpose | Entry points |
|------|---------|--------------|
| plausibility-core/src/lib.rs | Hot-path filter: 7 checks, spike ladder, bounded series table, cold-table swap | `Filter::new/observe/tick/drain/register/install_table`, `Config`, `Sample`, `Record`, `SeriesSpec`, `ThresholdTable`, `confidence()`, `flags`, `action` |
| plausibility-core/src/verdict.rs | 16-byte little-endian verdict wire format (ADR 2) | `Verdict`, `FORMAT_VERSION`, `to_bytes`/`from_bytes`/`to_hex` |
| plausibility-sim/src/lib.rs | Simulator crate root; runs a scenario to a `Run` | `run_scenario()`, `Run` |
| plausibility-sim/src/model.rs | Three-zone payment-system model, series ids, stream + ground truth | `generate()`, `series_id()`, `Stream`, `Truth`, `Op`, `SeriesInfo` |
| plausibility-sim/src/scenario.rs | TOML scenario parser; hazard enum and injections | `Scenario::parse`, `Hazard`, `Injection` |
| plausibility-sim/src/rng.rs | In-crate SplitMix64-seeded xoshiro256** PRNG (R4) | `Rng::new/next_u64/below/unit` |
| plausibility-sim/src/score.rs | Detection-rate / FP / time-to-detect scorer (ADR 12) | `score()`, `table()`, `Score`, `HazardScore` |
| plausibility-sim/src/corpus.rs | Golden corpus writer: input/expected JSONL, manifest, sha256 | `input_jsonl`, `expected_jsonl`, `run_reference`, `manifest_row`, `sha256_hex` |
| plausibility-sim/src/main.rs | `plausibility-sim` CLI: run scenarios, write corpus, manage manifest | `main` |
| plausibility-ffi/src/lib.rs | C-ABI (cdylib/staticlib) wrapper with batch observe (R26) | `plaus_filter_new/free`, `plaus_register`, `plaus_install_table/clear_table`, `plaus_observe_batch`, `plaus_tick`, `plaus_drain`, `plaus_pending_samples` |
| plausibility-memory/src/lib.rs | Cold path: ingest micro-batches, publish versioned threshold tables (ADR 8) | `ColdPath::new/ingest/publish/version`, `ColdConfig`, `Observation`, `Canary` |
| plausibility-memory/src/ring.rs | Bounded ring buffer, oldest-dropped-and-counted | `BoundedRing::new/push/take_batch/dropped` |
| plausibility-memory/src/traits.rs | ruVector seams: Topology/Coherence/Absence/Clusterer + static impls | `Topology`, `Coherence`, `Absence`, `Clusterer`, `StaticTopology`, `SimpleCoherence`, `GapAbsence`, `MapClusterer` |
| plausibility-memory/src/drift.rs | CUSUM drift detector for hazard 10 baselines (ADR 14) | `Drift` trait, `Cusum::new/reset` |
| plausibility-memory/src/main.rs | `plausibility-memory` CLI: replay expected.jsonl, print threshold tables | `main` |
| plausibility-control/src/lib.rs | Control-filter crate root (MCP proxy, ADR 13/R32) | re-exports |
| plausibility-control/src/proxy.rs | MCP-style proxy: map tool calls to actions, apply gate, handle requests | `Proxy::new/with_gate/load_contract/call/observe/end_action/handle_request`, `CallOutcome` |
| plausibility-control/src/contract.rs | Control contract model + parsing (ADR 13) | `Contract`, `Controller`, `Action`, `Readiness`, `Window`, `Kind`, `SignalRef` |
| plausibility-control/src/checks.rs | The ten control-hazard check functions | `check_call`, `blast_radius`, `effect_appeared`, `CallFacts`, `CheckResult` |
| plausibility-control/src/gate.rs | Gate seam (mcp-gate): permit/defer/deny → allow/hold/deny | `GateBackend`, `InProcessGate`, `decide`, `Decision`, `GateDecision`, `GateRequest/Result` |
| plausibility-control/src/hazard.rs | Control-hazard flag bits + names (separate bit space) | flag consts, `names()` |
| plausibility-control/src/request.rs | Per-request evidence (`params.plausibility`) | `Evidence`, `SignalReading`, `FiredTrigger`, `EffectObservation` |
| plausibility-model/src/lib.rs | Model-filter crate root (ADR 15/R33) | re-exports |
| plausibility-model/src/tracker.rs | Per-controller expected-vs-observed effect tracking, 8 model hazards | `ModelTracker::new/register/record_change/record_read/revise/observe_outcome/learned/assess`, `Config`, `LearnedEffect` |
| plausibility-model/src/cusum.rs | Two-sided CUSUM for prediction-error trend | `TwoSidedCusum::new/update/statistics` |
| plausibility-model/src/flags.rs | Model-hazard flag bits + names | flag consts, `names()` |
| plausibility-viz/src/lib.rs | Viz server crate root | module re-exports |
| plausibility-viz/src/main.rs | `plausibility-viz` CLI: static server + WebSocket run replay | `main` |
| plausibility-viz/src/http.rs | Minimal HTTP request parse, static file serving, safe path join | `read_request`, `write_response`, `serve_static`, `safe_join`, `content_type`, `Request` |
| plausibility-viz/src/ws.rs | Hand-rolled WebSocket handshake + text/close framing | `accept_key`, `handshake_response`, `text_frame`, `close_frame` |
| plausibility-viz/src/run.rs | Load/classify a recorded run's JSONL lines into WS envelopes | `load`, `classify`, `envelope`, `kind_name`, `Run`, `Kind` |
| plausibility-viz/src/sha1.rs | SHA-1 (for WebSocket accept key) | hashing fn |
| plausibility-viz/src/base64.rs | Base64 encode | `encode` |
| go/core/verdict.go | Go verdict wire format + flag/action constants (mirror of Rust) | `Verdict`, `FormatVersion`, flag consts |
| go/core/filter.go | Native Go hot-path port: checks, ladder, filter state (R23) | `Filter`, `NewFilter`, `Observe`, `Tick`, `Drain`, `Register`, `InstallTable`, `Config`, `Sample`, `Record`, `SeriesSpec` |
| go/processor/processor.go | OTel Collector processor emitting verdicts as OTLP attributes (R25) | `NewFactory`, `plausProcessor`, `ConsumeMetrics`, `Start`/`Shutdown`/`Capabilities` |
| go/processor/config.go | Processor config + core-config mapping | `Config`, `DefaultConfig`, `Validate`, `coreConfig` |
| viz/src/app.ts | SPA entry: connect `/ws`, fold events, redraw on animation frame | module entry |
| viz/src/model.ts | Pure types + verdict decode / hazard helpers (DOM-free) | `decodeVerdict`, `isHazardous`, `laneIndex`, `ZONES`, `SIGNALS` |
| viz/src/topology.ts | SVG three-zone topology rendering | render fns |
| viz/src/timeline.ts | Canvas signal timeline with injection bands | render fns, `Point` |
| viz/src/scoreboard.ts | Scoreboard table (live counts + simulator score) | render fns, `LiveCounts` |
| spec/lean/Main.lean | `plausmodel` executable: run Lean model over input.jsonl → expected.jsonl | `main`, `Op` |
| spec/lean/Plausibility.lean | Lean library root | re-exports |
| spec/lean/Plausibility/Model.lean | Lean transcription of the hot path (observe/tick, R34) | `Config`, `Flag`, model functions |
| spec/lean/Plausibility/Num.lean | Integer/saturating-nat helpers mirroring Rust arithmetic | numeric helpers |
| spec/lean/Plausibility/Json.lean | JSON parse/emit for corpus lines | parse/emit fns |
| (Rust tests + bench) | Per-crate test suites and the observe bench | `plausibility-core/tests/{hot_path,cold_path,corpus}.rs` + `benches/observe.rs`; `plausibility-sim/tests/simulator.rs`; `plausibility-memory/tests/cold_path.rs`; `plausibility-control/tests/{decision,hazards}.rs` + `common/mod.rs`; `plausibility-model/tests/model.rs` |
| (Go tests) | Go hot-path + processor test suites | `go/core/{conformance,filter,cold}_test.go`; `go/processor/processor_test.go` |
| (TS tests) | Viz model unit tests | `viz/src/model.test.ts` (`node --test`) |

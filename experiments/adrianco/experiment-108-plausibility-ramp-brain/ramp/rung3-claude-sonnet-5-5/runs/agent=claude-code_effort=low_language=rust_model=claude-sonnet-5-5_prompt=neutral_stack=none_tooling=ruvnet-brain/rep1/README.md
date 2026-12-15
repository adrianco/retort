# Plausibility

A per-sample plausibility verdict for observability data (see `docs/PRFAQ.md`, `docs/DESIGN.md`, `docs/adr/`).
The behaviour of the hot path is specified in **`SPEC.md`**.

## What is here

| Path | What | Status |
|---|---|---|
| `SPEC.md` | verdict format, hot-path rules, open choices | done |
| `crates/plausibility-core` | Rust reference hot path, no dependencies, no allocation per sample | done |
| `crates/plausibility-sim` | deterministic simulator, scenarios, ground truth, scorer, corpus + fuzz tooling | done |
| `scenarios/*.toml` | clean run, ten single-hazard scenarios (`zeroed`, `coordination`, `degradation` are cold-path hazards), `spike-ladder` | done |
| `corpus/manifest.jsonl` | golden corpus manifest (hashes, record counts); files are regenerated, not stored | done |
| `go/core`, `go/jsonl` | native Go port of the hot path, corpus reader/runner | done |
| `go/processor` | OpenTelemetry Collector processor (metrics and logs) in its own Go module | done (unit-tested; not built into an `ocb` collector) |

| `crates/plausibility-ffi` | C ABI (cdylib/staticlib): `pl_new`, `pl_observe`, `pl_observe_batch`, `pl_tick`, `pl_flush` | done |
| `crates/plausibility-memory` | cold path: bounded ring, versioned threshold tables (atomic swap into the core), ruVector `ruvector-mincut` topology (pinned `36563ff`) behind traits, hazards 2, 4-cross, 9, canaries + two-sided CUSUM for hazard 10 | done |
| `crates/plausibility-control` + `schemas/control-contract.schema.json` | control contract, ten control-hazard checks, MCP proxy over `mcp-gate` (permit/defer/deny -> allow/hold/deny), HPA and OpenSLO importers | done |
| `crates/plausibility-model` | model filter: expected vs observed effect, CUSUM on prediction error, model hazards | done |
| `crates/plausibility-viz` + `viz/` | WebSocket + static server; TypeScript SPA (SVG topology, canvas timeline, scoreboard); live or replay | done |
| `spec/lean` | Lean 4 executable model (rung 0 + staleness tick) with confidence proofs; `scripts/lean-check.py` compares it with the Rust corpus | partial: spike ladder not modelled |

Not done: the quantile sketch in summaries, loom tests, ruVector crates other than `ruvector-mincut` and `mcp-gate`/`cognitum-gate-tilezero` (`Forecast`, HNSW clustering and sona feedback are stand-ins or absent), the Go in-process gate benchmark. Kani was deliberately not used.

## Build and test

Requires Rust (stable) and Go 1.22+ (the processor module needs the Go version its Collector dependencies require).

    cargo build --release
    cargo test --workspace                       # core unit/property tests, simulator scenarios and scoring
    cargo run -q -p plausibility-sim -- corpus update    # (re)generate corpus/<scenario>/* and corpus/manifest.jsonl
    (cd go && go test -race ./...)               # Go core + golden corpus (needs the corpus generated above)
    (cd go/processor && go test -race ./...)     # Collector processor
    scripts/differential.sh 2000                 # Rust vs Go on N random edge-biased streams
    scripts/verify.sh                            # everything above, plus `corpus verify`

## Run the simulator

    cargo run -q -p plausibility-sim -- run scenarios/clean.toml     # generate, filter and score one scenario
    cargo run -q -p plausibility-sim -- run scenarios/delayed.toml
    cargo run -q -p plausibility-sim -- generate scenarios/missing.toml out/   # input.jsonl + ground_truth.jsonl
    cargo run -q -p plausibility-sim -- filter out/input.jsonl out/verdicts.jsonl
    cargo run -q -p plausibility-sim -- score out/verdicts.jsonl out/ground_truth.jsonl
    (cd go && go run ./cmd/corpus run ../out/input.jsonl ../out/go.jsonl && go run ./cmd/corpus compare ../out/go.jsonl ../out/verdicts.jsonl)

Scenarios are TOML (`name`, `seed`, `duration_s`, `interval_ms`, `load`, `[[injection]]` with `hazard`, `series` glob, `start_s`, `end_s`, optional
`factor`, `delay_s`, `mode`). Output is deterministic from the seed.

## Latency

    cargo run -q --release -p plausibility-core --example bench       # 100 000 series
    (cd go && go test ./core -run XXX -bench Observe100k -benchmem)

On the development machine (Apple silicon laptop): Rust about 22 ns/sample mean (p99 of 1000-sample batch means about 48 ns), Go about 25 ns/op and 0 allocations,
at 100 000 series. These are in-process numbers without OTLP decoding; the per-sample p99 is not measured, only batch means.

## Collector processor

`go/processor` exports `NewFactory()` for the `plausibility` processor. Config keys: `window`, `budget`, `global_budget`, `sample_keep`, `max_series`,
`threshold_version`, `expected_interval`, `lag_limit`, `max_step`, `min`, `max`, `monotonic_suffixes`. Verdicts become `plausibility.*` attributes (ADR 2).
Panics in the core fail open (`plausibility.flags` = UNCHECKED). Data points absorbed by the ladder are replaced by a run/summary point carrying the
suppressed count. Event time is the data point timestamp and arrival is the Collector clock.

## Cold path, control, model, visualisation, Lean

    cargo run -q -p plausibility-sim -- corpus update
    head -3000 corpus/degradation/expected.jsonl | cargo run -q -p plausibility-memory   # prints published threshold tables
    cargo test -p plausibility-memory -p plausibility-control -p plausibility-model -p plausibility-ffi
    scripts/build-viz.sh                                                 # viz/src/app.ts -> viz/dist/app.js (type strip, needs node)
    cargo run -p plausibility-viz -- --scenario scenarios/missing.toml --port 8080   # open http://127.0.0.1:8080/
    cargo run -p plausibility-viz -- --scenario scenarios/missing.toml --replay corpus/missing/expected.jsonl --truth corpus/missing/ground_truth.jsonl
    (cd spec/lean && lake build) && python3 -I scripts/lean-check.py     # Lean model vs corpus (rung-0 scenarios)

ruVector crates are git dependencies pinned to `36563ff` (`ruvector-mincut`, `mcp-gate`, `cognitum-gate-tilezero`); the hot path has none.

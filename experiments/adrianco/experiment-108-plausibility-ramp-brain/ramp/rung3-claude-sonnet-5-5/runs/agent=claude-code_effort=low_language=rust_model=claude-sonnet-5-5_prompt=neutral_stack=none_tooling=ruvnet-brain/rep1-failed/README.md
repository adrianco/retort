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

**Not implemented** (milestone 4 and later): visualisation (ADR 11), the ruVector cold path (ADRs 8, 10, 14), control contract and filter (ADR 13), model filter (ADR 15),
the Lean 4 model and proofs (ADR 9), loom tests, the FFI crate, the quantile sketch in summaries. Consequently `expected.jsonl` in the corpus is produced by the
Rust reference, not by Lean (see `SPEC.md` section 7), and hazards 2, 4 (cross-signal), 9 and 10 are not detected. Kani was deliberately not used.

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

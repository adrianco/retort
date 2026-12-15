# Plausibility

Telemetry that tells controllers when not to believe it. Design: `docs/` (PRFAQ, DESIGN, ADRs 1 to 16).
Specification and the choices the documents left open: **SPEC.md**.

| Path | What |
| --- | --- |
| `plausibility-core/` | Rust reference hot path. No dependencies, no allocation per sample. |
| `plausibility-sim/` | Deterministic simulator, scenarios, corpus I/O, scorer, HTML view (`pl-sim`). |
| `scenarios/` | Ten single-hazard scenarios, `clean`, and `spike_ladder` (TOML). |
| `go/core/` | Native Go port of the hot path. |
| `go/processor/` | OpenTelemetry Collector processor `plausibility` (metrics and logs). |
| `plausibility-cold/` | Cold path: canaries, CUSUM drift, cross-signal checks, cold-flag publication. |
| `plausibility-control/` | Control contract, control filter and model filter. `schemas/control-contract.schema.json`. |
| `spec/lean/` | Lean 4 model (partial, see its README). |
| `corpus/manifest.tsv` | Golden corpus manifest (hashes); files are regenerated, not stored. |

Requirements: Rust (cargo), Go 1.26+, Lean 4 (optional). The Go build downloads the Collector modules.

## Build

```sh
cargo build --release          # all Rust crates; binary: target/release/pl-sim
(cd go && go build ./...)
```

## Run the simulator

```sh
# generate + run through the Rust core + score one scenario; files go to /tmp/run
target/release/pl-sim scenario scenarios/h03_overflowed.toml /tmp/run
target/release/pl-sim viz /tmp/run        # writes /tmp/run/viz.html (open in a browser)

# individual steps
target/release/pl-sim gen scenarios/spike_ladder.toml /tmp/run   # input.jsonl + truth.jsonl
target/release/pl-sim run /tmp/run                               # output.jsonl
target/release/pl-sim score /tmp/run                             # detection, false positives, time to detect
target/release/pl-sim fuzz 7 3000 /tmp/fz                        # edge-biased random stream
```

The same scenario and seed always give byte-identical files. Hazards 2, 9 and 10 need the cold path
and are reported as undetected by the hot path alone; hazard 4's cross-signal half likewise.

Latency: `cargo run --release -p plausibility-core --example bench`.

## Run the tests

```sh
cargo test                       # core checks, property tests, simulator, scorer, cold, control, model
(cd go && go test -race ./...)   # Go core + Collector processor
lean spec/lean/Plausibility.lean # Lean proofs (no output = all proved)

scripts/corpus.sh update         # (re)write corpus/manifest.tsv after a deliberate spec/simulator change
scripts/corpus.sh verify         # regenerate twice, check hashes, run Rust and Go against every corpus entry
scripts/diff.sh 200              # differential test: Rust vs Go on 200 random streams
```

Rust and Go must give identical verdicts on identical input; `verify` and `diff.sh` are what enforce it.

## Status against the task

Done: milestone 1 (SPEC, simulator, scenarios, ground truth, scorer), 2 (Rust core, property tests, benchmark), 3 (Go core and Collector processor,
same corpus), a simple self-contained HTML view, a cold path without ruVector (canaries, CUSUM, conservation), the control contract,
control filter, model filter, and a partial Lean model. Not done (listed in SPEC.md section 8): Lean state machine and `expected.jsonl`
from Lean, quantile sketch, per-series thresholds and the lock-free table swap (so no loom), gRPC cold-path service,
ruVector integration (ADR 10), the WebSocket/Grafana visualisation, canary emitter, zone-failure and other composite scenarios.
Kani is not used, by instruction. Nothing is pushed anywhere; upstream-bound code stays in local crates.

## C ABI and visualisation

* `plausibility-ffi` (cdylib/staticlib): `pl_core_new`, `pl_observe`, `pl_observe_batch`, `pl_tick`, `pl_flush`, `pl_core_free`; verdicts are the 16-byte ADR 2 record. Test: `cargo test -p plausibility-ffi`.
* Visualisation (ADR 11): `viz/` is a framework-free TypeScript SPA (`viz/src/app.ts`, SVG topology, canvas timeline, scoreboard; `viz/dist/app.js` is the type-erased build). `plausibility-viz <rundir> [port] [records/sec]` serves it and replays a recorded run (`output.jsonl` + `truth.jsonl` from `pl-sim gen`/`run`) over WebSocket at `/ws`:

      target/release/pl-sim gen scenarios/<x>.toml /tmp/run && target/release/pl-sim run /tmp/run
      cargo run -p plausibility-viz -- /tmp/run 8080

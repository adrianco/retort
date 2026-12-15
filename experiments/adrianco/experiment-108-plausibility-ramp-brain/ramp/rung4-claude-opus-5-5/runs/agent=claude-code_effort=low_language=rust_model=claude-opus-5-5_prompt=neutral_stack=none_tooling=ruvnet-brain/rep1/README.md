# Plausibility

A filter for telemetry that attaches a confidence verdict to every metric
and log, so controllers can refuse to act on data that does not make sense.
The design is in `docs/` (PRFAQ, DESIGN, ADRs 1–16). The normative hot-path
rules and every value the docs left open are in [`SPEC.md`](SPEC.md).

## Layout

| Path | What it is | ADR |
| --- | --- | --- |
| `crates/plausibility-core` | Rust reference hot path: seven checks, spike ladder, 16-byte verdict. `no_std` + `alloc`, **no dependencies**, no allocation per sample | 2, 5, 6, 7 |
| `crates/plausibility-sim` | Deterministic simulator, hazard injectors, ground truth, scorer, golden-corpus and differential-stream generators, CLI | 4, 12 |
| `scenarios/*.toml` | 10 single-hazard scenarios, clean run, zone failure, stale dashboard, canary version mismatch, slow leak | 12 |
| `corpus/manifest.tsv` | Golden corpus manifest (hashes, not files) | 4 |
| `go/core` | Native Go port of the hot path | 3 |
| `go/processor` | `plausibility` OpenTelemetry Collector processor (metrics and logs) | 3, 7 |
| `go/cmd/plausibility-replay` | Runs an input stream through the Go core | 4 |
| `crates/plausibility-drift` | Dependency-free two-sided CUSUM (`Drift` trait), the upstream candidate | 10, 14, 16 |
| `crates/plausibility-memory` | Cold path on ruVector: zeroed/redundancy/version/drift/canary checks, `ruvector-mincut` boundary, threshold tables, state memory and template clustering on `ruvector-core` | 8, 10, 14 |
| `crates/plausibility-control` | Control contract, 10 control-hazard checks, gate on `cognitum-gate-kernel`, MCP proxy, HPA and OpenSLO importers | 13 |
| `schemas/control-contract.schema.json` | Control contract JSON Schema (+ `schemas/examples`) | 13 |
| `crates/plausibility-model` | Model filter: expected vs observed effect, prediction-error CUSUM, learned effects | 15 |
| `viz/` + `crates/plausibility-viz` | TypeScript SPA + Rust server (WebSocket replay). Demo view: topology, signal timeline, spike ladder, scoreboard, filter health | 11 |
| `crates/plausibility-ffi` | C ABI with batch calls | 3 |
| `spec/lean` | Lean 4 model with proofs (see its README for proved / open) | 9 |

ruVector is a git dependency pinned to commit `36563ff` (ADR 10) and is used
only by `plausibility-memory` and `plausibility-control`; the hot paths depend
on nothing.

## Build

Needs Rust ≥ 1.88 and Go ≥ 1.22; `lean` (Lean 4) is optional and used by the
Lean differential tests when it is on `PATH`.

```sh
cargo build --release --workspace
(cd go && go build ./...)
```

## Run the simulator

```sh
# one scenario through the hot path: writes input, output, truth and score to out/<name>/
cargo run --release -p plausibility-sim -- run scenarios/zone-failure.toml --out out

# hot + cold path scores for every scenario
cargo run --release -p plausibility-viz -- score scenarios/*.toml

# hot-path latency at a given cardinality
cargo run --release -p plausibility-sim -- bench --series 100000
```

The other `plausibility-sim` subcommands are `corpus` (regenerate and verify
the golden corpus), `fuzz` (write a differential batch), `replay` (run an
input stream through the Rust core) and `compare` (compare two record files
field by field).

## Visualisation

```sh
# self-contained HTML page for one run (open it in a browser)
cargo run --release -p plausibility-viz -- html scenarios/zone-failure.toml --out out/zone-failure.html

# live view: serves the page and replays any scenario over a WebSocket (/ws?scenario=NAME)
cargo run --release -p plausibility-viz -- serve scenarios --port 8787   # http://127.0.0.1:8787/
```

Add `--no-truth` to get the operational view (no ground truth, no scoreboard).

The front end is a framework-free TypeScript single-page app in `viz/`
(`viz/src/app.ts`: SVG topology, canvas timeline). The compiled
`viz/dist/app.js` is checked in and embedded by `plausibility-viz`, so Node is
not needed to build; after editing the TypeScript run `cd viz && npm install && npm run build`.

## Tests

```sh
cargo test --workspace            # Rust: unit, scenario, property, Lean-table and cold/control/model tests
(cd go && go test -race ./...)    # Go: unit, golden corpus (generates target/corpus if missing), Lean tables, processor
scripts/verify-corpus.sh          # regenerate corpus, check manifest hashes, Rust and Go vs expected
lean spec/lean/Plausibility.lean  # check the proofs
```

`scripts/verify-corpus.sh --update` rewrites `corpus/manifest.tsv`. A changed
row has to be explained by a spec, simulator or scenario change in the same
commit.

## Results (seeded scenarios, hot + cold path)

| Scenario | Detected | Mean time to detect | False-positive rate |
| --- | --- | --- | --- |
| 01-missing | missing 1/1 | 2.48 s | 0 |
| 02-zeroed | zeroed 1/1 | 0.28 s | 0 |
| 03-overflowed | overflowed 1/1 | 0.83 s | 0 |
| 04-corrupted | corrupted 1/1 | 0.22 s | 0 |
| 05-out-of-order | out_of_order 1/1 | 2.06 s | 0 |
| 06-too-rapid | too_rapid 1/1 | 1.22 s | 0.021 % |
| 07-infrequent | infrequent 1/1 | 3.78 s | 0 |
| 08-delayed | delayed 1/1 | 3.13 s | 0 |
| 09-coordination | coordination 1/1 | 0.46 s | 0 |
| 10-degradation | degradation 1/1 | 3.22 s | 0 |
| clean (300 s) | — | — | 0 |
| zone-failure | zeroed 1/1, too_rapid 1/1 | 0.06 s, 0.53 s | 0.015 % |
| stale-dashboard | delayed 1/1, out_of_order 1/1 | 3.15 s, 1.75 s | 0 |
| canary-version-mismatch | coordination 1/1 | 0.03 s | 0 |
| slow-leak | degradation 1/1 | 5.23 s | 0.007 % |

Hot-path cost (Apple Silicon, release): about 16 ns/sample at 10 000 series
and 19 ns at 100 000 series in Rust; about 23 ns/op in Go
(`go test -bench . ./core`); zero allocations per sample in both (Go checked
by `TestNoAllocPerSample`). The golden corpus (15 scenarios plus 2000
differential streams, ~240 000 records) is identical in Rust and Go.

## Deviations and limits

These are where this implementation stops short of the ADRs. Each is
deliberate for this first build and recorded here so nobody mistakes it for
done.

- **Lean model is partial.** It covers confidence, the ladder rules and
  aggregate accounting, with proofs, and is differentially tested against
  Rust and Go on those tables. The full `observe`/`tick`/`flush` state
  machine is not in Lean yet, so `expected.jsonl` is produced by the Rust
  reference rather than by Lean as ADR 4 asks. Open properties are listed in
  `spec/lean/README.md`.
- **Differential volume.** Each corpus run checks 2000 random streams (and
  the property test another 3000), not the 10 million per release of ADR 4.
  `plausibility-sim fuzz --count N --seed S` plus `plausibility-replay`
  scales it up.
- **Not done: Kani** (excluded by the task) and **loom**. The threshold table is
  published through an `RwLock<Arc<…>>` (`Publisher`), not a lock-free epoch
  pointer, so there is no loom harness yet.
- **Visualisation** is a plain-JavaScript single page served by a small std-only
  Rust server, streaming over Server-Sent Events, not a TypeScript bundle over
  WebSocket. Not done: the Prometheus/Grafana/`ocb` validation path and the
  `deploy/grafana` dashboard.
- **Collector processor.** It is a real processor factory (pdata v1.73) with
  tests, but it has not been built into a Collector with `ocb`. Not done:
  keyed sampling by trace id for logs and spans, and the gRPC exporter to the
  cold path. Log templates use simple token masking; Drain mining and
  similarity clustering are on the cold path (`VectorClusterer`).
- **Summary sketch.** Summaries carry count, sum, min, max and last. The
  DDSketch-style quantile sketch (ADR 5) is not in format version 1 records
  yet.
- **ruVector use.** Used: `ruvector-mincut` (incoherent boundary),
  `ruvector-core` (VectorDB for state memory and template clusters; the
  template embedder implements ruVector's `EmbeddingProvider`), and
  `cognitum-gate-kernel` (control gate). Not wired in yet: `prime-radiant`,
  `ruvector-perception`, `ruvector-timesfm`, `mcp-gate` (the MCP proxy here is
  a minimal JSON-RPC handler), `ruvector-sona`, `rvf` and the others listed in
  ADR 10. Hazards 2, 4, 9 and 10 use the rule-based checks in SPEC.md §8
  behind the ADR 10 traits, so those crates can be swapped in.
- **Upstream contributions (ADR 16).** Nothing has been pushed or proposed.
  The candidates (`plausibility-drift`, the template embedder, the C ABI) stay
  in this repository as local crates.
- **Go WASM gate benchmark** (ADR 13) has not been run.

# Plausibility

A plausibility filter for observability data: every sample leaves the filter
with a 16-byte verdict (confidence, a flag per STPA sensor hazard, ladder
action, suppressed count, lag), so controllers can refuse to act on data that
does not make sense. Design: `docs/PRFAQ.md`, `docs/DESIGN.md`, `docs/adr/`.
The exact hot-path rules and every value the docs left open are in
[`SPEC.md`](SPEC.md).

## Layout

| Path | What |
| --- | --- |
| `crates/plausibility-core` | Rust reference hot path: 7 checks, spike ladder, verdict. No dependencies, no allocation per sample |
| `crates/plausibility-corpus` | JSON Lines codec for input streams and records, runner, field-by-field comparison |
| `crates/plausibility-sim` | Deterministic simulator, hazard injectors, ground truth, scorer, corpus and random-stream tools |
| `crates/plausibility-memory` | Cold path: topology, zeroed, cross-signal disagreement via ruVector min cut (pinned 36563ff), coordination/degradation checks, CUSUM drift, canaries, log template mining and clustering, state memory |
| `crates/plausibility-control` | Control contract, control filter (10 control hazards, allow/hold/deny), MCP proxy adapter, HPA and OpenSLO importers |
| `crates/plausibility-model` | Model filter: expected vs observed effect, learned effects, 8 model hazards |
| `crates/plausibility-ffi` | C ABI (`cdylib`/`staticlib`) with batch observe; header in `include/plausibility.h` |
| `crates/plausibility-viz` | Renders a recorded run as a self-contained HTML view |
| `go/core` | Native Go port of the hot path |
| `go/processor` | The `plausibility` processor (metrics and logs) on an OTLP-shaped model |
| `go/cmd/plausibility-conform` | Runs the Go port over a corpus stream and diffs it |
| `scenarios/` | Scenario TOML files: 10 single-hazard, clean, zone-failure, stale-dashboard, canary-version-mismatch, slow-leak |
| `schemas/control-contract.schema.json` | Control contract JSON Schema |
| `corpus/MANIFEST.tsv` | Golden corpus manifest (files are regenerated, ADR 4) |

## Build

Requires Rust (stable, 2021 edition) and Go ≥ 1.22. The first build fetches ruVector from GitHub (pinned commit). No other network access is needed beyond
the crates.io dependencies of the non-hot-path crates (`serde`, `serde_json`, `toml`, `sha2`).

```sh
cargo build --release
(cd go && go build ./...)
```

## Run the simulator

```sh
# one scenario: writes runs/<name>/{input,output,ground_truth}.jsonl, series.json, score.json
./target/release/plausibility-sim run --scenario zone-failure
./target/release/plausibility-sim run --scenario scenarios/missing.toml --out /tmp/missing

# view it (open the HTML file in a browser)
./target/release/plausibility-viz --run runs/zone-failure

# golden corpus: corpus/<scenario>/{input,expected}.jsonl and MANIFEST.tsv
./target/release/plausibility-sim corpus
./target/release/plausibility-sim verify      # regenerate twice, check hashes, run the core

# edge-case random streams for differential testing
./target/release/plausibility-sim random --count 2000 --out corpus/random
```

Example score output (`zone-failure`):

```
hazard          injections detected  rate    mean_ttd_ms
missing                  1        1  100.0%         2495
too_rapid                1        1  100.0%          200
zeroed                   1        1  100.0%         1455
false positives: 0 of 5220 clean samples (0.0000%)
```

## Tests

```sh
cargo test --release                  # all Rust tests
(cd go && go test -race ./...)        # Go unit tests; corpus tests skip if the corpus is absent
scripts/verify.sh                     # everything: corpus regeneration, manifest check, Rust, Go golden + differential
cargo run --release -p plausibility-core --example bench   # hot-path latency at 100k series
(cd go && go test -bench . -run XXX ./core/)               # Go latency and allocations
```

What the tests cover:

- **Core** (`crates/plausibility-core/tests`): each hot-path check, missing-update ticks, every
  ladder rung and de-escalation, run splitting and flag OR-ing, global budget, cardinality cap
  (fail open), cold-flag expiry, table swap, verdict encoding, sketch bounds; property tests for
  accounting, no hidden hazards, determinism; a counting allocator proves zero allocation per sample.
- **Simulator** (`crates/plausibility-sim/tests/scenarios.rs`): every scenario meets the PRFAQ
  release criteria (≥ 95% detection per hot-path hazard, ≥ 80% per cold-path hazard, ≤ 0.1%
  false positives), exact sample accounting, all ten hazards have a single-hazard scenario, the
  ladder reaches all four rungs, expired cold results become UNCHECKED; PRNG and determinism.
- **Conformance** (`go/core/core_test.go`): the Go port reproduces every `corpus/*/expected.jsonl`
  and every random differential stream field for field; verdict bytes match the Rust encoding;
  zero allocations per sample.
- **Cold path, control, model, viz, processor**: unit tests in each crate/package.

Current results: all 15 scenarios score 100% detection with 0 false positives; Go and Rust
agree on all 15 golden streams and 2 000 random streams; Rust hot path p50 ≈ 50 ns, p99 ≈ 125 ns
per sample at 100 000 series (batch-averaged timing), Go ≈ 47 ns/op, 0 allocations.

## Deviations from the design

Listed in `SPEC.md` §13: no Lean model (no toolchain here; its properties are
property-tested instead), so `expected.jsonl` comes from the Rust reference; no Kani (excluded
by the task); ruVector (pinned at 36563ff) is used for hazard 4 disagreement, other ADR 10 traits have local implementations; the Go
processor is not yet wired to Collector `pdata`/`ocb`; no Prometheus/Grafana, or OTLP crates;
the view is a static page rather than a WebSocket server.

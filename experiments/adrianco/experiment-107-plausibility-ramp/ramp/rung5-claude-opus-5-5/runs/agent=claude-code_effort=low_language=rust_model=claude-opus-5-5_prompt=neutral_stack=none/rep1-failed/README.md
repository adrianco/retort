# Plausibility

A plausibility filter for observability data: every metric sample leaves the
filter with a 16-byte verdict (confidence, a flag per hazard, ladder action,
suppressed count, lag) so controllers can refuse to act on data that does not
make sense. Design: `docs/` (PRFAQ, DESIGN, ADRs 1–16). Normative behaviour:
[`SPEC.md`](SPEC.md).

## Layout

| Path | What |
| --- | --- |
| `crates/plausibility-core` | Rust reference hot path: 7 hot checks, spike ladder, 16-byte verdict. No dependencies, no allocation per sample. |
| `crates/plausibility-io` | JSON Lines corpus format, field-by-field comparison, SHA-256 (dependency-free) |
| `crates/plausibility-sim` | Deterministic simulator (SplitMix64/xoshiro256**), hazard injectors, ground truth, scorer, corpus + differential generators; CLI `plausibility-sim` |
| `crates/plausibility-memory` | Cold path: zeroed / redundancy / coordination / drift (CUSUM) / canary checks, threshold-table publishing, Drain template mining, clustering, state memory, operator feedback |
| `crates/plausibility-control` | Control contract parser, control filter (10 hazards), gate, receipts, MCP proxy, HPA and OpenSLO importers |
| `crates/plausibility-model` | Model filter: expected effect vs observed, prediction-error trend, version/timing hazards |
| `crates/plausibility-viz` | Topology, timeline, ladder, scoreboard, health view (`viz/index.html`); render to HTML or serve live |
| `crates/plausibility-ffi` | C ABI with batch calls (`plausibility.h`) |
| `go/core` | Native Go port of the hot path |
| `go/processor` | Collector-shaped processor (metrics + logs, fail-open on panic) |
| `go/corpus`, `go/cmd/plausibility-replay` | Go corpus reader, conformance tests, replay CLI |
| `scenarios/` | Scenario TOML: ten single-hazard, clean, zone failure, stale dashboard, canary version mismatch, slow leak |
| `corpus/` | Golden corpus (`input.jsonl`, `expected.jsonl`, `ground_truth.jsonl`) + `MANIFEST.tsv`; small differential set |
| `schemas/control-contract.schema.json` | Control contract v1 |
| `spec/lean` | Lean 4 model with proofs (see its README for proved/open) |

## Build

Requires Rust (stable, 2021 edition) and Go ≥ 1.22. No crates or modules are
downloaded. Lean 4 is optional (for the proofs).

```sh
cargo build --release
(cd go && go build ./...)
```

## Run the simulator

```sh
# simulate, run hot + cold path, score against ground truth
./target/release/plausibility-sim run scenarios/zone_failure.toml
./target/release/plausibility-sim run scenarios/single_08_delayed.toml --out out/delayed --seed 7

# replay a recorded input through the Rust or Go hot path and compare
./target/release/plausibility-sim replay out/delayed/input.jsonl --out out/rust.jsonl
(cd go && go run ./cmd/plausibility-replay ../out/delayed/input.jsonl) > out/go.jsonl
./target/release/plausibility-sim compare out/rust.jsonl out/go.jsonl

# visualise
cargo run --release -p plausibility-viz -- render scenarios/zone_failure.toml --out out/view.html
cargo run --release -p plausibility-viz -- serve scenarios/zone_failure.toml --port 8080 --speed 10
```

Every scenario detects its injected hazards; current scores (all at detection
rate 1.00): false-positive rate 0 % on `clean`, ≤ 0.3 % on the single-hazard
scenarios, residuals coming from the backlog just after a delay ends and the
CUSUM recovering after a drift injection.

## Test

```sh
scripts/test_all.sh          # cargo test, go vet + go test -race, lean, corpus verify (Rust and Go)
cargo test --workspace       # Rust only
(cd go && go test ./...)     # Go only: golden corpus + differential_small + unit tests
scripts/verify_corpus.sh     # regenerate corpus twice, check manifest, run both implementations
scripts/differential.sh 20000  # larger differential run, Rust generator vs Go
(cd spec/lean && lean Plausibility.lean)
```

Conformance (ADR 4): Rust and Go reproduce every golden `expected.jsonl`
field by field (floats by bit pattern), and agree on random edge-case streams
(window boundaries, saturating times near `i64::MAX`, NaN/±Inf/−0, sequence
gaps, bursts across rungs, cardinality at the cap, cold expiry). A run of
5 000 streams × 300 records was identical.

Benchmarks (Apple Silicon): `cargo bench -p plausibility-core` gives
10–15 ns/sample at 100–65 536 series; `go test ./go/core -bench Observe
-benchmem` gives about 21 ns/op, 0 allocs/op. Both are well under the 1 µs
target.

## Choices and deviations

All values the design left open (flag bits, penalties, thresholds, defaults,
simulator encoding) are in `SPEC.md`, along with the deviations: ruVector
roles are traits with local implementations since it can't be fetched here;
the golden `expected.jsonl` comes from the Rust reference, not yet from an
executable Lean model; the Go processor is written against an in-repo model of
pdata; no Kani harnesses (task constraint); no loom.

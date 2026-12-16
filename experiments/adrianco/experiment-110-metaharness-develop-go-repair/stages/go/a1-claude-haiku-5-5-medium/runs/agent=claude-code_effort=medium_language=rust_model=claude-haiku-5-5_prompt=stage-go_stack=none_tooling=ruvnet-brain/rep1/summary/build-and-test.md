# Build and test

Requires a stable Rust toolchain (tested with cargo 1.100), Go 1.22+ for `go/core`,
and Go 1.26 for `go/processor`. Nothing needs cgo.

## Build

```sh
cargo build --release
```

## Run the simulator

```sh
# one scenario: simulate, run the hot path, score against ground truth
cargo run --release -p plausibility-sim -- run --scenario scenarios/06-too-rapid.toml --out out

# all scenarios (exit code 1 if any hot-path hazard is undetected)
cargo run --release -p plausibility-sim -- all --out out
```

`out/<scenario>/` then holds `input.jsonl`, `ground_truth.jsonl`, `output.jsonl`
(verdict records) and `score.json`. Other CLI commands: `generate`, `filter`, `score`,
`compare`, `corpus update [--write]`, `corpus verify`.

## Rust tests

```sh
cargo test                            # unit, property, no-allocation and corpus tests
cargo bench -p plausibility-core      # latency benchmark, 100 000 series
```

## Go tests

The golden-corpus data files are git-ignored, so generate them first from the repo
root, otherwise `corpus_test.go` skips each scenario:

```sh
cargo run --release -p plausibility-sim -- corpus update --write
```

Then:

```sh
cd go/core
go build ./...
go test ./...                         # unit, property and golden corpus tests
go run ./cmd/plausibility-go filter ../../corpus/00-clean/input.jsonl --out /tmp/go.jsonl
../../target/release/plausibility-sim compare ../../corpus/00-clean/expected.jsonl /tmp/go.jsonl

cd ../processor
go test ./...                         # processor tests (collector test helpers)
```

## What the tests cover

- `plausibility-core/src/*`: verdict layout/decode, confidence, sketch.
- `plausibility-core/tests/hot_path.rs`: each hot hazard (1,3–8), every ladder rung,
  de-escalation, dedup, global budget, cardinality-cap fail-open, cold-path expiry, and
  a randomised property test (accounting `Σ(1+suppressed)=samples`,
  `SUMMARISED ⇔ suppressed>0`, confidence soundness, no cold bits set by the hot path).
- `plausibility-core/tests/no_alloc.rs`: counting allocator proves `observe`/`tick`/
  `flush` allocate nothing.
- `plausibility-sim/tests/sim.rs`: determinism, JSON round-trip (NaN/Inf), every hot
  hazard detected with false-positive ≤ 0.1 %, all four rungs in the burst scenario,
  `corpus verify`.
- `go/core/core_test.go` + `corpus_test.go`: mirror of the Rust suite plus the golden
  corpus comparison.
- `go/processor/processor_test.go`: aggregate accounting, pass-through, and the three
  fail-open panic paths.

# Plausibility

A filter for observability data that attaches a 16-byte confidence verdict to every
sample (see `docs/PRFAQ.md`, `docs/DESIGN.md`, `docs/adr/`). This repository is at
**milestones 1, 2 and 3**, with the Lean model of the hot path (ADR 9) from milestone 4:

| path | what |
| --- | --- |
| `SPEC.md` | the normative verdict format and hot-path rules, simulator and scoring rules |
| `crates/plausibility-core` | Rust reference hot path: seven checks, spike ladder, 16-byte verdict, bounded state; no dependencies, no allocation per sample |
| `crates/plausibility-sim` | deterministic simulator, JSON Lines stream, reference runner, scorer, corpus tooling |
| `scenarios/` | the ten single-hazard scenarios plus a clean run |
| `corpus/manifest.tsv` | the golden corpus manifest (hashes; files are regenerated) |
| `go/core` | native Go port of the hot path (ADR 3): standard library only, no cgo, no allocation per sample; identical records to the Rust core |
| `go/core/cmd/plausibility-go` | Go runner: `filter`, `compare`, `corpus verify` |
| `go/processor` | the `plausibility` OpenTelemetry Collector processor (metrics and logs), verdicts as OTLP attributes |
| `spec/lean` | the Lean 4 executable model of the hot path (ADR 9): produces `expected.jsonl`, proved facts, open properties (see its README) |

Not yet built: FFI crate, cold path (ruVector), visualisation, control contract and filter, model filter.
The hot paths deliberately depend on nothing, including ruVector (ADR 10): `go/core`
is its own Go module with no requirements; only `go/processor` depends on the Collector.

## Build

Requires a stable Rust toolchain (tested with cargo 1.100).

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

`out/<scenario>/` then holds `input.jsonl` (the hot-path input stream),
`ground_truth.jsonl`, `output.jsonl` (verdict records) and `score.json`.

Other commands:

```sh
plausibility-sim generate --scenario <f.toml> --out <dir>   # input + ground truth only
plausibility-sim filter <input.jsonl> [--out <file>]        # reference hot path over a stream
plausibility-sim score --truth <gt.jsonl> --output <out.jsonl>
plausibility-sim compare <expected.jsonl> <actual.jsonl>    # field-by-field conformance
plausibility-sim filter-many <in_dir> <out_dir>             # batch runner for differential tests
plausibility-sim corpus update [--write]                    # rewrite manifest (and files)
plausibility-sim corpus verify                              # regenerate and check
```

(`cargo run --release -p plausibility-sim -- <command>` or `target/release/plausibility-sim`.)

## Tests

```sh
cargo test                # all unit, property, no-allocation and corpus tests
cargo bench -p plausibility-core   # latency benchmark, 100 000 series
```

What the tests cover:

* `plausibility-core/src/*`: verdict layout and decoding, confidence, sketch.
* `plausibility-core/tests/hot_path.rs`: each hot-path hazard (1, 3, 4, 5, 6, 7, 8),
  every ladder rung, de-escalation, dedup, global budget, cardinality cap fail-open,
  cold-path expiry, and a randomised property test of accounting (`Σ(1 + suppressed)`
  equals samples in), `SUMMARISED ⇔ suppressed > 0`, confidence soundness and that
  the hot path never sets cold-path flags.
* `plausibility-core/tests/no_alloc.rs`: a counting global allocator proves
  `observe`, `tick` and `flush` allocate nothing.
* `plausibility-sim/tests/sim.rs`: determinism, JSON round-trip (including NaN/Inf),
  every hot hazard detected in its scenario with false-positive rate ≤ 0.1 %, all four
  rungs reached in the burst scenario, and `corpus verify`.

Benchmark on the development machine (Apple silicon, release): p50 41 ns, p99 125 ns
per `observe` at 100 000 series, against the 1 µs target.

## Go: core and Collector processor (milestone 3)

Requires Go 1.26 or later (tested with go 1.27). `go/core` and `go/processor` are two
modules tied together by `go/go.work`; the processor uses Collector `v1.73.0` /
`v0.167.0` modules.

```sh
# materialise the golden corpus files (the Go tests also do this when they are missing)
cargo run --release -p plausibility-sim -- corpus update --write

cd go
go test ./core/... ./processor/...        # all Go tests (builds the Rust release binary for the differential test)
go test -short ./core/...                 # skip the Rust differential test
go test -race ./processor/...             # processor with the race detector
go test -run XXX -bench . ./core/         # latency benchmark, 100 000 series

# more differential streams, another seed
PLAUSIBILITY_DIFF_STREAMS=20000 PLAUSIBILITY_DIFF_SEED=777777 go test -run Differential ./core/

# the Go runner, cross-checked by the Rust comparator
go run ./core/cmd/plausibility-go corpus verify --root ..
go run ./core/cmd/plausibility-go filter ../corpus/06-too-rapid/input.jsonl --out /tmp/go.jsonl
../target/release/plausibility-sim compare ../corpus/06-too-rapid/expected.jsonl /tmp/go.jsonl
```

What the Go tests cover:

* `go/core/core_test.go`: the Rust hot-path tests ported (every hazard, every rung,
  de-escalation, dedup, global budget, cap fail-open, cold expiry, verdict layout and
  decoding, sketch), the randomised accounting/soundness property test, exact Rust
  `{:?}` float formatting, and a zero-allocation test of `Observe`/`Tick`/`Flush`.
* `go/core/corpus_test.go`: **the golden corpus**. Checks each recorded `input.jsonl` and
  `expected.jsonl` against the SHA-256 in `corpus/manifest.tsv`, runs the Go core and
  compares field by field (f64 by bits, ADR 4); also checks that Go's JSON output is
  byte-identical to the Rust reference's.
* `go/core/diff_test.go`: **differential testing** (SPEC.md 9.1). 2 000 random
  edge-case streams (≈1.6 M input lines) through Go and through the Rust core via
  `plausibility-sim filter-many`; every record must match. This test alone reaches
  100 % statement coverage of `Observe`, `Tick`, the timer wheel and the aggregates. A
  20 000-stream run (15.5 M lines, 13 M records) was also identical.
* `go/processor/processor_test.go`: factory and lifecycle, YAML config through
  `confmap`, validation, verdict attributes and the wire verdict, hazards over OTLP
  (counter wrap, NaN, bounds, delay, sequence attribute), series identity, a burst
  climbing all four rungs with every input point accounted for, missing points from the
  ticker and from `tick_on_batch`, staleness markers passing through, cap fail-open,
  panic recovery with `UNCHECKED`, histogram pass-through, and log floods collapsing.
* `go/processor/corpus_test.go`: **the golden corpus through OTLP**. Every sample is sent
  through the processor as a one-point gauge/sum batch, ticks drive the timer and flush
  is shutdown; records read back from the OTLP attributes equal `expected.jsonl`
  (all fields but the sketch, which OTLP does not carry).

Benchmark on the development machine (Apple silicon): 34 ns per `Observe` at 100 000
series, 0 allocations.

### Using the processor

Add it to a Collector built with the OpenTelemetry Collector Builder (`ocb`), pointing
the module at this repository with a `replaces` entry:

```yaml
# builder-config.yaml (excerpt)
processors:
  - gomod: plausibility/go/processor v0.0.0
replaces:
  - plausibility/go/processor => /path/to/this/repo/go/processor
  - plausibility/go/core => /path/to/this/repo/go/core
```

```yaml
# collector config (excerpt); every key is optional
processors:
  plausibility:
    max_series: 100000         # bounded state; beyond it data passes with UNCHECKED
    window: 1s                 # spike-ladder window
    global_budget: 100000
    sample_keep: 10
    cold_mode: disabled        # agent tier; "required" at the gateway (no cold path yet)
    tick_interval: 1s          # background staleness timer (missing records)
    tick_on_batch: true
    sequence_attribute: plausibility.seq
    wire_verdict: false        # also attach the 16-byte verdict as bytes
    defaults:
      kind: auto               # cumulative monotonic sums are counters
      expected_interval: 10s
      max_lag: 2s
      max_skew: 1s
    metrics:
      http.server.request.duration: { kind: gauge, min: 0, max: 60000, max_step: 5000, expected_interval: 1s }
    logs:
      expected_interval: 1h
      budget: 0                # 0 = derived from the window and interval
      emit_missing: false
service:
  pipelines:
    metrics: { receivers: [otlp], processors: [plausibility], exporters: [otlp] }
```

Each judged point gets `plausibility.confidence`, `plausibility.flags`,
`plausibility.action`, `plausibility.suppressed`, `plausibility.lag_ms`,
`plausibility.rung` and `plausibility.threshold_version`. Points absorbed by the spike
ladder are removed and reappear as run/summary points carrying `plausibility.kind`,
`count`, `sum`, `min` and `max`; missing series produce points with the OTLP *no
recorded value* flag. The full mapping is SPEC.md section 11. `ocb` is not installed on
the development machine, so the builder configuration has not been exercised; the
processor is tested through its factory and `processorhelper` instead.

## Current scores

`plausibility-sim all`: all seven hot-path hazards detected (time to detect 0.5–5.3 s),
0 false positives across all scenarios. Zeroed, coordination and degradation are
cold-path hazards and are reported as `n/a` until the cold path exists.

## Lean model (ADR 9)

`spec/lean` is the hot path in Lean 4 (v4.37.0, no dependencies). It is the producer of the
golden corpus's `expected.jsonl`: its output is byte-identical to the recorded files, and
the manifest's producer column reads `lean-model`. Build and run it, with the proved and
open properties, from `spec/lean/README.md`:

```sh
cd spec/lean && lake build               # the executable: .lake/build/bin/plausibility-lean
./scripts/generate-corpus.sh             # reproduce every manifest hash with the Lean model
cargo test -p plausibility-sim --test lean_model -- --nocapture   # corpus + random streams vs the Rust reference
```

The Rust integration test `tests/lean_model.rs` runs the executable on every recorded
scenario and on random edge-case streams (generated in Rust, `PLAUSIBILITY_LEAN_STREAMS`,
`PLAUSIBILITY_LEAN_SEED`), and requires identical output.

## Changing behaviour

A change to hot-path behaviour starts in `SPEC.md`, then the Rust code **and** `go/core`,
then the Lean model (`spec/lean`, which must agree with the Rust output on the corpus and on
the random streams), then `plausibility-sim corpus update --write`; the changed manifest rows
are committed with it, and `go test ./core/...` must pass against them.

# Plausibility

A plausibility filter for observability data. It judges every sample for the ten sensor-metric
hazards and attaches a 16-byte verdict: a confidence, a flag per hazard, and the accounting for
anything the load-shedding ladder suppressed. Read `docs/PRFAQ.md` and `docs/DESIGN.md` for the
purpose, and `SPEC.md` for the exact behaviour of this version.

This tree is stage 3 of the build (milestones 1, 2 and 3 of `TASK.md`, plus the Lean model):

- `SPEC.md`: the verdict format, the hot-path rules, the stream and record formats, the simulator
  model and the scoring rules. Every value the ADRs left open is chosen there.
- `crates/plausibility-core`: the Rust reference hot path. No dependencies, no allocation per
  sample, no I/O.
- `crates/plausibility-stream`: the JSON Lines codec for the input stream and output records
  (ADR 4).
- `crates/plausibility-sim`: the deterministic simulator, ground truth, scorer and golden corpus
  (ADR 12, ADR 4).
- `go/core`: the native Go port of the hot path (ADR 3). No cgo, standard library only, no
  ruVector (ADR 10). It produces verdicts identical to the Rust core on the same input.
- `go/stream`: the Go JSON Lines codec for the input stream and output records (ADR 4).
- `go/processor`: the `plausibility` OpenTelemetry Collector processor (ADR 3), wrapping
  `go/core` for metrics and logs and emitting verdicts as OTLP attributes (ADR 2).
- `scenarios/`: the clean run and the ten single-hazard scenarios, as TOML.
- `corpus/manifest.tsv`: the golden corpus manifest (SHA-256 per file). The generated files are
  git-ignored.
- `spec/lean/`: the Lean 4 executable model of the hot path (ADR 9), compiled to a native
  executable and compared record-by-record against the golden corpus. See "The Lean model"
  below and `spec/lean/README.md`.

Not in this stage: the cold path and ruVector (ADR 10), the FFI crate,
Kubernetes packaging (ADR 21), and the visualisation. Kani and loom (ADR 9) are not used
in this stage. The Go processor's cold-path client is off
by default (ADR 8), so it starts on a default threshold table. Hazards 2, 9 and 10, and the
redundancy part of hazard 4, need the cold path. Without it the filter marks those samples
`UNCHECKED`, which is the required behaviour (ADR 7), so the scenarios for those hazards are
expected to go undetected here and are scored as such.

## Requirements

- Rust 1.87 or newer (the code uses `is_multiple_of`). Tested with Rust 1.100.
- Go 1.24 or newer for the Go port. Tested with Go 1.27.4.
- Cargo fetches `serde`, `serde_json`, `toml` and `sha2` for the simulator. The core crate has
  no dependencies.
- The Go processor fetches the OpenTelemetry Collector modules (v1.73.0, collector v0.167.0) for
  `pdata`, `component`, `consumer`, `confmap` and `processor`. `go/core` and `go/stream` use only
  the standard library.
- Lean 4.37.1 via `elan` for the Lean model in `spec/lean` (ADR 9). Tested with
  Lake 5.0.0 and Lean 4.37.1.

## Build

```sh
cargo build --workspace            # debug build
cargo build --workspace --release  # optimised build, used by the benchmark

cd go && go build ./...            # Go core, stream codec and processor

cd spec/lean && lake build         # Lean 4 model -> .lake/build/bin/plausibility-lean
```

## The Go port

`go/core` is a native port of `plausibility-core` (ADR 3): the same seven hot-path checks, spike
ladder, 16-byte verdict, template clusters and deadline heap, with the same saturating and
floor-division arithmetic. It uses only the standard library and no cgo. `go/stream` ports the
JSON Lines codec, including the decimal-string encoding of integers above 2^53 and the
`"NaN"` / `"+Inf"` / `"-Inf"` float strings (ADR 4).

Conformance is checked against the same golden corpus as the Rust core
(`go/stream/stream_test.go`, `TestGoldenCorpus`): it runs every scenario in `corpus/` through
`go/stream.RunLines` and compares each record field by field with `expected.jsonl` — floats by
bit pattern, all NaNs equal, sketch buckets included. The corpus files are git-ignored, so if
`corpus/<scenario>/` is missing the test skips; regenerate them with
`cargo run --release -p plausibility-sim -- corpus update`.

`go/processor` registers the `plausibility` processor for the metrics and logs pipelines. A
series is identified by an FNV-1a hash of the metric name (or, for logs, resource and scope) plus
the sorted data-point attributes; sequence numbers are assigned per series. Gauge and sum points
feed the filter with their value, histogram points with their sum (or count when there is no
sum), and log records as presence samples with value 1.0. A kept sample is stamped in place;
run, summary and dropped records replace the suppressed points with a new point carrying the
record's summary values, and `missing` records are emitted as a synthetic `plausibility.record`
gauge. Each verdict is emitted as OTLP attributes (ADR 2):

| Attribute | Type | Meaning |
|-----------|------|---------|
| `plausibility.confidence` | int | 0–255, from the flags |
| `plausibility.flags` | int | flag bits, format version 1 |
| `plausibility.action` | string | `PASS`, `ANNOTATE`, `DEDUP`, `SUMMARISE` or `SAMPLE` |
| `plausibility.suppressed` | int | samples the record stands for beyond itself |
| `plausibility.lag_ms` | int | maximum event-to-arrival lag, floor milliseconds |
| `plausibility.rung` | string | ladder rung `"0"`–`"3"` |
| `plausibility.threshold_version` | int | table version in force |
| `plausibility.record` | string | `sample`, `run`, `summary`, `dropped` or `missing` |
| `plausibility.series` | string | effective series id (decimal) |
| `plausibility.count`, `plausibility.sum`, `plausibility.min`, `plausibility.max` | int / double | run and summary records only |

Configuration:

```yaml
processors:
  plausibility:
    max_series: 100000      # series state cap; beyond it, samples pass with UNCHECKED
    table_version: 0        # version of the default threshold table
    # table_file: /etc/plausibility/table.jsonl   # optional: first line must be a table item
```

A panic in the core is recovered and the batch is passed through stamped `UNCHECKED`
(ADR 7). The cold-path gRPC client is off by default (ADR 8); without a `table_file` the
processor runs on the default table, so every verdict carries `UNCHECKED` until a cold path
publishes a table. To use the processor, add `go/processor`'s `NewFactory` to an OpenTelemetry
Collector Builder (`ocb`) distribution; no `ocb` distribution is built in this stage.

Run the Go tests:

```sh
cd go && go vet ./... && go test ./...
```

## The Lean model

`spec/lean` holds a Lean 4 executable model of the hot path (ADR 9): the verdict,
threshold tables, sketch and the full state machine in `Plausibility/`, with no
third-party dependencies. It is the tie-breaker between `SPEC.md` and the
implementations. `lake build` produces `.lake/build/bin/plausibility-lean`, which
reads a lossless pipe-delimited intermediate format (floats as 16 hex digits of
their bit pattern) and writes one line per record. `spec/lean/convert.py`
translates the corpus JSON Lines into and out of that format, and
`spec/lean/compare.py` runs the executable over every scenario and compares its
output line-by-line, bit for bit, with the Rust reference's `expected.jsonl`:

```sh
cd spec/lean && lake build
python3 spec/lean/compare.py            # from the repo root; all 11 scenarios
python3 spec/lean/compare.py clean      # one scenario
lake env lean --run tests/run_tests.lean
```

Verified: all 11 scenarios match exactly (16218 records each, except
`infrequent` 16173, `missing` 16159 and `too_rapid` 18618). Proved in Lean (no
`sorry`, no `axiom`): confidence bounds and the `MISSING`/`SUMMARISED` values,
the four `rungFor` bands, `SUMMARISED` iff `suppressed > 0`, `lagMsOf` bounds,
and accumulator count increments. Accounting, fail-open, determinism, flag
soundness/completeness, no-hidden-hazards, summary exactness and sketch total
preservation are listed as OPEN in `spec/lean/README.md`. Kani and loom are not
used. The model assumes saturating Rust integer arithmetic is far from
saturation on corpus inputs (only `lag_ms`/`suppressed` are capped, as in Rust);
see `spec/lean/README.md` for the full format and assumptions.

## Run the tests

```sh
cargo test --workspace
```

This runs, among others:

- unit tests for the verdict layout, flag bits, penalties, sketch, table validation and clusters;
- behaviour tests for every hot-path check, the spike ladder, retire, the cap, cold validity and
  table installs (`crates/plausibility-core/tests/hot_path.rs`);
- randomised invariant tests over 400 streams (`tests/properties.rs`): every sample is accounted
  for, reserved bits are zero, confidence follows the flags, and suppression is always visible;
- a zero-allocation test for steady-state `observe` (`tests/no_alloc.rs`);
- the simulator tests: every scenario meets its expectation, the clean run has no false positives,
  generation is deterministic, and the golden corpus matches its manifest.

Lint:

```sh
cargo clippy --workspace --all-targets
```

## Run the simulator

The simulator takes a scenario, generates the hot-path input stream and the ground truth, runs
the reference core over the stream, and scores the verdicts.

```sh
# One scenario, with its files written to runs/zeroed/
cargo run --release -p plausibility-sim -- run scenarios/corrupt.toml --out runs/corrupt

# Every scenario in scenarios/, each checked against its expectation
cargo run --release -p plausibility-sim -- scenarios

# Score an existing run
cargo run --release -p plausibility-sim -- score runs/corrupt/truth.jsonl runs/corrupt/output.jsonl
```

`run --out DIR` writes four files:

| File | Contents |
|------|----------|
| `input.jsonl` | the hot-path input stream: a table, samples, ticks, a final flush |
| `truth.jsonl` | ground truth: one line per injection, with its hazard, signal, interval and grace |
| `output.jsonl` | the reference core's output records |
| `score.txt` | the scoreboard for the run |

A scoreboard looks like this (the numbers are from the committed scenarios):

```
scenario: corrupt
  hazard          #  path     expect   detected   time-to-det  unchecked  result
  corrupt         4  hot      detect   yes            0.048 s       100%  PASS
  records 16218  samples 16214  false-positive samples 0 (0.0000%)
```

`detected` is whether a record for the injected signal carries the hazard's flag within the
injection and its grace period. `unchecked` is the share of the overlapping records marked
`UNCHECKED`. The cold-path hazards (zeroed, coordination, degradation) show `cold`, `miss` and
`UNCHECKED` on every record. That is the expected hot-path result.

The scenario files are TOML. A scenario names a seed, a duration and the injections:

```toml
name = "missing"
seed = 1
duration_s = 900

[[injection]]
hazard = "missing"
signal = "svc.throughput_rps{a}"
start_s = 300
end_s = 360
```

The ten hazards are `missing`, `zeroed`, `overflow`, `corrupt`, `out_of_order`, `too_rapid`,
`infrequent`, `delayed`, `coordination` and `degradation`. Section 10 of `SPEC.md` gives what
each one does to the signal.

## The golden corpus

`corpus/manifest.tsv` is checked in. It records, for each scenario, the SHA-256 of the scenario
file and of the generated input, ground truth and reference output, with record counts.

```sh
cargo run --release -p plausibility-sim -- corpus verify   # regenerate in memory and compare
cargo run --release -p plausibility-sim -- corpus update   # rewrite the manifest and corpus/<scenario>/
```

`verify` is what the test suite runs. It works from a clean checkout because it regenerates
everything in memory. `update` also writes the large files into `corpus/<scenario>/`
(about 90 MB, git-ignored). A change in behaviour must come with an updated manifest in the same
change, and the reason for it.

The reference output comes from `plausibility-core`. The Go port in `go/stream` reproduces each
`expected.jsonl` exactly, field by field, with f64 compared by bit pattern (ADR 4); see
`TestGoldenCorpus` under "The Go port" above. The Lean model in `spec/lean` reproduces each
`expected.jsonl` exactly too (floats by bit pattern, sketch buckets included); see
`python3 spec/lean/compare.py` under "The Lean model" above.

## Benchmark

```sh
cargo bench -p plausibility-core --bench observe
```

The benchmark times `observe` in batches of 64 samples with `std::time::Instant`, so each figure
includes a little timer overhead. It reports per-sample cost across batches. The first run is a
warm-up of two seconds of samples; the measured run follows on the same timeline.

Measured on an Apple M5 Pro (release profile, one thread):

| Workload | Series | Mean | p50 | p99 | p99.9 |
|----------|-------:|-----:|----:|----:|------:|
| steady, one sample per series per window | 1 000 | 71 ns | 68 ns | 80 ns | 214 ns |
| steady, one sample per series per window | 100 000 | 115 ns | 107 ns | 226 ns | 317 ns |
| 10% of series at 40 x budget (ladder active) | 100 000 | 33 ns | 31 ns | 59 ns | 119 ns |

The ADR 7 target is about 1 µs per sample with 100 000 series. The steady case at 100 000 series
is about 115 ns mean and 226 ns at p99 on this machine, so the target holds with margin. The
steady case is slower than the 1 000-series case because the state no longer fits in cache. The
spike case is cheaper because the bursting samples are merged into records rather than each
producing one. These figures are for the Rust core only. The Go port and other hardware will
differ.

## Layout

```
Cargo.toml                       workspace
SPEC.md                          the specification of this version
crates/
  plausibility-core/             hot path (no dependencies)
    src/verdict.rs               16-byte verdict, flag bits, penalty table
    src/config.rs                parameters, series configuration, threshold tables, clusters
    src/filter.rs                the state machine: observe, tick, retire, flush
    src/record.rs                samples, records, sinks
    src/sketch.rs                bucket sketch for summaries
    tests/                       behaviour, properties, zero-allocation tests
    benches/observe.rs           latency benchmark
  plausibility-stream/           JSON Lines codec (input stream and output records)
  plausibility-sim/              simulator, ground truth, scorer, corpus
    src/model.rs                 three-zone model and its truth signals
    src/generate.rs              discrete-event generation and the injectors
    src/score.rs                 the scorer
    src/corpus.rs                golden corpus manifest, update and verify
    tests/                       scenario, determinism and corpus tests
go/                               native Go port (ADR 3), no cgo
  core/                          hot path: verdict, sketch, config, filter
  stream/                        JSON Lines codec; golden-corpus conformance test
  processor/                     `plausibility` OpenTelemetry Collector processor
scenarios/                       the eleven scenario files
corpus/manifest.tsv              golden corpus manifest
spec/lean/                       Lean 4 executable model of the hot path (ADR 9)
  Plausibility/                  verdict, config, sketch, filter, I/O
  convert.py                     corpus JSONL <-> intermediate format
  compare.py                     differential test against expected.jsonl
  tests/run_tests.lean           unit checks
docs/                            PRFAQ, DESIGN and the ADRs (inputs to this work)
```

## Notes on the choices

- Every value the ADRs left open is in `SPEC.md`: flag bits, penalties, thresholds, the sketch
  layout, the sampling rule and the injection parameters.
- Several choices were made after the first simulator run exposed problems. The interval baseline
  no longer learns from bursts (`SPEC.md` 6.6), and the simulator no longer reports the series that
  stop at the end of a run as missing. A regression test covers the first.
- No ruVector crate or module is used in this stage. ADR 10 keeps it out of the hot path, and
  ADR 12 asks the simulator to use its own PRNG. Its first use is the cold path.
- The Go processor's cold-path gRPC client is off by default (ADR 8); the processor starts on
  a default table, or on a `table_file`. The cold path, visualisation, FFI crate
  and Kubernetes packaging are later stages. The Lean model is in this stage (ADR 9); its
  unproved properties are listed in `spec/lean/README.md`.

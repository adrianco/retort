# Plausibility

A filter for observability data that attaches a 16-byte confidence verdict to every
sample (see `docs/PRFAQ.md`, `docs/DESIGN.md`, `docs/adr/`). This repository is at
**milestones 1, 2 and 3**:

| path | what |
| --- | --- |
| `SPEC.md` | the normative verdict format and hot-path rules, simulator and scoring rules |
| `crates/plausibility-core` | Rust reference hot path: seven checks, spike ladder, 16-byte verdict, bounded state; no dependencies, no allocation per sample |
| `crates/plausibility-sim` | deterministic simulator, JSON Lines stream, reference runner, scorer, corpus tooling |
| `scenarios/` | the ten single-hazard scenarios plus a clean run |
| `corpus/manifest.tsv` | the golden corpus manifest (hashes; files are regenerated) |
| `go/core` | native Go port of the hot path (module `plausibility/core`); standard library only, no cgo |
| `go/core/cmd/plausibility-filter` | Go counterpart of `plausibility-sim filter`, for cross-checking |
| `go/processor` | the `plausibility` OpenTelemetry Collector processor (module `plausibility/processor`) |

Not yet built: the Lean model, the cold path (ruVector), visualisation, the FFI crate,
the control and model filters. The hot path deliberately depends on nothing, including
ruVector (ADR 10).

## Rust reference (milestones 1 and 2)

### Build

Requires a stable Rust toolchain (tested with cargo 1.100).

```sh
cargo build --release
```

### Run the simulator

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
plausibility-sim corpus update [--write]                    # rewrite manifest (and files)
plausibility-sim corpus verify                              # regenerate and check
```

(`cargo run --release -p plausibility-sim -- <command>` or `target/release/plausibility-sim`.)

### Rust tests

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

### Current scores

`plausibility-sim all`: all seven hot-path hazards detected (time to detect 0.5–5.3 s),
0 false positives across all scenarios. Zeroed, coordination and degradation are
cold-path hazards and are reported as `n/a` until the cold path exists.

### Changing behaviour

A change to hot-path behaviour starts in `SPEC.md`, then the code, then
`plausibility-sim corpus update`; the changed manifest rows are committed with it.

## Go port (milestone 3)

The Go hot path is a native port of `plausibility-core` (ADR 3). It produces the same
records as the Rust reference on the same input, checked three ways (ADR 4): the golden
corpus, a randomised differential test against the Rust binary, and the Rust tool's own
`compare`. The Go core has no cgo and no dependencies beyond the standard library
(ADR 10). The Collector processor (`go/processor`) wraps it and emits each verdict as
OTLP data point attributes (ADR 2).

### Layout

| path | what |
| --- | --- |
| `go/core/verdict.go`, `sketch.go`, `table.go`, `util.go` | 16-byte verdict, flags, confidence, sketch, threshold table, integer helpers, FNV-1a series ids |
| `go/core/filter.go` | `Filter`: `Observe`, `Tick`, `Flush`, the seven checks, the spike ladder, aggregates |
| `go/core/internal/stream` | JSON Lines input and record codec (SPEC.md 7), the runner, and the field-by-field comparator |
| `go/core/cmd/plausibility-filter` | `plausibility-filter <input.jsonl> [--out f]`, same output as `plausibility-sim filter` |
| `go/core/*_test.go` | golden corpus, differential, hot-path, unit and benchmark tests |
| `go/processor/config.go`, `factory.go`, `processor.go` | Collector processor: configuration, factory, metrics pipeline |

### Build and test the Go parts

Requires Go 1.26 or later (the processor depends on OpenTelemetry Collector v1.73.0).

```sh
cd go/core
go build ./...
go test ./...            # golden corpus, differential, hot-path, unit tests
go test -race ./...
go test -run xxx -bench Observe .

cd ../processor
go build ./...
go test -race ./...      # processor tests, including the real background tick
```

The golden corpus test reads `corpus/<scenario>/` (git-ignored). Generate it once from
the repository root, before running the Go tests:

```sh
cargo run --release -p plausibility-sim -- corpus update --write
```

The test checks the SHA-256 of every file against `corpus/manifest.tsv`, runs the Go
hot path over each `input.jsonl` and compares the result with `expected.jsonl` field
by field (f64 by bit pattern, all NaNs equal). It fails, rather than skipping, if the
corpus is missing. A second test checks the corpus exercises every hot-path hazard,
every rung and every record kind, so the comparison cannot pass vacuously.

### Differential testing

`differential_test.go` generates seeded random streams biased towards the hard cases:
window boundaries, counter wraps, NaN and infinities, sequence gaps, dense bursts that
climb the whole ladder, and cardinality at the cap. Each stream goes through the Rust
binary (`plausibility-sim filter`) and the Go port, and the records must be identical.
It needs the Rust binary and skips otherwise.

```sh
cargo build --release -p plausibility-sim
cd go/core
go test -run Differential -v .                         # 150 streams
PLAUSIBILITY_STREAMS=5000 go test -run Differential .  # soak: ~12 million records
```

The test also asserts that the generator reaches every hot hazard and rung. A stream
that diverges is kept in the temporary directory for reproduction. The 5 000-stream soak
on this machine compared 11 989 511 records with no difference.

You can also cross-check by hand with the Rust comparator:

```sh
go run ./cmd/plausibility-filter corpus/06-too-rapid/input.jsonl --out /tmp/go.jsonl
target/release/plausibility-sim compare corpus/06-too-rapid/expected.jsonl /tmp/go.jsonl
```

### How the Go hot path maps onto the spec

* Every check, the spike ladder, aggregates, the sketch and the record shapes follow
  `SPEC.md` sections 2 to 5 line for line. The Rust source is the reference for
  any question of detail.
* **Timers.** The Rust filter keeps armed series in a 1024-slot timer wheel. The Go
  filter keeps them in an indexed binary heap ordered by `(deadline, series id)`. SPEC.md
  section 6 makes the wheel an implementation detail and fixes only the order, which the
  heap gives directly. The early return for a tick earlier than the previous one is kept,
  so the fired set and order match Rust exactly.
* **No per-sample allocation.** Series state, the deadline heap and the record buffer are
  allocated in `NewFilter`. `Observe`, `Tick` and `Flush` allocate nothing for series that
  are already registered (`TestHotPathDoesNotAllocatePerSample`; the benchmark reports
  0 allocs/op). Registering a new series is not covered by that test.
  A record passed to a `Sink` is only valid for the duration of the call.
* **Floating point.** Values are only compared, classified and bit-compared, apart from
  the single `max_step` subtraction and the summary `sum`, as ADR 5 requires. The Go code
  has no multiply-add expressions, so the compiler cannot fuse them.
* **Benchmark** (Apple M5 Pro, `go test -bench Observe`): 100 000 series, round-robin
  samples, 119 ns per `Observe`, 0 allocations. That is a mean, not the p50 and p99 the
  Rust benchmark reports, so the two figures are not directly comparable.

### The Collector processor

The processor is registered as `plausibility` and judges OTLP metrics. Gauges are judged
as gauges. A cumulative, monotonic sum is judged as a counter (decreases are `OVERFLOW`).
A delta sum is judged as a gauge, because a delta legitimately falls. Histograms and the
other metric types are forwarded unchanged. Data points with no recorded value (staleness
markers) are forwarded unchanged.

Each data point is observed with its event time (`timestamp`) and its arrival time (when
the processor receives the batch). A background ticker (`tick_interval`) fires missing
series between batches, and `Shutdown` flushes every pending aggregate.

Configuration (all keys optional; defaults shown):

```yaml
processors:
  plausibility:
    max_series: 100000        # series with state; beyond this, samples pass as UNCHECKED
    tick_interval: 1s         # how often missing series are checked between batches
    window: 1s                # ladder window
    expected_interval: 10s    # expected interval of every series
    max_lag: 2s               # arrival - event above this is DELAYED
    max_skew: 1s              # event ahead of arrival by more than this is CORRUPTED
    global_budget: 100000     # samples per window across all series before TOO_RAPID
    sample_keep: 10           # at the sample rung, keep 1 in N

service:
  pipelines:
    metrics:
      receivers: [otlp]
      processors: [plausibility]
      exporters: [otlp]
```

Verdict attributes on every output data point (ADR 2):

| attribute | type | meaning |
| --- | --- | --- |
| `plausibility.confidence` | int | `255 −` the penalties of the set flags (SPEC.md 2.3) |
| `plausibility.flags` | int | hazard bits (SPEC.md 1) |
| `plausibility.action` | string | `pass`, `annotate`, `dedup`, `summarise` or `sample` |
| `plausibility.suppressed` | int | samples this point stands for beyond itself |
| `plausibility.lag_ms` | int | the largest lag of the samples it stands for |
| `plausibility.rung` | string | `pass`, `dedup`, `summarise` or `sample` |
| `plausibility.threshold_version` | int | the threshold table version in force |

A point that stands for a run or a summary carries the last value and the summary's
verdict. A `missing` point carries no value. The processor replaces each input data point
with the records the hot path emits for it: a sample at the `pass` rung becomes one point,
a run or summary becomes one aggregate point, and a sample at the `sample` rung is
represented by the kept sample and its suppressed count. This is the spike ladder's
volume reduction (ADR 6), so the output can have fewer points than the input.

### Processor tests

`go/processor/processor_test.go` runs the factory through the real collector APIs
(`pdata`, `consumertest`, `processortest`). The tests check the verdict attributes on
clean and corrupted points, the counter and delta rules, the missing-series tick, run
accounting across a burst with a flush on shutdown, the cardinality cap, stale and
non-numeric pass-through, configuration validation, and the background ticker end to end.

### Limitations

* **Metrics only.** ADR 3 also calls for the spike ladder over logs; the processor does
  not yet handle logs.
* **Not built into a Collector distribution.** The repository contains the factory
  (`processor.NewFactory`) and tests through the collector's test harness. It has not
  been built into a collector binary or run end to end under a real pipeline.
* **Arrival time is processor time.** Arrival-based checks (lag, the deadline of `missing`,
  the ladder window) measure the pipeline as it reaches the processor, not the source.
* **Series identity** is the 64-bit FNV-1a hash of the metric name and its resource and
  data point attributes. Two distinct series that collide share state. This is the
  SPEC.md 3.1 rule; the probability is negligible at realistic cardinality.
* **Aggregate points** do not carry a start timestamp; only the sample's own point does.
* **Integer values** become doubles on output; integers above 2^53 lose precision.
* **Over-cap series** build a data point template per sample, which costs allocations
  under cardinality overflow. Correctness is unaffected.
* **Cold path** is absent: the processor uses `cold_mode = disabled`, so no record carries
  `ZEROED`, `COORDINATION` or `DEGRADATION`.

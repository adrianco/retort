# Plausibility

A filter for observability data that attaches a 16-byte confidence verdict to every
sample (see `docs/PRFAQ.md`, `docs/DESIGN.md`, `docs/adr/`). This repository is at
**milestones 1 to 3**:

| path | what |
| --- | --- |
| `SPEC.md` | the normative verdict format and hot-path rules, simulator and scoring rules |
| `crates/plausibility-core` | Rust reference hot path: seven checks, spike ladder, 16-byte verdict, bounded state; no dependencies, no allocation per sample |
| `crates/plausibility-sim` | deterministic simulator, JSON Lines stream, reference runner, scorer, corpus tooling |
| `go/core` | native Go port of the hot path (no cgo, stdlib only); passes the same golden corpus |
| `go/processor` | the `plausibility` OpenTelemetry Collector metrics processor; verdicts as OTLP attributes |
| `scenarios/` | the ten single-hazard scenarios plus a clean run |
| `corpus/manifest.tsv` | the golden corpus manifest (hashes; files are regenerated) |

Not yet built: FFI crate, cold path (ruVector), visualisation, Lean model.
The hot path deliberately depends on nothing, including ruVector (ADR 10).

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

## Current scores

`plausibility-sim all`: all seven hot-path hazards detected (time to detect 0.5–5.3 s),
0 false positives across all scenarios. Zeroed, coordination and degradation are
cold-path hazards and are reported as `n/a` until the cold path exists.

## Changing behaviour

A change to hot-path behaviour starts in `SPEC.md`, then the code, then
`plausibility-sim corpus update`; the changed manifest rows are committed with it.

## Go port and Collector processor (milestone 3)

`go/core` (module `github.com/plausibility/plausibility/go/core`) is a line-by-line port of
`plausibility-core` following SPEC.md; it uses only the Go standard library, no cgo, and
allocates nothing per sample. `go/processor` is a separate module that depends on `go/core`
(via a `replace`) and on the Collector `component`, `consumer`, `pdata` and `processor` modules.
Requires Go 1.26 or newer.

```sh
# the golden corpus files are generated, not committed; Go tests read corpus/*/{input,expected}.jsonl
cargo run --release -p plausibility-sim -- corpus update --write
cargo build --release                       # the differential test shells out to the Rust binary

(cd go/core && go test ./...)               # golden corpus, unit tests, no-alloc, differential vs Rust
(cd go/processor && go test -race ./...)    # processor tests
```

Conformance (ADR 4), all comparing records field by field with f64 by bit pattern:

* `TestGoldenCorpus` runs every `corpus/<scenario>/input.jsonl` through the Go core and requires
  `expected.jsonl` exactly (all 11 scenarios).
* `TestDifferentialAgainstRust` generates 200 edge-biased random streams (window boundaries, NaN/Inf/-0,
  counter wraps, sequence repeats, bursts over every rung, cardinality cap, cold-mode expiry, table
  versions), runs them through `plausibility-sim filter` and the Go core, and requires identical output.
  It skips if the Rust binary is not built. `-short` runs 20 streams.
* `TestNoAllocPerSample` asserts `Observe` and `Tick` allocate nothing.

### The `plausibility` processor

Metrics pipelines only. Every gauge and sum data point is judged; histograms and other types pass
through unchecked. A monotonic sum is a `counter`, anything else a `gauge`, unless a `series` rule
says otherwise. The series id is the FNV-1a of the metric name plus sorted resource and point
attributes. Event time is the point timestamp, arrival time is the processor clock.

Every emitted data point carries the verdict as attributes: `plausibility.confidence`, `.action`,
`.rung`, `.flags`, `.hazards` (names), `.suppressed`, `.lag_ms`, `.threshold_version`,
`.format_version`, `.verdict` (the raw 16-byte record, bytes) and `.record` (`sample`, `run`,
`summary` or `missing`). Run and summary points also carry `.count`, `.sum`, `.min`, `.max`; their
value is the last value and `.suppressed` says how many samples they stand for. A series that goes
quiet yields a `missing` point with the OTLP `NoRecordedValue` flag, confidence 0 and the series'
attributes, emitted by the tick timer (`tick_interval`, default 1 s) or the next batch. `Shutdown`
flushes pending aggregates downstream.

```yaml
processors:
  plausibility:
    max_series: 100000          # state bound; further series pass with UNCHECKED
    window: 1s
    global_budget: 100000
    sample_keep: 10
    missing_factor: 3
    infrequent_factor: 2
    threshold_version: 1
    cold_mode: disabled         # "required" marks records UNCHECKED until a cold path exists
    tick_interval: 1s
    series:
      - metric: http.server.requests
        kind: counter
        expected_interval: 1s
        min: 0
        max_lag: 2s
      - metric: process.cpu.utilization
        expected_interval: 5s
        min: 0
        max: 100
        max_step: 60

service:
  pipelines:
    metrics:
      receivers: [otlp]
      processors: [plausibility]
      exporters: [otlp]
```

Add `plausibility.NewFactory()` from `github.com/plausibility/plausibility/go/processor` to the
factories of a custom Collector build (for example with `ocb`). Building a full distribution is not
part of this repository; the processor is tested against the Collector's `consumertest` and
`processortest` helpers. With `cold_mode: required` and no cold path in this milestone, records are
`UNCHECKED`, as ADR 7 specifies for an expired cold path.

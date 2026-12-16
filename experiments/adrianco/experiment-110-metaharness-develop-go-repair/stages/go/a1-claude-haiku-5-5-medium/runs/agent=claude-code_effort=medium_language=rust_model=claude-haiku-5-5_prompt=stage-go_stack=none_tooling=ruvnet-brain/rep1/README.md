# Plausibility

A filter for observability data that attaches a 16-byte confidence verdict to every
sample (see `docs/PRFAQ.md`, `docs/DESIGN.md`, `docs/adr/`). This repository is at
**milestones 1, 2 and 3**:

| path | what |
| --- | --- |
| `SPEC.md` | the normative verdict format and hot-path rules, simulator and scoring rules |
| `crates/plausibility-core` | Rust reference hot path: seven checks, spike ladder, 16-byte verdict, bounded state; no dependencies, no allocation per sample |
| `crates/plausibility-sim` | deterministic simulator, JSON Lines stream, reference runner, scorer, corpus tooling |
| `go/core` | native Go port of the hot path (module `plausibility/core`): standard library only, no cgo |
| `go/core/cmd/plausibility-go` | Go hot path over a JSON Lines stream, same output format as `plausibility-sim filter` |
| `go/processor` | OpenTelemetry Collector metrics processor `plausibility` wrapping `go/core` (module `plausibility/processor`) |
| `scenarios/` | the ten single-hazard scenarios plus a clean run |
| `corpus/manifest.tsv` | the golden corpus manifest (hashes; files are regenerated) |

Not yet built: FFI crate, cold path (ruVector), visualisation, Lean model.
The hot path deliberately depends on nothing, including ruVector (ADR 10).

## Go port (milestone 3)

`go/core` is a line-by-line port of `crates/plausibility-core`. It implements the same
flag bits, verdict wire format, integer arithmetic, spike ladder and record order, and
it is checked against the same golden corpus as the Rust core (ADR 4). Two parts are
written differently but do not change output: the staleness timer is a min-heap keyed
by `(deadline, series id)` instead of a timer wheel, and the series index is a Go map
instead of open addressing. Both produce the order SPEC.md section 6 fixes.

Requires Go 1.22 or later for `go/core` and Go 1.26 for `go/processor`
(the Collector dependencies require it). Neither needs cgo.

```sh
cd go/core
go build ./...
go test ./...                          # unit, property and golden corpus tests
go run ./cmd/plausibility-go filter ../../corpus/00-clean/input.jsonl --out /tmp/go.jsonl
../../target/release/plausibility-sim compare ../../corpus/00-clean/expected.jsonl /tmp/go.jsonl

cd ../processor
go test ./...                          # processor tests (collector test helpers)
```

The golden corpus test (`go/core/corpus_test.go`) reads `corpus/<scenario>/input.jsonl`
and compares its output with `expected.jsonl` field by field, floats by bit pattern.
Those files are git-ignored, so generate them first from the repository root:
`cargo run --release -p plausibility-sim -- corpus update --write`. Without them the
test skips each scenario and reports it.

Beyond the corpus, the two implementations were compared on 55 extra streams (11
scenarios × 5 seeds, about 358 000 records) with `plausibility-sim compare`; all
agreed.

### Collector processor

`go/processor/plausibilityprocessor` registers the `plausibility` processor for
metrics. It judges every numeric gauge and sum data point with the Go hot path and
emits the output of the filter as OTLP gauge data points, with the verdict in
attributes (ADR 2):

| attribute | type | meaning |
| --- | --- | --- |
| `plausibility.confidence` | int | 0–255 |
| `plausibility.flags` | int | hazard bits (SPEC.md section 1) |
| `plausibility.action` | string | `pass`, `annotate`, `dedup`, `summarise`, `sample` |
| `plausibility.suppressed` | int | samples this point stands for beyond itself |
| `plausibility.lag_ms` | int | event-to-arrival lag |
| `plausibility.rung` | string | ladder rung |
| `plausibility.threshold_version` | int | threshold table version |
| `plausibility.kind` | string | `sample`, `run`, `summary` or `missing` |
| `plausibility.count` | int | values aggregated (1 for a single sample) |
| `plausibility.sum`, `.min`, `.max` | double | on runs and summaries only |

Points that the ladder suppresses are not forwarded one by one: a run or summary is
emitted as a single point when the filter closes it, and a point that a missing
series produces appears when the series is overdue. `Σ(1 + suppressed)` over the
output equals the input count, and `shutdown` flushes pending aggregates. Other metric
types (histograms, summaries, exponential histograms) pass through unchanged. Output
points are gauges even for monotonic sums; the monotonic flag is used only to select
the counter rules.

Configuration (all optional):

```yaml
processors:
  plausibility:
    max_series: 1024          # bounded state; beyond it samples pass with flag UNCHECKED
    window: 1s                # ladder and global window
    expected_interval: 10s    # nominal sampling interval of every series
    max_lag: 2s               # lag above which DELAYED is set
    sample_keep: 10           # at the sample rung, keep 1 in N
    global_budget: 100000     # samples per window across all series
```

Fail-open behaviour: the processor never drops or blocks telemetry because of its own
failure. A sample beyond `max_series` passes with `UNCHECKED`. If the filter panics on a
data point, that point is forwarded unchanged with `plausibility.flags` set to `UNCHECKED`
(confidence 223, action `pass`) and the pipeline keeps running; a panic in the time-driven
close is recovered and the batch is still returned. Both paths are covered by
`processor_test.go` (`TestPanickingFilterPassesUnchecked`, `TestPanicAfterEmitIsNotDuplicated`,
`TestTickPanicDoesNotFailConsume`).

The processor is per-series with the default thresholds; per-series configuration
will come with the control contract (ADR 13).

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

A change to hot-path behaviour starts in `SPEC.md`, then the Rust code, then
`plausibility-sim corpus update`; the changed manifest rows are committed with it.
The same change must be made in `go/core`; `go test ./...` there fails until it is.

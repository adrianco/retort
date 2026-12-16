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
| `go/core` | native Go port of the hot path (no cgo, standard library only), identical verdicts to the Rust core |
| `go/processor` | the `plausibility` OpenTelemetry Collector processor: verdicts as OTLP attributes |
| `go/cmd/plausibility-filter` | Go hot path over a JSON Lines stream, same output format as the Rust `filter` command |

Not yet built: the FFI crate, cold path (ruVector), visualisation, Lean model, and the
spike ladder acting on the OTLP stream (see "Go processor" below).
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
(cd go && go test ./...)           # Go port: corpus, unit, property, differential and processor tests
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

## Go port and Collector processor

`go/` is a separate Go module (`module plausibility`, Go 1.23+). The hot path in
`go/core` is a line-by-line port of `plausibility-core` (`filter.rs`, `verdict.rs`,
`table.rs`, `sketch.rs`), with no cgo and no non-standard dependencies. The only
third-party modules are the OpenTelemetry Collector ones, used by `go/processor`.

### Build and test

```sh
cd go
go build ./...
go test ./...        # core: golden corpus, unit, property and differential tests; processor: unit tests
go vet ./...
```

The golden corpus test reads `corpus/<scenario>/input.jsonl` and `expected.jsonl`,
which are not committed (`corpus/*/` is ignored). Materialise them first from the Rust
side:

```sh
cargo run --release -p plausibility-sim -- corpus update --write
```

What the Go tests cover:

* `core/golden_test.go`: every row of `corpus/manifest.tsv` is checked. The file hashes
  and record counts must match the manifest, and the Go hot path must reproduce
  `expected.jsonl` field by field, f64 compared by bit pattern (ADR 4, layer 1).
* `core/differential_test.go`: 300 random edge-biased streams (window boundaries,
  counter wraps, NaN and Inf, sequence gaps, bursts across every rung, cardinality at a
  small cap, ticks and flushes) are run through the Go core and through the Rust
  binary, and the records must match. It needs `target/release/plausibility-sim`
  (or `$PLAUSIBILITY_SIM`) and is skipped otherwise. A failing stream is saved under
  the system temp directory. (ADR 4, layer 2; a run of 300 streams compared 448 771
  records identical.)
* `core/verdict_test.go`: the 16-byte layout matches the Rust test bytes, every decoder
  rejection, confidence, sketch keys, saturating arithmetic, and JSON float round trips.
* `core/filter_test.go`: each hazard, the ladder rungs, dedup runs, the cardinality cap
  (fail open), cold-required marking, missing order and once-only firing, tick
  ordering, flush order, and a randomised property test of accounting
  (`Σ(1 + suppressed)` equals samples in, `SUMMARISED` iff `suppressed > 0`, no cold
  bits set by the hot path).
* `processor/processor_test.go`: attributes on a clean point, corrupted and overflowed
  values, staleness on a later batch, pass-through of other metric types, the cap, config
  validation and the factory.

To compare the Go and Rust outputs by hand:

```sh
go run ./cmd/plausibility-filter filter ../corpus/00-clean/input.jsonl --out /tmp/go.jsonl
../target/release/plausibility-sim compare ../corpus/00-clean/expected.jsonl /tmp/go.jsonl
```

### Collector processor

`processor.NewFactory()` returns a processor of type `plausibility` (stability:
development). Register it in a custom Collector build. Configuration:

```yaml
processors:
  plausibility:
    max_series: 10000        # series tracked; beyond this points are marked unchecked
    expected_interval: 10s   # nominal interval per series; sets the staleness deadline (3x) and infrequent gap (2x)
```

Every numeric data point (gauge, and sum with its monotonic flag selecting the counter
rules) is judged in arrival order and annotated with these attributes:

| attribute | type | meaning |
| --- | --- | --- |
| `plausibility.confidence` | int | 0..255, from the penalty table (SPEC.md 2.3) |
| `plausibility.action` | string | `pass`, `annotate`, `dedup`, `summarise` or `sample` |
| `plausibility.flags` | int | the flag bits (SPEC.md 1) |
| `plausibility.hazards` | string | comma-separated names of the set flags, e.g. `delayed,too_rapid` |
| `plausibility.rung` | string | spike-ladder rung in force: `pass`, `dedup`, `summarise` or `sample` |
| `plausibility.suppressed` | int | samples this point stands for beyond itself |
| `plausibility.lag_ms` | int | arrival minus event time, in ms |
| `plausibility.threshold_version` | int | threshold table version |

Series identity is the metric name, the resource attributes and the point attributes.
Histograms, summaries and exponential histograms pass through unchanged.

#### Not yet in the Go processor

* **Dropping.** The processor never removes points. The ladder's actions (`dedup`,
  `summarise`, `sample`) are reported in the attributes, but the volume reduction they
  describe is not applied to the stream.
* **Points absorbed into an aggregate.** At the dedup and summarise rungs, and for
  samples dropped by sampling, the verdict of the point is only emitted when its
  aggregate closes, so the point gets no `plausibility.*` attributes. Such points are
  forwarded unannotated.
* **Staleness on the stream.** A `missing` verdict has no data point to annotate. The
  processor counts them (`MissingFired()`), but they are not yet emitted as OTLP data.
* Logs and traces are not handled.

## Changing behaviour

A change to hot-path behaviour starts in `SPEC.md`, then the code, then
`plausibility-sim corpus update`; the changed manifest rows are committed with it.
The Go port must change in the same commit: `go test ./...` in `go/` fails until it does.

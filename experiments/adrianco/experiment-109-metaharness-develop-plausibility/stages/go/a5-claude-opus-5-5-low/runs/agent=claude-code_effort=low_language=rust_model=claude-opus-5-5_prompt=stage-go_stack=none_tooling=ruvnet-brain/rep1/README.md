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
| `go/core` | native Go port of the hot path (ADR 3): no cgo, no dependencies, no allocation per sample; `stream` subpackage reads/writes the corpus JSON Lines |
| `go/processor` | the `plausibility` OpenTelemetry Collector processor wrapping `go/core` |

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

## Go port and Collector processor (milestone 3)

Requires Go ≥ 1.26 (the Collector modules need it). `go/go.work` ties the two modules together (`go/processor`
uses `go/core` through a `replace`).

```sh
cd go/core && go test ./...          # unit, no-alloc, golden corpus, differential vs Rust
cd go/processor && go test ./...     # processor tests incl. corpus replay as OTLP
cd go/core && go run ./cmd/plausibility-filter <input.jsonl> [--out <file>]
cd go/core && go run ./cmd/plausibility-filter compare <expected.jsonl> <input.jsonl>
cd go/core && go test -run x -bench . .   # Observe at 100 000 series
```

The corpus files are git-ignored; the Go corpus test materialises them with
`cargo run --release -p plausibility-sim -- corpus update --write` if they are absent,
and checks them against the manifest hashes before use.

What the Go tests cover:

* `go/core/core_test.go`: verdict wire layout and decoding, confidence, FNV-1a ids,
  sketch keys, Rust-compatible saturating/floor arithmetic, each hot hazard, every
  ladder rung with exact accounting, cardinality cap fail-open, cold-path expiry, and
  `testing.AllocsPerRun` = 0 for `Observe`/`Tick`/`Flush`.
* `go/core/stream/corpus_test.go`: **the Go hot path reproduces every
  `expected.jsonl` of the golden corpus field by field** (f64 by bit pattern), the
  same check the Rust `corpus verify` makes.
* `go/core/stream/diff_test.go`: differential testing (ADR 4 layer 2): random streams
  biased to edge cases (window boundaries incl. `window_ns` 0 and 1, NaN/±Inf/random
  bit patterns, counter wraps, seq repeats and `u64::MAX`, future event times, bursts,
  cardinality cap, table swaps, backward ticks, cold expiry) run through both Go and
  the Rust `plausibility-sim filter`; outputs must be identical. 300 streams by
  default, `PLAUSIBILITY_DIFF_STREAMS=N` for more (3 000 checked during development).
* `go/processor`: factory/config, verdict attributes, hazards, missing via ticks,
  ladder accounting through OTLP, passthrough of non-number metrics, cap, background
  ticker; and **every corpus input replayed as OTLP gauge/sum data points through the
  processor, with the verdicts decoded from the attributes matching `expected.jsonl`**.

Benchmark (Apple silicon): 43 ns per `Observe` at 100 000 series.

### The processor

Collector type `plausibility`, metrics pipelines only. Add
`plausibilityprocessor.NewFactory()` to a custom Collector build (`ocb`). Every gauge
and sum data point is judged; histograms and other types pass through unchanged.

```yaml
processors:
  plausibility:
    max_series: 100000        # state bound (ADR 7); further series fail open as UNCHECKED
    tick_interval: 1s         # staleness (missing) check period
    seq_attribute: plausibility.seq   # optional int data point attribute = source seq
    table: {version: 1, window: 1s, global_budget: 100000, sample_keep: 10,
            missing_factor: 3, infrequent_factor: 2}
    default: {expected_interval: 10s, max_lag: 2s, max_skew: 1s}
    metrics:
      api.latency_ms: {kind: gauge, expected_interval: 1s, min: 0, max: 60000, max_step: 5000}
```

Series identity is `metric{resource attrs,data point attrs}` (sorted `k=v`, braces
omitted when empty), id = FNV-1a of that string (SPEC.md 3.1). Event time is the
data point timestamp, arrival time is the processor's clock. Kind is inferred as
`counter` for cumulative monotonic sums unless configured.

Output: one data point per hot-path record. Passed samples keep their value and
attributes; runs and summaries become one data point (value = last) and absorbed
samples are dropped; `missing` records become a data point with the
`NoRecordedValue` flag. Each carries:

| attribute | type | content |
| --- | --- | --- |
| `plausibility.verdict` | bytes | the 16-byte wire verdict (SPEC.md 2.1) |
| `plausibility.confidence`, `.flags`, `.suppressed`, `.lag_ms`, `.threshold_version`, `.format_version` | int | verdict fields |
| `plausibility.action`, `.rung` | string | SPEC.md 2.2 names |
| `plausibility.hazards` | string[] | names of set flag bits |
| `plausibility.record` | string | `sample`, `run`, `summary`, `missing` |
| `plausibility.series` | string | series id (decimal) |
| `plausibility.count`, `.sum`, `.min`, `.max`, `.t_first_ns`, `.t_last_ns` | | aggregates only |

## Current scores

`plausibility-sim all`: all seven hot-path hazards detected (time to detect 0.5–5.3 s),
0 false positives across all scenarios. Zeroed, coordination and degradation are
cold-path hazards and are reported as `n/a` until the cold path exists.

## Changing behaviour

A change to hot-path behaviour starts in `SPEC.md`, then the code, then
`plausibility-sim corpus update`; the changed manifest rows are committed with it.

# Plausibility

A filter for observability data that attaches a 16-byte confidence verdict to every
sample (see `docs/PRFAQ.md`, `docs/DESIGN.md`, `docs/adr/`). This repository is at
**milestones 1 to 3**:

| path | what |
| --- | --- |
| `SPEC.md` | the normative verdict format and hot-path rules, simulator and scoring rules |
| `crates/plausibility-core` | Rust reference hot path: seven checks, spike ladder, 16-byte verdict, bounded state; no dependencies, no allocation per sample |
| `crates/plausibility-sim` | deterministic simulator, JSON Lines stream, reference runner, scorer, corpus tooling |
| `go/core` | native Go port of the hot path (no cgo, stdlib only); same verdicts as the Rust core, checked against the golden corpus |
| `go/processor` | OpenTelemetry Collector processor `plausibility` wrapping `go/core`; verdicts as OTLP attributes |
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

Requires Go 1.26+. `go/core` and `go/processor` are separate modules so the hot path stays
dependency-free; the processor pulls in the Collector libraries (`pdata`, `processor`, `consumer`).

```sh
cargo run --release -p plausibility-sim -- corpus update --write   # materialise corpus/<scenario>/ (gitignored)
cargo build --release                                              # reference binary for the differential test
(cd go/core && go test ./...)        # golden corpus, differential-vs-Rust, hazards, ladder, 0 allocs/sample
(cd go/processor && go test -race ./...)
```

`go/core` `TestGoldenCorpus` runs every `corpus/*/input.jsonl` through the Go filter and compares
each record field by field (f64 by bit pattern) with `expected.jsonl`. `TestDifferentialAgainstRust`
feeds 20 random streams (NaN/Inf/negative values, out-of-order seqs, ticks, series over the cap,
both cold modes) to `target/release/plausibility-sim filter` and requires identical records; it is
skipped if the binary is not built.

### The processor

`plausibility.NewFactory()` (type `plausibility`) is a metrics processor for gauge and sum data
points. Series identity is the metric name plus its sorted attributes (FNV-1a, SPEC 3.1); event time is the
point timestamp, arrival time is the processor clock. Each point is judged and keeps its
original attributes plus:

| attribute | value |
| --- | --- |
| `plausibility.confidence` | 0-255 |
| `plausibility.action` | `pass`, `annotate`, `dedup`, `summarise`, `sample` |
| `plausibility.rung` | `pass`, `dedup`, `summarise`, `sample` |
| `plausibility.flags` / `plausibility.flag_names` | flag bits / names (`missing`, `delayed`, ...) |
| `plausibility.suppressed`, `plausibility.lag_ms` | as in the 16-byte verdict |
| `plausibility.format_version`, `plausibility.threshold_version` | |
| `plausibility.record_kind` | `sample`, `run`, `summary`, `missing` |

Points absorbed by the spike ladder are removed from the batch. The aggregate that stands for them
(run, summary, sampled summary: extra attributes `plausibility.count/sum/min/max`) and `missing`
records (data point flagged `NoRecordedValue`, stamped at the deadline) are emitted as gauge points
in a `plausibility` scope, by a background ticker (`tick_interval`) and on shutdown (flush).

```yaml
processors:
  plausibility:
    max_series: 10000      # bounded state; extra series pass through `unchecked`
    tick_interval: 1s      # 0 disables the ticker
    window: 1s
    global_budget: 100000
    sample_keep: 10
    cold_mode: disabled    # agent tier; `required` for a gateway
    defaults: {expected_interval: 10s}
    series:                # per metric name overrides
      api.a.latency_ms: {expected_interval: 1s, min: 0, max: 60000, max_step: 5000}
```

Build a Collector containing it with `ocb` using a manifest entry
`gomod: github.com/plausibility/plausibility/go/processor v0.0.0` (with a `replace` to this directory).
Not wired into a full distribution in this repository; the processor is tested through the
Collector `processor.Factory`/`consumertest` APIs.

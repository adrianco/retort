# Plausibility

A plausibility filter for observability data. It judges every sample for the ten sensor-metric
hazards and attaches a 16-byte verdict: a confidence, a flag per hazard, and the accounting for
anything the load-shedding ladder suppressed. Read `docs/PRFAQ.md` and `docs/DESIGN.md` for the
purpose, and `SPEC.md` for the exact behaviour of this version.

This tree is stage 1 of the build (milestones 1 and 2 of `TASK.md`):

- `SPEC.md`: the verdict format, the hot-path rules, the stream and record formats, the simulator
  model and the scoring rules. Every value the ADRs left open is chosen there.
- `crates/plausibility-core`: the Rust reference hot path. No dependencies, no allocation per
  sample, no I/O.
- `crates/plausibility-stream`: the JSON Lines codec for the input stream and output records
  (ADR 4).
- `crates/plausibility-sim`: the deterministic simulator, ground truth, scorer and golden corpus
  (ADR 12, ADR 4).
- `scenarios/`: the clean run and the ten single-hazard scenarios, as TOML.
- `corpus/manifest.tsv`: the golden corpus manifest (SHA-256 per file). The generated files are
  git-ignored.

Not in this stage: the cold path and ruVector (ADR 10), the Go port (ADR 3), the FFI crate, the
Lean model (ADR 9), Kubernetes packaging (ADR 21), and the visualisation. Hazards 2, 9 and 10, and
the redundancy part of hazard 4, need the cold path. Without it the filter marks those samples
`UNCHECKED`, which is the required behaviour (ADR 7), so the scenarios for those hazards are
expected to go undetected here and are scored as such.

## Requirements

- Rust 1.87 or newer (the code uses `is_multiple_of`). Tested with Rust 1.100.
- Cargo fetches `serde`, `serde_json`, `toml` and `sha2` for the simulator. The core crate has
  no dependencies.

## Build

```sh
cargo build --workspace            # debug build
cargo build --workspace --release  # optimised build, used by the benchmark
```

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

The reference output comes from `plausibility-core`. A later Go port must reproduce each
`expected.jsonl` exactly (ADR 4); that conformance test belongs to stage 2.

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
scenarios/                       the eleven scenario files
corpus/manifest.tsv              golden corpus manifest
docs/                            PRFAQ, DESIGN and the ADRs (inputs to this work)
```

## Notes on the choices

- Every value the ADRs left open is in `SPEC.md`: flag bits, penalties, thresholds, the sketch
  layout, the sampling rule and the injection parameters.
- Several choices were made after the first simulator run exposed problems. The interval baseline
  no longer learns from bursts (`SPEC.md` 6.6), and the simulator no longer reports the series that
  stop at the end of a run as missing. A regression test covers the first.
- No ruVector crate is used in this stage. ADR 10 keeps it out of the hot path, and ADR 12 asks the
  simulator to use its own PRNG. Its first use is the cold path (stage 3 or later).
- Kani is not used (TASK.md). Lean proofs, loom and cross-implementation differential tests are
  later stages.

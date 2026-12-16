# Plausibility: stage 1 (Rust hot path and simulator)

This repository holds the first two milestones of the Plausibility filter
(`TASK.md`):

1. **Specification and simulator.** `SPEC.md` defines the verdict and the
   hot-path rules. `plausibility-sim` generates the scenarios, records the
   ground truth, replays the input through the reference core and scores the
   verdicts. The golden corpus is described by `corpus/manifest.tsv`.
2. **Rust reference hot path.** `plausibility-core` implements the seven
   hot-path checks, the four-rung spike ladder, the 16-byte verdict and the
   threshold tables. It has no dependencies and no allocation per sample.

The design documents are in `docs/`. Where this code and `docs/` differ,
`docs/adr` takes precedence, and `SPEC.md` records the values chosen where the
documents leave them open.

## Requirements

- A Rust toolchain with `cargo` (tested with 1.100). No other tools are needed.
- Dependencies are fetched from crates.io for `plausibility-sim` only:
  `serde`, `serde_json`, `toml` and `sha2`. `plausibility-core` has none.

## Build

```sh
cargo build --workspace            # debug
cargo build --workspace --release  # optimised
```

## Run the simulator

Each scenario is a TOML file in `scenarios/`: a seed, a duration and zero or
more injections. There are ten single-hazard scenarios, one per hazard, and a
clean run that measures false positives.

```sh
# Scorecard for one scenario
cargo run -p plausibility-sim -- run scenarios/missing.toml

# Write the input stream, ground truth and verdicts to a directory
cargo run -p plausibility-sim -- run scenarios/missing.toml --out out/missing

# Scorecard for every scenario. Exits non-zero if a hot-path target is missed
cargo run -p plausibility-sim -- run-all
```

The scorecard reports, per hazard, the injections, how many were detected, the
detection rate and the median time to detect. It also reports false positives
on series with no active injection. Hazards 2, 9 and 10 need the cold path,
which is not built yet, so they are reported but not scored.

The individual steps are also available:

```sh
plausibility-sim generate scenarios/delayed.toml --input in.jsonl --truth truth.jsonl
plausibility-sim replay --input in.jsonl --output verdicts.jsonl
plausibility-sim score --truth truth.jsonl --verdicts verdicts.jsonl
```

## Golden corpus

`corpus/manifest.tsv` is checked in. It holds one row per scenario with the
SHA-256 of the scenario, input, ground truth and expected output, plus the
record count. The generated files are git-ignored (about 21 MB) because the
simulator regenerates them exactly from the seed.

```sh
cargo run -p plausibility-sim -- corpus build    # regenerate corpus/ and the manifest
cargo run -p plausibility-sim -- corpus verify   # regenerate twice, compare with the manifest
```

`expected.jsonl` is produced by the Rust reference until the Lean model exists
(ADR 9). The manifest's `producer` column records that.

## Run the tests

```sh
cargo test --workspace
```

The suites are:

- `plausibility-core` unit tests: the verdict layout, flag bits, confidence,
  table validation and rung boundaries, and the sketch.
- `plausibility-core/tests/engine.rs`: one test per hazard check, the ladder
  rules, dedup, summaries, sampling, window rolls, the series cap and table
  installation.
- `plausibility-core/tests/properties.rs`: seeded random streams. Checks that
  every sample is accounted for, that no hazard is hidden by suppression,
  that verdicts round-trip and that output is deterministic. Also checks that
  extreme timestamps and values do not panic.
- `plausibility-core/tests/no_alloc.rs`: a counting allocator shows that
  `observe` and `tick` do not allocate in steady state.
- `plausibility-sim/tests/simulator.rs`: every scenario meets the release
  targets (95 percent detection per hot-path hazard, 0.1 percent false
  positives); generation is deterministic; the codecs round-trip; the scorer
  matches a hand-built case.

Lint:

```sh
cargo clippy --workspace --all-targets
```

## Latency benchmark

```sh
cargo bench -p plausibility-core
```

The benchmark runs the hot path over 100 000 series (overridable with
`PLAUSIBILITY_BENCH_SERIES`) and reports per-sample p50, p99 and mean. The
target from the PRFAQ is p99 under 1 µs. Numbers from one run on the
development machine are in the table below; they are not a release
measurement.

| Series | p50 | p99 | mean |
| --- | --- | --- | --- |
| 100 000 | 66 ns | 205 ns | 85 ns |

## Layout

```
Cargo.toml                workspace
SPEC.md                   verdict, flags, hot-path rules, table, formats, scoring
plausibility-core/        hot path: no dependencies
  src/verdict.rs          16-byte verdict, flags, actions, confidence
  src/table.rs            threshold tables and validation
  src/sketch.rs           fixed-size summary sketch
  src/record.rs           output records and the Sink trait
  src/engine.rs           observe, tick, finish
  tests/, benches/
plausibility-sim/         simulator, scorer, corpus tooling
  src/model.rs            the simulated system and its injectors
  src/scenario.rs         hazards and scenario files
  src/jsonio.rs           JSON Lines codecs
  src/replay.rs           input stream through the core
  src/score.rs            scorer
  src/corpus.rs           golden corpus manifest and verification
scenarios/                eleven scenario files
corpus/manifest.tsv       golden corpus manifest (generated files are git-ignored)
```

## Not in this stage

- The Go port and the Collector processor (milestone 3).
- The C ABI (`plausibility-ffi`), the OTLP mapping, the cold path, the control
  and model filters, visualisation and the Lean model (milestone 4 onwards).
- Kani proofs. `TASK.md` rules them out.
- Any use of ruVector. The hot path must not depend on it (ADR 10), and the
  simulator and scorer do not need it at this stage.

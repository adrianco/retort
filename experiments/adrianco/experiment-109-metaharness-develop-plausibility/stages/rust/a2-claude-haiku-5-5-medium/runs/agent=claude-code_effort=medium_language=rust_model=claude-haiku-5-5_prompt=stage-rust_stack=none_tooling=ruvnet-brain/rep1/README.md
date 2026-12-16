# Plausibility

A plausibility filter for observability data. Each sample gets a 16-byte verdict:
a confidence value, one flag per hazard, and how much of the stream was suppressed.
This repository holds the specification, the Rust hot path (`plausibility-core`) and
the deterministic simulator with its scorer (`plausibility-sim`).

Design: `docs/PRFAQ.md`, `docs/DESIGN.md`, `docs/adr/`. Written specification of this
build: `SPEC.md`. Task and scope: `TASK.md`.

Status: milestones 1 and 2 are done (specification, simulator and corpus; Rust hot
path with tests and a benchmark). Not yet built: the Go port, the FFI crate, the
cold path, the Lean model and the visualiser.

## Requirements

- Rust 1.87 or newer (the code uses `is_multiple_of`, `is_some_and`).
- `shasum` for the corpus scripts (ships with macOS and most Linux systems).
- Network access on the first build, to fetch the simulator's dependencies (`serde`, `serde_json`, `toml`). `plausibility-core` has no dependencies.

## Build

```sh
cargo build --release
```

## Run the simulator

Generate, replay and score one scenario. This writes the hot-path input stream, the
ground truth, the verdict stream and a JSON score report into the output directory:

```sh
cargo run --release -p plausibility-sim -- run plausibility-sim/scenarios/h01-missing.toml --out /tmp/plaus/h01
```

Output (release build):

```
scenario h01-missing (seed 1): 2850 samples, 2851 records
hazard            path  inj  det   rate    ttd_med_ms  ttd_max_ms
missing           hot     1    1   100%        4345        4345
...
false positives: 0 of 2847 clean samples flagged (0.0000%)
```

The other subcommands:

```sh
plausibility-sim generate <scenario.toml> --out <dir>     # input.jsonl and truth.jsonl only
plausibility-sim replay <input.jsonl> <verdicts.jsonl>    # run the reference core on a stream
plausibility-sim score <truth.jsonl> <verdicts.jsonl>     # score a verdict stream [--json file]
```

The scenarios are in `plausibility-sim/scenarios/`: one per hazard (`h01` to `h10`,
each with one injection) and `clean` (no injections, for the false-positive rate).

Current results (all twelve scenarios, seeds fixed in the files):

| Hazard | Path | Detected | Median time to detect |
|--------|------|----------|-----------------------|
| 1 missing | hot | 1 of 1 | 4.3 s |
| 2 zeroed | cold | 0 of 1 | - (cold path, not built) |
| 3 overflowed | hot | 1 of 1 | 0.85 s |
| 4 corrupted | hot | 1 of 1 | 40 ms |
| 5 out of order | hot | 1 of 1 | 1.9 s |
| 6 too rapid | hot | 1 of 1 | 0.57 s |
| 7 too infrequent | hot | 1 of 1 | 3.7 s |
| 8 delayed | hot | 1 of 1 | 8.2 s |
| 9 coordination | cold | 0 of 1 | - (cold path, not built) |
| 10 degradation | cold | 0 of 1 | - (cold path, not built) |

The clean run flags 0 of 2880 samples (release limit: 0.1 percent).

## Run the tests

```sh
cargo test                       # all unit, property and scenario tests
cargo clippy --all-targets       # lint (clean at the time of writing)
```

What the tests cover:

- `plausibility-core/tests/hazards.rs`: each hot-path check, one behaviour per test.
- `plausibility-core/tests/ladder.rs`: the spike ladder (dedup, summarise, sample), escalation and one-rung-per-window de-escalation, and accounting under bursts.
- `plausibility-core/tests/wheel.rs`: the timer wheel against a brute-force model over 40 seeded runs.
- `plausibility-core/tests/properties.rs`: 60 random streams with out-of-order arrivals, NaN, infinities, ticks and a full table: sample accounting, encoding rules and determinism.
- `plausibility-core/tests/sketch_verdict.rs`: sketch accuracy and bounds; the 16-byte layout.
- `plausibility-core/tests/no_alloc.rs`: zero heap allocations during `observe` and `tick`, measured with a counting allocator.
- `plausibility-sim/tests/scenarios.rs`: every scenario is deterministic; the reference core detects each hot-path hazard in its scenario; the clean run stays under the false-positive limit; the JSON codec round-trips exactly.

## Latency benchmark

```sh
cargo bench -p plausibility-core --bench latency
```

The benchmark runs 1.9 million samples over 100 000 series on one thread. The timing
includes about 20 to 30 ns of clock overhead per call. Result on the development machine
(macOS, release build):

```
observe per sample: p50=125ns p90=208ns p99=250ns p999=375ns
throughput: 6.6 M samples/s
```

This is well inside the PRFAQ target of under 1 microsecond at p99 with 100 000 series.
These numbers come from one machine; they are not a release measurement.

## Golden corpus

`corpus/manifest.tsv` records, for each scenario, the SHA-256 of the scenario file, of the
generated input stream and of the expected verdict stream. The corpus files themselves are
regenerated, not stored (ADR 4).

```sh
./scripts/verify-corpus.sh   # regenerate twice, compare with the manifest; CI check
./scripts/update-corpus.sh   # rewrite the manifest after a deliberate change
```

The expected output currently comes from the Rust reference core. ADR 4 says the Lean
model produces it; that is milestone 4. Until then the corpus shows that the reference is
stable, not that it is correct.

## Layout

```
Cargo.toml                 workspace
SPEC.md                    written specification (verdict, checks, ladder, timers, streams, simulator)
plausibility-core/         hot path: no dependencies, no allocation per sample
  src/verdict.rs           16-byte verdict, flag bits, actions, confidence penalties
  src/engine.rs            observe, tick, flush; the seven checks; the spike ladder
  src/wheel.rs             timing wheel for staleness and window closes
  src/thresholds.rs        versioned threshold tables
  src/sketch.rs            bounded quantile sketch with bit-derived buckets
  benches/latency.rs       per-sample latency at 100 000 series
plausibility-sim/          simulator, ground truth, scorer (depends on plausibility-core)
  src/model.rs             the three-zone payment model
  src/sim.rs               discrete-event generator and injectors
  src/scenario.rs          TOML scenarios and ground truth
  src/jsonl.rs             JSON Lines codec for the input and verdict streams
  src/replay.rs            drive the reference core from a stream
  src/score.rs             scorer
  scenarios/               eleven scenario files
scripts/                   corpus update and verify
corpus/manifest.tsv        golden corpus manifest
```

## Not included in this build

- The cold path (`plausibility-memory`, ruVector): hazards 2, 9 and 10 and cross-signal checks. The hot path never sets their flags; the simulator reports them as cold-path hazards.
- The Go port and Collector processor, the C ABI, the Lean model, the visualiser and OTLP output.
- Kani proofs, by instruction for this task.

The simulator does not use ruVector: its scope (generator, scorer, PRNG) does not need it, and ADR 10 keeps ruVector off the hot path.

# Plausibility

Stage 1 of 3 (Rust): the specification, the deterministic simulator and the Rust reference hot
path. The design lives in `docs/` (PRFAQ, DESIGN, ADRs 1 to 21); the decisions this stage had to
make are written down in [`SPEC.md`](SPEC.md).

What is here:

| Path | What it is |
| --- | --- |
| `SPEC.md` | Verdict layout, flags, penalties, hot-path rules, threshold tables, JSON Lines encodings |
| `crates/plausibility-core` | The hot path. No dependencies (ADR 10). `observe`, the seven checks, the spike ladder, template clusters (ADR 20), the 16-byte verdict, bounded state, threshold tables |
| `crates/plausibility-sim` | The simulator (ADR 12): JSON Lines input stream, ground truth, scorer, golden corpus, CLI |
| `scenarios/` | The clean run and the ten single-hazard scenarios (TOML) |
| `corpus/manifest.tsv` | Golden corpus manifest: SHA-256 of each scenario, input, ground truth and expected output (ADR 4) |

Not in this stage: the Go port, the FFI crate, the Lean model, the cold path (`plausibility-memory`),
visualisation and Kubernetes packaging. Hazards 2, 9 and 10 need the cold path, so they report
`UNCHECKED` here and the scorer shows them as not detected.

## Requirements

Rust 1.87 or later with Cargo (the code uses `u64::is_multiple_of`). Nothing else. The dependencies are used by the simulator only:
`serde`, `serde_json` (with `float_roundtrip`, as ADR 4 requires correct rounding), `toml`, `sha2`.

## Build

```sh
cargo build --workspace
cargo build --release --workspace
```

## Run the simulator

Each scenario is a seed, a duration, a model system (four series) and a script of injections.
The simulator writes the JSON Lines input stream and the ground truth. The reference hot path reads
the input stream and writes verdicts.

```sh
# Write the input stream and ground truth for one scenario (stdout if no --out)
cargo run -q -p plausibility-sim -- gen scenarios/h04-corrupted.toml --out out/h04

# Run the reference hot path and write expected.jsonl
cargo run -q -p plausibility-sim -- run scenarios/h04-corrupted.toml --out out/h04

# Generate, run and score one scenario (markdown, or --json)
cargo run -q -p plausibility-sim -- score scenarios/h04-corrupted.toml

# Score every scenario in scenarios/
cargo run -q -p plausibility-sim -- score-all
```

The score report lists, per hazard, the injections, how many were detected, the median time to detect
(first flag minus injection start, ADR 12), and the false-positive rate on series with no active
injection. An injection is detected when a record for an affected series carries its flag between the
injection's start and its end plus a grace period of 3 times the expected interval.

### Scenarios

| File | Exercises |
| --- | --- |
| `clean.toml` | No injections. The false-positive rate |
| `h01-missing.toml` | Hazard 1: the subject stops reporting for 60 s |
| `h02-zeroed.toml` | Hazard 2: the subject reads zero (cold path) |
| `h03-overflowed.toml` | Hazard 3: a counter wraps at 2^16 |
| `h04-corrupted.toml` | Hazard 4: one NaN, then values three times too large |
| `h05-out-of-order.toml` | Hazard 5: every fifth sample arrives three steps back |
| `h06-too-rapid.toml` | Hazard 6: 50 samples per second for 60 s (climbs the ladder) |
| `h07-infrequent.toml` | Hazard 7: a 2.5 s interval for 60 s |
| `h08-delayed.toml` | Hazard 8: every sample arrives 4 s late |
| `h09-coordination.toml` | Hazard 9: the agent reports a new version (cold path) |
| `h10-degradation.toml` | Hazard 10: lag grows and the value drifts (cold path) |

## Run the tests

```sh
cargo test --workspace
```

This covers:

- `plausibility-core/tests/hot_path.rs`: each check, staleness, the ladder and its de-escalation, runs and
  summaries (exact sum and count), sampling, cold results and expiry, table validation, templates and lazy
  retire, the capacity cap and fail-open, the 16-byte verdict layout, the penalty table.
- `plausibility-core/tests/accounting.rs`: property tests on random streams with edge values (NaN, infinities,
  extreme times). They check accounting per series, determinism, that no hazard is hidden by aggregation,
  and that reserved bits stay zero.
- `plausibility-core/tests/alloc.rs`: `observe` and `tick` allocate nothing after construction (a counting
  global allocator).
- `plausibility-sim/tests/sim.rs`: generator determinism, ground truth, the scorer's grace period and
  derived exclusions, the clean run with no false positives, the hot-path hazards detected, the committed
  corpus verifying, and the codec round trip.

## Golden corpus

```sh
cargo run -q -p plausibility-sim -- corpus update    # regenerate corpus/ and the manifest
cargo run -q -p plausibility-sim -- corpus verify    # regenerate, compare hashes, re-run the reference
```

`corpus/manifest.tsv` is committed. The files under `corpus/<scenario>/` are generated and ignored by
git (ADR 4: too large to keep in git). `verify` fails if two generations of a scenario differ, if any hash
differs from the manifest, or if the reference no longer reproduces `expected.jsonl`. A changed row must be
explained by a spec, simulator or scenario change in the same commit.

`expected.jsonl` is produced by the Rust reference. The Lean model (ADR 9) is a later milestone and becomes
the tie-breaker when it exists.

## Benchmark

```sh
cargo run --release -q -p plausibility-core --example bench -- 100000 5000000
```

Series, samples. The default is 100 000 series and 5 000 000 samples. The benchmark reports ns per sample
over blocks of 64 samples: the mean, p50, p99 and p99.9. The target in the PRFAQ is under one microsecond at
p99 with 100 000 active series, with zero allocations per sample. The benchmark is not a pass/fail gate here.

## Input stream

One JSON object per line (SPEC.md section 7): `config`, `table`, `sample`, `tick`, `retire`, `flush`. Output
records follow the same conventions, with the 16-byte verdict also written as hex in the `wire` field.

## Layout of the hot path

- `verdict.rs`: flag bits, penalties, the 16-byte record.
- `config.rs`: engine and per-series parameters, validation.
- `table.rs`: threshold tables, one precomputed probe per id, cluster representatives.
- `filter.rs`: `observe`, `tick`, `retire`, `flush`; staleness, checks, ladder, runs and summaries, carry.
- `hash.rs`: a multiplicative hasher for `u64` ids.

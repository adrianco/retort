# Plausibility

Stage 1 of 3 (Rust): the specification, the deterministic simulator and the Rust reference hot
path. The design lives in `docs/` (PRFAQ, DESIGN, ADRs 1 to 21); the decisions this stage had to
make are written down in [`SPEC.md`](SPEC.md).

What is here:

| Path | What it is |
| --- | --- |
| `SPEC.md` | Verdict layout, flags, penalties, hot-path rules, bucket sketch, threshold tables, JSON Lines encodings |
| `crates/plausibility-core` | The hot path. No dependencies (ADR 10). `observe`, the seven checks, the spike ladder, template clusters (ADR 20), the bucket sketch (5.6), the 16-byte verdict, bounded state, threshold tables |
| `crates/plausibility-sim` | The simulator (ADR 12): the payment topology, logs and traces, the JSON Lines input stream, ground truth, scorer, golden corpus, CLI |
| `scenarios/` | The clean run, the ten single-hazard scenarios and the cluster flood fixture (TOML) |
| `corpus/manifest.tsv` | Golden corpus manifest: SHA-256 of each scenario, input, ground truth, telemetry and expected output (ADR 4) |

Not in this stage: the Go port, the FFI crate, the Lean model, the cold path (`plausibility-memory`),
visualisation and Kubernetes packaging. Hazards 2, 9 and 10 need the cold path, so they report
`UNCHECKED` here and the scorer shows them as not detected.

## Requirements

Rust 1.87 or later with Cargo (the code uses `u64::is_multiple_of`). The hot path has no dependencies.
The simulator uses `serde`, `serde_json` (with `float_roundtrip`, as ADR 4 requires correct rounding),
`toml` and `sha2`.

## Build

```sh
cargo build --workspace
cargo build --release --workspace
```

## Run the simulator

The model system is the payment example of DESIGN.md: customer load, API, fraud gateway and payment
service, replicated across zones a, b and c (24 metric series), an observability path (an agent and a
gateway per zone), and controllers (an autoscaler per zone, an AI SRE agent and an operator). Each
component emits metrics (the hot-path input), and the simulator also writes logs and traces.

A scenario is a seed, a duration and a script of injections. Injections name series; a trailing `*`
names every series with that prefix. The series names are `<component>.<metric>.<zone>`, for example
`payment-service.throughput_rps.a`.

```sh
# Write the input stream, ground truth and telemetry for one scenario (stdout if no --out)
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

### Telemetry

`gen --out DIR` also writes `telemetry.jsonl`, which the hot path does not read:

- The first line is `{"type":"topology","declared":{...}}`: the nodes and edges the model generates.
- `span` lines follow one request through customer, API, fraud gateway and payment service in a zone,
  one trace every 2 s per zone. The payment span is `error` while that zone's payment throughput is
  missing, and the API span stretches by 4 s while its latency is delayed.
- `log` lines come from the autoscaler (every 30 s per zone, scaling up under a too-rapid burst), the
  operator (every 60 s) and the AI SRE agent (an alert 10 s after each injection starts).

Nothing in the telemetry draws random numbers, so it is a pure function of the scenario. It declares
the topology but does not derive it: deriving the graph from traces is a cold-path job.

### Scenarios

| File | Exercises |
| --- | --- |
| `clean.toml` | No injections. The false-positive rate |
| `h01-missing.toml` | Hazard 1: payment throughput of zone a stops for 60 s |
| `h02-zeroed.toml` | Hazard 2: payment throughput of zone b reads zero (cold path) |
| `h03-overflowed.toml` | Hazard 3: the API request counter of zone a wraps at 2^16 |
| `h04-corrupted.toml` | Hazard 4: one NaN, then values three times too large, zone c |
| `h05-out-of-order.toml` | Hazard 5: every fifth sample from the zone b agent arrives three steps back |
| `h06-too-rapid.toml` | Hazard 6: customer load of zone a at 50 samples per second for 60 s |
| `h07-infrequent.toml` | Hazard 7: a 2.5 s interval for 60 s, the fraud gateway of zone a |
| `h08-delayed.toml` | Hazard 8: API latency of zone b arrives 4 s late (the traces show the slow API spans) |
| `h09-coordination.toml` | Hazard 9: the zone c gateway reports a new version (cold path) |
| `h10-degradation.toml` | Hazard 10: payment latency of zone a drifts and lags (cold path) |
| `flood-cluster.toml` | ADR 20 fixture: 30 near-duplicate error templates in one cluster, bursting together |

`flood-cluster` declares its series with `[[flood]]`, and its members are one cluster in the threshold
table. Its clean samples are flagged `OUT_OF_ORDER`, because the members interleave on the cluster's one
ordering stream. SPEC section 5.7 records this as an open question, and the scorer reports it as 11.7 %
false positives on that scenario.

## Run the tests

```sh
cargo test --workspace
```

This covers:

- `plausibility-core/tests/hot_path.rs`: each check, staleness, the ladder and its de-escalation, runs and
  summaries (exact sum and count, and the summary's sketch), sampling, cold results and expiry, table
  validation, templates and lazy retire, the capacity cap and fail-open, the 16-byte verdict layout, the
  penalty table.
- `plausibility-core/src/sketch.rs` (unit tests): bucket keys, the 3.125 % representative bound on 200 000
  values, quantiles against exact order statistics, merge, collapse, non-finite values.
- `plausibility-core/tests/accounting.rs`: property tests on random streams with edge values (NaN, infinities,
  extreme times). They check accounting per series, determinism, that no hazard is hidden by aggregation,
  and that reserved bits stay zero.
- `plausibility-core/tests/alloc.rs`: `observe` and `tick` allocate nothing after construction (a counting
  global allocator).
- `plausibility-sim/tests/sim.rs`: generator determinism, ground truth, the scorer's grace period and
  derived exclusions, the clean run with no false positives, the hot-path hazards detected, the committed
  corpus verifying, and the codec round trip.
- `plausibility-sim/tests/topology.rs`: the payment topology in three zones, the declared graph, span
  nesting along the chain, traces correlated with injections, deterministic telemetry, the flood cluster
  (one representative, staggered members, the cluster ladder reaching sampling), and the sketch in run and
  summary output only.

## Golden corpus

```sh
cargo run -q -p plausibility-sim -- corpus update    # regenerate corpus/ and the manifest
cargo run -q -p plausibility-sim -- corpus verify    # regenerate, compare hashes, re-run the reference
```

`corpus/manifest.tsv` is committed. The files under `corpus/<scenario>/` are generated and ignored by
git (ADR 4: too large to keep in git). `verify` fails if two generations of a scenario differ, if any hash
differs from the manifest, or if the reference no longer reproduces `expected.jsonl`. A changed row must be
explained by a spec, simulator or scenario change in the same commit.

`expected.jsonl` is produced by the Rust reference. The Go port (ADR 3, a later stage) must reproduce it, and
the Lean model (ADR 9) becomes the tie-breaker when it exists. The cluster fixture `flood-cluster` is the
golden test for ADR 20 that the Go port will also have to pass.

## Benchmark

```sh
cargo run --release -q -p plausibility-core --example bench -- 100000 5000000
```

Series, samples. The default is 100 000 series and 5 000 000 samples. The benchmark reports ns per sample
over blocks of 64 samples: the mean, p50, p99 and p99.9. The target in the PRFAQ is under one microsecond at
p99 with 100 000 active series, with zero allocations per sample. The benchmark is not a pass/fail gate here.
On the development machine the default run gave a mean of 26 ns and a p99 of 47 ns per sample.

## Input stream

One JSON object per line (SPEC.md section 7): `config`, `table`, `sample`, `tick`, `retire`, `flush`. Output
records follow the same conventions, with the 16-byte verdict also written as hex in the `wire` field, and
run and summary records carrying their bucket sketch.

## Layout of the hot path

- `verdict.rs`: flag bits, penalties, the 16-byte record.
- `config.rs`: engine and per-series parameters, validation.
- `table.rs`: threshold tables, one precomputed probe per id, cluster representatives.
- `sketch.rs`: the fixed-capacity bucket sketch for runs and summaries.
- `filter.rs`: `observe`, `tick`, `retire`, `flush`; staleness, checks, ladder, runs and summaries, carry.
- `hash.rs`: a multiplicative hasher for `u64` ids.

## Not yet

- The Go port, the FFI crate, the Lean model and the cold path are later stages.
- The bucket sketch is local to `plausibility-core` because ADR 10 forbids the hot path from depending on
  any crate, and the ruVector knowledge base returned no quantile sketch to reuse. It is a candidate for
  upstream (ADR 16).

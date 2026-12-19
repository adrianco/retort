# Plausibility

The specification, the deterministic simulator, the Rust reference hot path, the native Go port of the hot
path with its OpenTelemetry Collector processor, and the Lean 4 executable model of the hot path (ADR 9,
[`spec/lean`](spec/lean/README.md)), which reproduces the golden corpus bit for bit. The design lives in
`docs/` (PRFAQ, DESIGN, ADRs 1 to 21); the decisions made along the way are written down in [`SPEC.md`](SPEC.md).

What is here:

| Path | What it is |
| --- | --- |
| `SPEC.md` | Verdict layout, flags, penalties, hot-path rules, bucket sketch, threshold tables, JSON Lines encodings |
| `crates/plausibility-core` | The hot path. No dependencies (ADR 10). `observe`, the seven checks, the spike ladder, template clusters (ADR 20), the bucket sketch (5.6), the 16-byte verdict, bounded state, threshold tables |
| `crates/plausibility-sim` | The simulator (ADR 12): the payment topology, logs and traces, the JSON Lines input stream, ground truth, scorer, golden corpus, CLI |
| `scenarios/` | The clean run, the ten single-hazard scenarios and the cluster flood fixture (TOML) |
| `corpus/manifest.tsv` | Golden corpus manifest: SHA-256 of each scenario, input, ground truth, telemetry and expected output (ADR 4) |
| `go/core` | The native Go port of the hot path (ADR 3). Standard library only, no cgo. Same verdicts as the Rust core on the golden corpus |
| `go/processor` | The `plausibility` OpenTelemetry Collector processor: runs metric datapoints through `go/core` and attaches the verdict as OTLP attributes |
| `spec/lean` | The Lean 4 executable model of the hot path (ADR 9): proved properties, compile-time tests, and `scripts/check_corpus.py`, which compares it with the Rust verdicts on the golden corpus |

Not in these stages: the FFI crate, the cold path (`plausibility-memory`),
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

`expected.jsonl` is produced by the Rust reference. The Go port reproduces it (`go test ./...` in `go/core`),
and the Lean model (ADR 9, `spec/lean`) is checked against it by `spec/lean/scripts/check_corpus.py`. The cluster fixture `flood-cluster` is the
golden test for ADR 20; the Go port passes it.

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

- The FFI crate and the cold path are later stages. The Lean model proves a subset of ADR 9's properties;
  the rest are open (see `spec/lean/README.md`).
- The bucket sketch is local to `plausibility-core` because ADR 10 forbids the hot path from depending on
  any crate, and the ruVector knowledge base returned no quantile sketch to reuse. It is a candidate for
  upstream (ADR 16).

## Lean model (`spec/lean`)

The Lean 4 model is a second, independent implementation of SPEC.md section 5, written as a pure state
machine. It reads the same JSON Lines input and writes the same records, with each float as its bit
pattern, and a script checks that its output agrees with the Rust `expected.jsonl` for every scenario.

```sh
cd spec/lean
lake build                                  # builds the model; proofs and compile-time tests are checked too
cd ../..
python3 -I spec/lean/scripts/check_corpus.py  # runs the model on every corpus input and compares with the Rust verdicts
```

Lean 4 v4.37.1 through elan. No dependencies beyond the Lean standard library. `check_corpus.py` exits 1 on
any difference. Current result: all 12 scenarios agree, 61 353 records, bit for bit. The model's proved
properties, the ADR 9 properties still open, and the known limits are in [`spec/lean/README.md`](spec/lean/README.md).

## Go port (`go/`)

The Go port is ADR 3's native port. It is a line-by-line translation of the Rust hot path, so the two
implementations can be compared record by record. It uses no cgo and no dependencies outside the standard
library in `go/core`.

### Requirements

Go 1.26 or later. The processor module pulls the OpenTelemetry Collector modules (`processor` v1.73.0,
`pdata`, `component`, `consumer`) from the Go module proxy.

### Build and test

```sh
cd go/core      && go test ./...   # the port, against the golden corpus and unit tests
cd go/processor && go test ./...   # the Collector processor
```

The golden test (`go/core/golden_test.go`) reads every `corpus/<scenario>/input.jsonl`, runs the Go filter
with the same records the Rust simulator feeds it, and requires each output record to equal the
`expected.jsonl` line: kind, series, sequence numbers, times, value, min, max and sum by bit pattern (NaN equal
to NaN), the verdict, the sketch of runs and summaries, and the 16-byte wire bytes. The corpus is generated
and not in git, so generate it first from the repository root:

```sh
cargo run -q -p plausibility-sim -- corpus update
```

The test fails, rather than skips, when the corpus is missing. Mutating the Go sampling rule makes it fail at
the first differing record (checked while writing it).

`go/core/unit_test.go` covers the verdict layout, the penalty table, the sketch bounds and capacity, the
nearest-rank quantile, table validation, fail-open capacity and table rejection, staleness, accounting across
the ladder, and zero allocations per sample (`testing.AllocsPerRun`).

### Package layout

| File | Mirrors |
| --- | --- |
| `go/core/verdict.go` | `verdict.rs` |
| `go/core/config.go` | `config.rs`, and the saturating i64 helpers |
| `go/core/table.go` | `table.rs` |
| `go/core/sketch.go` | `sketch.rs` |
| `go/core/filter.go` | `filter.rs` |

Two details of the port that are easy to get wrong, and where the golden test is what catches a mistake:
`div_euclid` and the saturating i64 operations are written out, not taken from `math`; and floats are compared
as bits, so the NaN and infinity encodings of SPEC 7 are parsed as the Rust side writes them.

### The Collector processor

`go/processor` provides the `plausibility` processor (`processor.NewFactory()`). In a Collector pipeline:

```yaml
processors:
  plausibility:
    window: 1s
    global_budget: 1000
    max_series: 1024
    expected_interval: 1s
    stale_factor: 3
    infrequent_factor: 2
    max_lag: 2s
    budget: 4
    sample_keep: 10
```

It handles metrics. Each numeric (gauge or sum) datapoint is one sample. The series identity is a 64-bit FNV-1a
hash of the resource attributes, the scope name, the metric name and the datapoint attributes. The event time is
the datapoint timestamp and the arrival time is the processor's receive time. Histograms and summaries pass
through unchecked.

Every checked datapoint gets these attributes:

| Attribute | Meaning |
| --- | --- |
| `plausibility.confidence` | confidence, 0 to 255 |
| `plausibility.action` | action code, 0 to 4 (SPEC 1) |
| `plausibility.flags` | flag bits (SPEC 2) |
| `plausibility.hazards` | the flag names, comma separated |
| `plausibility.suppressed` | samples this record stands for beyond itself |
| `plausibility.lag_ms` | arrival minus event, in ms |
| `plausibility.rung` | ladder rung |
| `plausibility.threshold_version` | threshold table version |
| `plausibility.wire` | the 16-byte verdict, hex |
| `plausibility.kind` | the record kind that carried the verdict: sample, run, summary |

Design decisions the processor makes (not in SPEC; recorded here):

- **Flush per batch.** The filter is flushed at the end of each batch, so every datapoint's verdict is
  decided in the batch that carried it. The cost is that runs and summaries never span batches.
- **Attribution.** A run or summary carries its verdict to every datapoint it absorbed. A dropped sample
  (sampling, rung 3) takes the verdict of the record that absorbs it.
- **MISSING.** A missing series has no datapoint of its own, so each MISSING record becomes a datapoint of
  the gauge `plausibility.missing`, timed at its deadline, with `plausibility.series` and
  `plausibility.metric` attributes.
- **Sequence numbers.** The processor numbers datapoints with one counter per processor. The counter is
  increasing across series, so it satisfies the per-series order check.
- **One table.** Every series uses the same thresholds. Per-metric tables belong to the cold path (ADR 8).
- **UNCHECKED.** Until the cold path publishes a table, cold results are not valid, so every verdict carries
  `UNCHECKED` (SPEC 6). This is the SPEC behaviour, not a bug.

The processor is tested with the Collector's `pdata` types (`go/processor/processor_test.go`): attributes agree
with the wire bytes, MISSING datapoints, histograms passing through, identity stability, the factory, and config
validation. It has not been run inside a built Collector distribution in this stage.

### Known limits

- `rustMin` and `rustMax` use Go's `math.Min` and `math.Max` for the tie between `-0` and `+0`, which the
  corpus does not exercise. Rust leaves that tie unspecified, so the two could differ on a stream of signed zeros.

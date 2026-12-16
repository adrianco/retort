# Plausibility hot-path specification, format version 1

This is the normative specification of the verdict format and the hot-path rules
(milestone 1). It fills in the details DESIGN.md and the ADRs leave open. Every
implementation (Rust `plausibility-core`, the Go port, the Lean model) MUST apply it
exactly; the golden corpus (section 9) checks that they do. Where this document and
the Rust code disagree, the disagreement is a bug to be resolved by the Lean model
(ADR 9) once it exists; until then this document wins.

Notation: all times are `i64` nanoseconds of stream time. `/` on integers is
truncating division of non-negative values unless written `floor_div` (floor
towards −∞, Rust `div_euclid` with positive divisor). Additions and
multiplications on times saturate at the `i64` range. Values are IEEE binary64.

## 1. Hazards

| bit | hazard | # | decided by |
| --- | --- | --- | --- |
| 0 | `MISSING` | 1 | hot (tick) |
| 1 | `ZEROED` | 2 | cold |
| 2 | `OVERFLOW` | 3 | hot |
| 3 | `CORRUPTED` | 4 | hot (bounds), cold (redundancy) |
| 4 | `OUT_OF_ORDER` | 5 | hot |
| 5 | `TOO_RAPID` | 6 | hot |
| 6 | `INFREQUENT` | 7 | hot |
| 7 | `DELAYED` | 8 | hot |
| 8 | `COORDINATION` | 9 | cold |
| 9 | `DEGRADATION` | 10 | cold |
| 10 | `UNCHECKED` | – | hot |
| 11 | `SUMMARISED` | – | hot |
| 12–15 | reserved, MUST be 0 | | |

Hazard *n* is bit *n − 1*. The hot path never sets bits 1, 8 or 9.

## 2. Verdict

### 2.1 Wire record (16 bytes, little-endian, ADR 2)

| offset | size | field |
| --- | --- | --- |
| 0 | u8 | `confidence` |
| 1 | u8 | `action` |
| 2 | u16 | `flags` |
| 4 | u32 | `suppressed` |
| 8 | u32 | `lag_ms` |
| 12 | u8 | `format_version` = 1 |
| 13 | u8 | `rung` |
| 14 | u16 | `threshold_version` |

A decoder MUST reject `format_version != 1`, any reserved flag bit set, `action > 4`
or `rung > 3`.

### 2.2 Enumerations

`action`: 0 `pass`, 1 `annotate`, 2 `dedup`, 3 `summarise`, 4 `sample`.
`rung`: 0 `pass`, 1 `dedup`, 2 `summarise`, 3 `sample`.
The string names are the OTLP attribute values (`plausibility.action`, `plausibility.rung`).

### 2.3 Confidence

`confidence = 255 − Σ penalty[b]` over every set flag bit `b`, with saturating
subtraction (floor 0), applied in bit order. Default penalty table (indexed by bit):

| bit | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| penalty | 255 | 128 | 192 | 192 | 96 | 32 | 64 | 64 | 64 | 64 | 32 | 0 |

So a missing record has confidence 0, a delayed sample 191, a clean sample 255.
Confidence is uncalibrated in version 1 (ADR 2); the table is part of the threshold
table and travels with its version.

### 2.4 Other fields

* `suppressed`: samples this record stands for beyond itself. A record accounts for
  `1 + suppressed` samples, except a `missing` record which accounts for none.
* `lag_ms`: `max(0, lag_ns) / 1 000 000`, clamped to `u32::MAX`, where
  `lag_ns = arrival_ns − event_ns`. Aggregates carry the maximum member lag. A
  `missing` record carries `(deadline − last_event_ns)` in ms.
* `threshold_version`: the `version` of the threshold table in force.

## 3. Inputs

### 3.1 Series ids

A series id is a `u64`. Where a series has a name, the id is 64-bit FNV-1a of the
UTF-8 name (offset basis `0xcbf29ce484222325`, prime `0x100000001b3`).

### 3.2 Sample

`series u64`, `event_ns i64`, `arrival_ns i64`, `seq` optional `u64`, `value f64`.
Samples are presented in arrival order (non-decreasing `arrival_ns`); the rules below
are still total if they are not.

### 3.3 Entry points

* `observe(sample)` → zero or more records, in the order given in section 5.
* `tick(now_ns)` → `missing` records (section 6).
* `flush()` → closes every pending aggregate, in series registration order.

## 4. Threshold tables

### 4.1 Table (global) defaults

| field | default | meaning |
| --- | --- | --- |
| `version` | 1 | `threshold_version` in verdicts |
| `window_ns` | 1 s | ladder and global windows |
| `global_budget` | 100 000 | samples per window across all series |
| `sample_keep` | 10 | at rung `sample`, keep 1 in N (0 is treated as 1) |
| `missing_factor` | 3 | deadline = arrival + factor × expected interval |
| `infrequent_factor` | 2 | event gap above factor × expected interval |
| `cold_mode` | `disabled` | `disabled` (agent tier) or `required` (gateway tier) |
| `cold_valid_until_ns` | i64 min | expiry of cold-path results |
| `penalties` | 2.3 | |

### 4.2 Per-series config

| field | default (unregistered series) |
| --- | --- |
| `kind` | `gauge` (`gauge` or `counter`) |
| `expected_interval_ns` | 10 s |
| `min`, `max` | −Inf, +Inf (inclusive bounds) |
| `max_step` | +Inf (gauges only; +Inf disables) |
| `max_lag_ns` | 2 s |
| `max_skew_ns` | 1 s |
| `budget` | 0 = derived |

Effective budget: the configured `budget` if > 0, else
`clamp(2 × (window_ns / expected_interval_ns), 4, u32::MAX)`.

A series is registered by a `series` line (section 7) or implicitly with the default
config on its first sample. Re-registering replaces the config and keeps the state.

### 4.3 Bounded state (ADR 7)

The filter holds at most `max_series` series, fixed at construction. A sample whose
series is not tracked when the table is full produces one record immediately:
kind `sample`, flags `UNCHECKED` (plus cold `UNCHECKED`, same bit), action `annotate`,
rung `pass`, suppressed 0, and the over-cap counter is incremented. No state is kept
for it. The global window still counts it.

### 4.4 Cold-path validity (ADRs 7, 8)

If `cold_mode = required` and the record time is `> cold_valid_until_ns`, the record
carries `UNCHECKED`. Record time is `arrival_ns` for samples and the deadline for
`missing`. With `disabled`, cold hazards are simply not judged at this tier.

## 5. observe(sample)

Steps run in this order. `st` is the series state.

1. **Global window.** `gw = floor_div(arrival, window_ns)`. If first sample or
   `gw > global_window`: `global_window = gw`, `global_count = 0`. Then
   `global_count += 1` (saturating). `global_rapid = global_count > global_budget`.
2. **Lookup.** Find or insert the series (4.3 for the full case).
3. **Checks.** Start with `f = cold flags (4.4)`.
   1. *Lag (hazard 8).* `lag_ns > max_lag_ns` → `DELAYED`.
      `lag_ns < −max_skew_ns` → `CORRUPTED`.
   2. *Order (hazard 5).* `ooo` is true if (`seq` present, a previous in-order seq
      exists, and `seq <= last_seq`) or (a previous in-order sample exists and
      `event_ns < last_event_ns`). `ooo` → `OUT_OF_ORDER`.
   3. *Value (hazards 3, 4)*, first match wins:
      `NaN` → `CORRUPTED`; ±Inf → `OVERFLOW`; counter and `v < 0` → `OVERFLOW`;
      `v < min` or `v > max` → `CORRUPTED`; otherwise the value is *good* and:
      counter: a previous good value exists, not `ooo`, and `v < last_value` → `OVERFLOW`
      (wrap or reset); gauge: a previous good value exists, not `ooo`, and
      `|v − last_value| > max_step` → `CORRUPTED` (one IEEE subtraction, ADR 5).
   4. *Interval (hazard 7).* A previous in-order sample exists, not `ooo`, and
      `event_ns − last_event_ns > infrequent_factor × expected_interval_ns` → `INFREQUENT`.
   5. *Window and ladder (hazard 6, ADR 6).* `w = floor_div(arrival, window_ns)`.
      If the series has no window yet, or `w > st.window`: close the pending aggregate
      (5.2); if it had a window, lower the rung by `min(w − st.window, rung)`
      (at most one rung per elapsed window; reset the sample counter if it changed);
      set `st.window = w`, `window_count = 0`. A `w` earlier than `st.window` counts in
      the current window. Then `window_count += 1`; if `window_count > budget` or
      `global_rapid` → `TOO_RAPID`. Target rung: `pass` if `count <= b`, `dedup` if
      `<= 4b`, `summarise` if `<= 16b`, else `sample`. If the target is above the
      current rung: close the pending aggregate, set the rung, reset the sample counter.
4. **State update.** If not `ooo`: `last_event_ns = event_ns`; if `seq` present,
   `last_seq = seq`; if the value is good, `last_value = v`. Out-of-order samples
   change none of these.
5. **Deadline.** `deadline = arrival + missing_factor × expected_interval_ns`; the
   series is (re-)armed. Each arming allows one `missing` record.
6. **Emit by rung** (rung after step 3.5):
   * `pass`: a `sample` record; action `annotate` if `f != 0`, else `pass`.
   * `dedup`: if a run is pending and `bits(v) == bits(run.last)`, add to it; else close
     the pending aggregate and start a run with this sample.
   * `summarise`: add to the pending summary, starting one if none is pending.
   * `sample`: let `c` be the sample counter, then `c = (c + 1) mod keep`. If the old
     `c == 0` the sample is *kept*: a `sample` record with action `sample`,
     `suppressed = k` and flags `f | dropped.flags | (SUMMARISED if k > 0)`, where `k` is
     the number of samples in the pending *dropped* aggregate (which is consumed), and
     `lag_ms` the max of both. Otherwise the sample joins the dropped aggregate.

### 5.1 Aggregates

An aggregate holds: `count`, `sum` (left-to-right IEEE additions starting from the
first value), `min`/`max` (by `<`/`>`, ignoring NaN; NaN only if all values were
NaN), `last`, first/last arrival, last event time, OR of member flags, max member
lag_ms, the rung at which it started, and a sketch (5.4).

### 5.2 Closing an aggregate

| pending | record kind | action |
| --- | --- | --- |
| run | `run` | `dedup` |
| summary | `summary` | `summarise` |
| dropped | `summary` | `sample` |

`suppressed = count − 1`; flags = OR of member flags, plus `SUMMARISED` if
`count > 1`; `value = last`. Aggregates are closed: at a window change of the series,
before a rung rise, when a run's value changes, when the series' `missing` fires, and
on `flush`.

### 5.3 Record fields

`kind`, `series`, `t_first_ns`/`t_last_ns` (arrival of first/last member; the deadline
for `missing`), `event_ns` (last member; last in-order event for `missing`), `value`,
`count` (values in sum/min/max/sketch: 1 for a sample record, 0 for `missing`), `sum`,
`min`, `max`, `sketch`, and the verdict. A `sample` record has `sum = min = max = value`
and a sketch of its own value. A `missing` record has `value = min = max = NaN`,
`sum = 0`, empty sketch.

### 5.4 Sketch

Keys from IEEE bits (no logarithm, ADR 5): zero (either sign) → 0; finite non-zero
`v` → `k = (biased_exponent << 5 | top 5 mantissa bits) + 1`, negated if `v < 0`.
NaN and ±Inf are not added. At most 16 `(key, count)` slots, in insertion order. A
key already present increments its slot; a new key takes the next free slot; when
full, the count goes to the slot with the smallest `|key − k|`, ties to the lowest
index. Relative bucket width is 1/32 (≈3 %).

## 6. tick(now_ns)

If `now_ns` is earlier than the previous tick it is ignored. Otherwise every armed
series with `deadline <= now_ns` is disarmed and, in ascending `(deadline, series id)`
order, closes its pending aggregate and emits a `missing` record: flags
`MISSING` (| cold `UNCHECKED`), action `annotate`, suppressed 0, rung = current rung.
A series fires at most once per arming. The timer wheel is an implementation detail
(Rust: 1024 slots of 100 ms); only the order above is normative.

## 7. JSON Lines stream (ADR 4)

One JSON object per line. `series` ids and `seq` are decimal strings (they may exceed
2^53). Floats are JSON numbers or the strings `"NaN"`, `"+Inf"`, `"-Inf"`; readers
round to nearest. Writers in Rust use the shortest round-trip form.

### 7.1 Input

```
{"type":"table","version":1,"window_ns":1000000000,"global_budget":100000,"sample_keep":10,"missing_factor":3,"infrequent_factor":2,"cold_mode":"disabled","cold_valid_until_ns":-9223372036854775808,"penalties":[255,128,...],"max_series":1024}
{"type":"series","series":"<id>","name":"api.a.requests","kind":"counter","expected_interval_ns":1000000000,"min":0.0,"max":"+Inf","max_step":"+Inf","max_lag_ns":2000000000,"max_skew_ns":1000000000,"budget":0}
{"type":"sample","series":"<id>","event_ns":...,"arrival_ns":...,"seq":"17","value":41.2}
{"type":"tick","now_ns":...}
{"type":"flush"}
```

The first `table` line constructs the filter with `max_series`; a later one swaps the
table (`set_table`, budgets recomputed). `seq` may be `null`.

### 7.2 Output records

```
{"kind":"summary","series":"<id>","t_first_ns":..,"t_last_ns":..,"event_ns":..,"value":..,"count":..,"sum":..,"min":..,"max":..,"sketch":[[key,count],...],"confidence":..,"action":"summarise","flags":..,"suppressed":..,"lag_ms":..,"format_version":1,"rung":"summarise","threshold_version":1}
```

### 7.3 Conformance comparison

Records are compared field by field, in order; f64 by bit pattern with all NaNs
equal; never as bytes. `plausibility-sim compare expected.jsonl actual.jsonl` does
this.

## 8. Simulator, ground truth and scoring (ADR 12)

### 8.1 Simulator

Discrete-event over integer ns, queue ordered by `(time, insertion seq)`;
SplitMix64-seeded xoshiro256** PRNG implemented in the crate; noise uses only
single IEEE operations (no transcendental functions), so streams are identical on
every platform. Model: `customer.load_rps`, and for each of `api`, `fraud`,
`payment` × zones `a`, `b`, `c`: `requests` and `errors` (counters, 1 s),
`latency_ms` (gauge, 1 s, [0, 60000], step 5000), `cpu_pct` (gauge, 5 s, [0, 100],
step 60). Diurnal load `base_rps × (0.6 + 0.4 × 4x(1−x))` over the period. Event
jitter ±2 %, path lag 20–40 ms (agent + gateway). Ticks every `tick_ms` of arrival
time up to the duration, placed after samples with the same arrival time; then a
`flush`.

Injectors (applied while `start <= event time < end` to series matching the glob):
`missing` drop; `zeroed` value 0; `overflowed` counter reported relative to its value
at injection start (a wrap), gauges +Inf; `corrupted` one of NaN, −1, 1e12, 1000×v;
`out_of_order` extra lag uniform in [0, 3 intervals); `too_rapid` interval ÷
`rate_mult` (default 100) with 3/4 of samples repeating the last value; `infrequent`
keep 1 in `keep` (default 4); `delayed` extra lag `delay_ms` (default 5000);
`coordination` value ÷ 1000 (unit change); `degradation` extra lag rising linearly
to `max_extra_lag_ms` (default 1500).

### 8.2 Ground truth

One JSON line per injection: `injection`, `hazard`, `hazard_number`, `path`
(`hot`/`cold`), `derived`, `series`, `series_names`, `start_ns`, `end_ns`,
`grace_ns = 3 × largest expected interval among the series`. A `delayed` injection
also records a *derived* `out_of_order` row over `[end, end + delay]` for the backlog.

### 8.3 Score

As ADR 12. Record time span: `[t_first_ns, t_last_ns]`. An injection is detected if
a record on one of its series carries its hazard flag and its span overlaps
`[start, end + grace]`; time to detect is `max(t_first, start) − start` of the
earliest such record. False-positive rate: records (weight `1 + suppressed`, missing
weight 1) on series whose span overlaps no injection window (including derived rows
and grace), flagged with any hazard bit, over all such records. Cold-path hazards
are reported with `path: cold` and are not detection targets for the hot path.

## 9. Golden corpus (ADR 4)

`scenarios/*.toml` are the scenarios. `corpus/manifest.tsv` has one row per scenario:
name, seed, SHA-256 of the scenario file, of `input.jsonl` and of `expected.jsonl`,
record counts, and the producer. The recorded files are not committed;
`plausibility-sim corpus update --write` materialises them in `corpus/<scenario>/`.
`corpus verify` regenerates every row twice, fails on any difference or hash change,
then runs the reference hot path and compares field by field.
The Go port (`go/core`) is checked against the same rows by `go test`: it verifies the
recorded files against the manifest hashes, runs the Go hot path over each
`input.jsonl` and compares field by field with `expected.jsonl`.

### 9.1 Differential testing

`plausibility-sim filter-many <in_dir> <out_dir>` runs the reference hot path over every
`<in_dir>/*.jsonl` in one process (the batch harness of ADR 4). The Go test
`TestDifferentialAgainstRust` generates random streams biased towards edge cases
(window boundaries, counter wraps, NaN/±Inf/−0, sequence gaps and duplicates, bursts
through every rung, the cardinality cap, cold-path expiry, table swaps, backwards
ticks, saturating time arithmetic), runs both implementations and compares field by
field. Stream count and seed are set with `PLAUSIBILITY_DIFF_STREAMS` and
`PLAUSIBILITY_DIFF_SEED`. ADR 4 names the Lean
model as producer of `expected.jsonl`. The Lean model (`spec/lean`) is now the producer:
the column reads `lean-model`. The switch changed no hash: the Lean executable's output is
byte-identical to the recorded files (`spec/lean/scripts/generate-corpus.sh`), and
`tests/lean_model.rs` checks that on every scenario and on random edge-case streams.

## 10. Choices recorded here

* Flag bits, actions and rungs as in sections 1–2; penalties as in 2.3.
* Budget derivation, factors and defaults as in section 4.
* Counter sign flip and decrease are `OVERFLOW` (wrap or reset both break rates);
  bounds, NaN, step and future event time are `CORRUPTED`.
* Missing fires once per gap; the sample that ends a gap is typically `INFREQUENT`.
* Runs, summaries and dropped samples close at window boundaries, so an aggregate
  never spans more than one window.
* The threshold table swap is a plain `set_table` in this release; the lock-free
  atomic swap of ADR 8 arrives with the cold path.
* Over-cap records (4.3) carry an empty sketch: the record stands for one sample whose
  value is not tracked, so no bucket is written.
* Shortest decimal printing for the JSON stream is Rust's `{:?}`: the shortest digits that
  round-trip, the one nearest the exact value among candidates of that length, an exact tie
  going up; exponent form for `|x| >= 1e16` or `0 < |x| < 1e-4`, decimal otherwise, with at
  least one fractional digit. Input decimals are rounded to nearest from the exact value.
  The Lean model implements both; the random differential test found the tie rule.
* A tick is ignored when it falls in an earlier 100 ms wheel bucket than the previous tick
  (`target < cursor`, the first tick only starts the wheel). Within a bucket every armed
  series with deadline at or before `now` fires, as section 6 says. A scan of 1024 consecutive
  slots covers every slot, so the wheel never delays a firing.

## 11. OpenTelemetry mapping (Go Collector processor, ADRs 2, 3)

The `plausibility` processor (`go/processor`) wraps `go/core`. Everything in this
section is outside the hot-path rules: the core sees only `Sample`s, `tick` and `flush`.

### 11.1 Attributes

Every judged data point or log record gets, as OTLP attributes:
`plausibility.confidence` (int), `plausibility.flags` (int), `plausibility.action`
(string, 2.2), `plausibility.suppressed` (int), `plausibility.lag_ms` (int),
`plausibility.rung` (string), `plausibility.threshold_version` (int). Records that are
not the sample's own (`run`, `summary`, `missing`) also carry `plausibility.kind`,
`plausibility.count`, `plausibility.sum`, `plausibility.min`, `plausibility.max` (double),
`plausibility.first_arrival_ns` and `plausibility.last_arrival_ns` (int). With
`wire_verdict: true`, `plausibility.verdict` holds the 16-byte record (2.1) as bytes.

### 11.2 Series identity

Metric series: the metric name if there are no identifying attributes, otherwise
`name{k=v,...}` over the resource attributes and the data-point attributes (the data
point wins on a key clash), sorted by key, values rendered with OTLP `AsString`,
attributes whose key starts with `plausibility.` excluded. The series id is FNV-1a of
that string (3.1), so a series with no attributes has the same id as in the simulator.

Log series: one per exact body and severity within a resource: the metric-style name
`log{<resource attributes>,log.body=<body>,log.severity=<number><text>}`. Log
attributes are not part of it.

### 11.3 Samples from OTLP

* Gauge and sum number data points are judged; histograms, exponential histograms and
  summaries pass through unjudged. Points with the *no recorded value* flag are
  staleness markers, not samples, and pass through.
* `event_ns` = the point's timestamp (a log record's timestamp, else its observed
  timestamp); 0 (unset) means the arrival time.
* `arrival_ns` = the processor clock when the batch is received; every point of a
  batch has the same arrival.
* `value`: a double value, or an int value converted to f64. Logs: the severity number.
* `seq`: the int attribute named by `sequence_attribute` (default `plausibility.seq`),
  if present, reinterpreted as u64.
* Series config: `defaults` overlaid with `metrics.<metric name>`. Kind `auto` makes a
  cumulative monotonic sum a counter and everything else a gauge. Log series use
  `logs.expected_interval` (default 1 h), `logs.max_lag` and `logs.budget`.

### 11.4 Output

* A point whose `sample` record is emitted stays in place and gains the attributes.
* A point absorbed into a run, summary or dropped aggregate is removed (metrics left
  with no points are removed too).
* `run` and `summary` records are appended as new points with the series' resource,
  scope, metric (name, unit, type, temporality, monotonicity) and attributes:
  value = last value, start timestamp = first arrival, timestamp = last event time.
  Logs: a copy of the series' first log record with timestamp = last event time and
  observed timestamp = last arrival.
* `missing` records are appended as points with the *no recorded value* flag,
  timestamp = deadline and start timestamp = last event time. For logs they are dropped
  unless `logs.emit_missing` is set.
* Records that close during a batch are appended to that batch; records that close in
  a background tick or at shutdown are sent downstream as a new batch.

### 11.5 Time

`tick_on_batch` (default true) calls `tick(arrival)` before each batch;
`tick_interval` (default 1 s, 0 disables) calls `tick(now)` from a background ticker.
Shutdown calls `flush`. One filter instance per pipeline, guarded by a mutex.

### 11.6 Failure

A panic in the core is recovered: the filter is rebuilt (state lost), the affected
points pass with `UNCHECKED`, action `annotate` (ADR 7). Beyond `max_series` the core
fails open as in 4.3. `cold_mode: required` with no cold path yet means every record
carries `UNCHECKED`.

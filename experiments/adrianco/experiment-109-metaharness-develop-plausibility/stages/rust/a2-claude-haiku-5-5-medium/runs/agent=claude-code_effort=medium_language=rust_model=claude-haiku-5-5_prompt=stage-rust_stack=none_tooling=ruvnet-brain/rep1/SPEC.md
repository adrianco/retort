# SPEC: plausibility hot path, input and output streams, simulator

Status: milestones 1 and 2 of `TASK.md`. This document is the written specification
that every implementation of the hot path must follow. Where `docs/DESIGN.md` and
`docs/adr/*` leave a value open, the value chosen here applies. Where this file and
an ADR differ, the ADR wins and this file must be amended.

Conventions: "MUST" is normative. Section numbers are referenced from the code
(`plausibility-core/src/*.rs`) and from tests.

---

## 1. Scope

In this version:

- The verdict format (ADR 2), flag bits, actions, format version and threshold versioning.
- The seven hot-path checks (DESIGN.md hazards 1, 3, 4, 5, 6, 7, 8).
- The four-rung spike ladder (ADR 6) and the bounded-state and fail-open rules (ADR 7).
- The timer behaviour that makes missing updates detectable without a sample (DESIGN.md).
- The JSON Lines input stream, the verdict stream and the ground-truth log (ADR 4).
- The simulator (ADR 12): model, injections, scenarios, ground truth and scorer.

Not in this version: the cold path (hazards 2, 9, 10 and the cross-signal, clustering
and canary features), the Go port, the C ABI, the Lean model and the Kani proofs.
Hazards 2, 9 and 10 are reserved flag bits here and are never set by the hot path.

## 2. Numeric rules (ADR 5)

- Times are `i64` nanoseconds. Window indices use `div_euclid` on the window length.
- Counts are `u64` (saturating). Verdict `suppressed` and `lag_ms` are `u32` (saturating).
- Sample values are IEEE binary64. The hot path only compares them, tests them with
  `is_finite`, and computes exactly two arithmetic results:
  1. the difference `v - last` in the `max_step` check (its absolute value is compared), and
  2. the running `sum` of an aggregate, by adding each finite value in arrival order.
  No other arithmetic is performed on values. No fused operations are used.
- A non-finite value (NaN, +Inf, -Inf) is never added to a sum, a min, a max or a sketch.
- Non-finite values never become the baseline for the step check.
- Confidence is an integer computed from flags only (section 3.3).

## 3. Verdict

### 3.1 Flag bits (`verdict::flags`)

| Bit | Mask   | Name           | Hazard (DESIGN.md) | Path  |
|-----|--------|----------------|--------------------|-------|
| 0   | 0x0001 | MISSING        | 1 missing updates  | hot   |
| 1   | 0x0002 | ZEROED         | 2 zeroed           | cold  |
| 2   | 0x0004 | OVERFLOW       | 3 overflowed       | hot   |
| 3   | 0x0008 | CORRUPT        | 4 corrupted        | hot (bounds, step); cold for cross-signal |
| 4   | 0x0010 | OUT_OF_ORDER   | 5 out of order     | hot   |
| 5   | 0x0020 | TOO_RAPID      | 6 too rapid        | hot   |
| 6   | 0x0040 | INFREQUENT     | 7 infrequent       | hot   |
| 7   | 0x0080 | DELAYED        | 8 delayed          | hot   |
| 8   | 0x0100 | COORDINATION   | 9 coordination     | cold  |
| 9   | 0x0200 | DEGRADATION    | 10 degradation     | cold  |
| 10  | 0x0400 | UNCHECKED      | (fail-open marker) | -     |
| 11  | 0x0800 | SUMMARISED     | (suppression marker) | -   |
| 12-15 | 0xF000 | reserved     | -                  | MUST be zero |

Bit `k` is hazard `k+1`. This is the assignment for format version 1.

### 3.2 Actions (`verdict::action`)

| Code | Name      | Used for                                                        |
|------|-----------|-----------------------------------------------------------------|
| 0    | PASS      | a sample judged at rung 0 with no flags, or a run of one with no flags |
| 1    | ANNOTATE  | a sample judged at rung 0 with flags, or a run of one with flags; a missing record; an unchecked sample |
| 2    | DEDUP     | a run of two or more identical values (rung 1)                  |
| 3    | SUMMARISE | a window summary (rung 2), including one with count 1           |
| 4    | SAMPLE    | a kept sample at rung 3, and the representative record of dropped samples |

### 3.3 Confidence

`confidence = 255 - min(255, sum of penalties of the set flags)`, saturating at 0.

| Flag         | Penalty | Flag         | Penalty |
|--------------|---------|--------------|---------|
| MISSING      | 255     | COORDINATION | 120     |
| ZEROED       | 255     | DEGRADATION  | 100     |
| OVERFLOW     | 200     | UNCHECKED    | 127     |
| CORRUPT      | 255     | OUT_OF_ORDER | 80      |
| TOO_RAPID    | 60      | DELAYED      | 80      |
| INFREQUENT   | 60      | SUMMARISED   | 0       |

Consequences: a sample with no flags has confidence 255; an unchecked sample 128.
Penalties are fixed in format version 1 (ADR 2: calibration changes the table, not the format).

### 3.4 Layout (`Verdict::to_bytes`)

Sixteen bytes, little-endian:

| Offset | Size | Field              |
|--------|------|--------------------|
| 0      | 1    | confidence         |
| 1      | 1    | action             |
| 2      | 2    | flags (u16)        |
| 4      | 4    | suppressed (u32)   |
| 8      | 4    | lag_ms (u32)       |
| 12     | 1    | format_version (1) |
| 13     | 1    | rung (0 to 3)      |
| 14     | 2    | threshold_version (u16) |

`lag_ms` is `max(0, arrival - event) / 1_000_000`, saturating at `u32::MAX`, and for a
record that stands for several samples it is the maximum over those samples.
`suppressed` is `count - 1` (saturating). `rung` is the rung the record was produced at.
`threshold_version` is the version of the table in force when the record is emitted.

## 4. Hot-path checks

Checks run in the order below on every sample. Each sets flags; none stops the others.
The series state is only changed as described.

### 4.1 Staleness (hazard 1, MISSING)

When a sample arrives, the series' staleness deadline is set to `arrival + stale_ns`
(if `stale_ns > 0`) and the series is re-armed. When the deadline passes (section 7),
one MISSING record is emitted with `first = last = deadline`, `count = 1` and
`value` equal to the last finite value seen (NaN if none). One such record is emitted
per gap. The next sample clears the "reported" state.

### 4.2 Value checks (hazards 3 and 4)

For value `v`:

1. If `v` is not finite: CORRUPT. The baseline is not updated.
2. Else if `v < min` or `v > max`: OVERFLOW. The baseline is not updated.
3. Else, if there is a baseline `last`:
   - for a counter, `v < last` gives OVERFLOW (reset or wrap);
   - if `max_step > 0` and the step is not a counter decrease, and `|v - last| > max_step`, CORRUPT.
4. The baseline becomes `v` (only in case 3, or when there was no baseline).

Counter resets therefore update the baseline, and out-of-range gauge values do not.

### 4.3 Order (hazard 5, OUT_OF_ORDER)

- With a sequence number `q`: OUT_OF_ORDER if `q <= max_seq` (a duplicate counts). `max_seq` becomes `max(max_seq, q)`.
- With event times: OUT_OF_ORDER if `event < max_event`. `max_event` becomes `max(max_event, event)`.

### 4.4 Lag (hazard 8, DELAYED)

`lag = arrival - event` (saturating). DELAYED if `lag_limit_ns > 0` and `lag > lag_limit_ns`.

### 4.5 Interval (hazard 7, INFREQUENT)

With `expected_interval_ns > 0` and a previous arrival, `gap = arrival - last_arrival`
(saturating). INFREQUENT if `gap > expected_interval_ns * infrequent_factor`.
`last_arrival` becomes `max(last_arrival, arrival)`.

### 4.6 Rate (hazard 6, TOO_RAPID)

- Per series: the arrivals in the series' current window (section 6) are counted. TOO_RAPID if `budget > 0` and the count exceeds `budget`.
- Global: arrivals across all series are counted per global window of the same length. TOO_RAPID on every sample while the global count exceeds `global_budget` (if `> 0`).

A value of 0 for `budget` or `global_budget` disables the check.

## 5. Threshold tables (ADR 8, versioned)

A table has a `u16` version, a default `SeriesThresholds` and per-series entries
(sorted by series id; a lookup falls back to the default). Fields:

| Field | Meaning | Default (`Default`) |
|-------|---------|---------------------|
| `kind` | `gauge` or `counter` | gauge |
| `min`, `max` | inclusive value bounds | -Inf, +Inf |
| `max_step` | largest allowed step (0 = off) | 0 |
| `expected_interval_ns` | expected interval (0 = off) | 0 |
| `infrequent_factor` | gap factor for INFREQUENT | 2 |
| `stale_ns` | staleness deadline after arrival (0 = off) | 0 |
| `lag_limit_ns` | DELAYED limit (0 = off) | 0 |
| `budget` | arrivals per window before TOO_RAPID and the ladder (0 = off) | 0 |
| `sample_keep` | rung 3 keeps one in this many (at least 1) | 1 |

Validation (errors reject the engine): `min <= max` with no NaN; `max_step >= 0`;
intervals and limits non-negative; `infrequent_factor >= 1`; `sample_keep >= 1`.
A table can be swapped with `Engine::set_table`; the change applies to later samples.

The simulator's model uses these values (`plausibility-sim/src/model.rs`):

| Series kind | kind | min | max | max_step | expected | stale | lag limit | budget | keep |
|-------------|------|-----|-----|----------|----------|-------|-----------|--------|------|
| requests (counter) | counter | 0 | 1e12 | 0 | 1 s | 5 s | 5 s | 3 | 4 |
| latency_ms (gauge) | gauge | 0 | 10000 | 2000 | 1 s | 5 s | 5 s | 3 | 4 |

Engine defaults: window 1 s; global budget 0 (off); `max_series` as configured.

## 6. Spike ladder (ADR 6)

Each series counts arrivals per window (`window_ns`, aligned to multiples of it).

### 6.1 Rung target

For a window count `n` and budget `b > 0`: target 0 if `n <= b`; 1 if `n <= 4b`;
2 if `n <= 16b`; 3 otherwise. With `b = 0` the target is always 0.

### 6.2 Selection

- **Window roll.** When an arrival falls in a later window than the series' current window, with `elapsed` windows passed:
  - `base = target(previous window count)` if `elapsed == 1`, else 0;
  - `rung = max(base, rung - min(elapsed, 255))`. This is the one-rung-per-window de-escalation.
  - the window count restarts at 0.
- Arrivals that fall in an earlier window than the current one are counted in the current window.
- **Escalation.** The count including this arrival gives `target`; the rung becomes `max(rung, target)`. Escalation is immediate within a window.

### 6.3 Rung 0 (pass)

The sample is emitted as its own record (section 8) with its flags and action PASS or ANNOTATE.

### 6.4 Rung 1 (dedup) and rung 2 (summarise)

The series holds one open aggregate. A sample with the same rung as the open aggregate
is absorbed into it. Absorbing adds the count, the first and last arrival, the flags
(OR), the lag (maximum), the raw last value, and, over finite values only, the sum, min
and max. Summary aggregates also insert finite values into their sketch (section 9).

- Rung 1 aggregates are runs of identical values. An arrival whose value has the same bits as the run's last value is absorbed; a different value closes the open run (emitted) and starts a new one. NaN with the same bits counts as identical.
- An aggregate is closed (emitted) when: its window ends (section 7), the rung changes, or `flush` is called.

Record kinds on close: a summary aggregate is a Summary record (action SUMMARISE). A run
aggregate with count 2 or more is a Run record (action DEDUP); a run of count 1 is a Sample record.

### 6.5 Rung 3 (sample)

The series keeps a phase counter. An arrival with phase 0 is kept and emitted as a Sample
record with `count = dropped + 1` (`dropped` = arrivals dropped since the last kept one),
action SAMPLE, flags OR'd with the dropped arrivals' flags, and time = its arrival.
Other arrivals are dropped: they increment `dropped`, OR their flags, and record their lag
and their arrival and value as the representative. The phase advances `(phase + 1) mod sample_keep`.

Dropped arrivals are never lost: they are reported by the next kept record, or, if
rung 3 ends first or at `flush`, by a representative record (section 6.6).

### 6.6 Rung changes

When the rung changes:
- leaving rung 3 emits the pending representative record (if any): `count = dropped`,
  `suppressed = dropped - 1`, time = last dropped arrival, action SAMPLE, rung 3;
- an open aggregate is closed (emitted) before the sample is judged at the new rung.

So a sample is never judged at a rung with the previous rung's aggregate still open.

### 6.7 Global budget

Affects flags only (section 4.6); it does not change any series' rung.

## 7. Timers

Two timing wheels (`plausibility-core/src/wheel.rs`) hold series indices:

- the **staleness wheel**: one entry per series, due at `arrival + stale_ns`;
- the **window wheel**: one entry per series with an open aggregate, due at the end of its window `(window + 1) * window_ns`.

Granularity is 1 ms, with 4096 slots (4.096 s before wrap-around). An entry's exact due time is stored, so wrap-around costs visits, never early or late fires.

`advance(now)` visits every slot from the wheel's cursor to `now` (inclusive), in ascending
time order, and fires every entry with `due <= now`. Within a slot, entries are visited from
the list head (most recent insertion first). The staleness wheel is advanced first, then the
window wheel. A call with `now` earlier than the cursor's slot does nothing.

Firing:
- a staleness deadline emits a MISSING record (section 4.1), once per gap;
- a window end closes the series' aggregate (section 6.4).

Callers:
- `observe(sample)` first advances the timers to the sample's arrival time, then judges the sample. Output is therefore a function of the input sequence alone.
- `tick(now)` advances the timers to `now`, for quiet periods.
- `flush()` closes every open aggregate and emits every pending representative, in series-index order (aggregate first, then pending).

Output order within one `observe`: the records produced by `advance` (missing records, then window closes), then any records from the transition (section 6.6), then the sample's own record (rung 0, or a kept sample at rung 3). An absorbed sample emits nothing.

## 8. Records and the output stream

### 8.1 Record

| Field | Meaning |
|-------|---------|
| `series` | series id |
| `kind` | sample, run, summary or missing |
| `first_ns`, `last_ns` | arrival of the first and last sample represented (both the deadline for missing) |
| `count` | samples represented, including this record's own (missing records count 1) |
| `value` | last raw value (NaN if none) |
| `sum`, `min`, `max` | over finite values (0.0, NaN, NaN when there is none) |
| `sketch` | summary records only |
| `verdict` | the 16-byte verdict |

### 8.2 Rules (checked by `tests/properties.rs`)

- `verdict.suppressed == count - 1` (saturating). A missing record is excluded from sample accounting.
- SUMMARISED is set on every summary record and on every record with `suppressed > 0`.
- Action agrees with kind: summary is SUMMARISE; run is DEDUP; missing is ANNOTATE; sample is PASS, ANNOTATE or SAMPLE.
- Reserved bits are zero. `format_version` is 1.
- Accounting: after `flush`, the sum of `count` over non-missing records equals the number of samples observed.

## 9. Summary sketch (ADR 5)

A bucket key is `bits(v) >> 47` of a finite value: sign, exponent and the top 5 mantissa
bits, so a bucket spans at most 2^-5 (about 3 percent) of its value. Zero keeps its sign.
The representative of a bucket is the midpoint of its mantissa range, computed from bits.
There are at most 32 buckets. When a new bucket would exceed 32, the value is added to
the existing bucket with the nearest key (ties to the earliest). Quantiles use the
representatives in value order: the q-quantile is the representative of the bucket
holding the `ceil(q * count)`-th smallest value.

Accuracy holds within the bucket budget (tested on values within one binade). Beyond
that, collapsing applies and accuracy degrades; this is the bounded-state trade-off of ADR 7.

## 10. Bounded state and fail open (ADR 7)

- The series table holds at most `max_series` series, and all arrays are allocated at construction. `observe` never allocates (`tests/no_alloc.rs`).
- A sample for a new series when the table is full is emitted immediately as an ANNOTATE record with flags UNCHECKED, count 1, value as given, and `stats.unchecked` is incremented. Known series are still judged. The global budget is not counted for unchecked samples.
- Sketch memory is bounded by section 9. Aggregates exist only while open.
- The Collector processor's panic recovery (ADR 7) is outside this crate.

## 11. Input stream (JSON Lines)

One JSON object per line. Keys are sorted in the simulator's output; readers must accept any order.

1. Header, exactly once and first:
   - `{"type":"config","window_ns":N,"global_budget":N,"max_series":N,"table_version":N}`
   - `{"type":"default", <thresholds>}`
   - `{"type":"threshold","series":ID, <thresholds>}` for each series with its own thresholds.
   Thresholds fields: `kind` ("gauge" or "counter"), `min`, `max`, `max_step`, `expected_interval_ns`, `infrequent_factor`, `stale_ns`, `lag_limit_ns`, `budget`, `sample_keep`.
2. Body, in arrival order (non-decreasing arrival is recommended, not required):
   - `{"type":"sample","series":ID,"event_ns":T,"arrival_ns":T,"seq":N|null,"value":V,"attrs":{"version":"..."}}`
   - `{"type":"tick","now_ns":T}`
   - `{"type":"flush"}` (last)

`attrs` is carried for the cold path and ignored by the hot path.

### 11.1 Number encoding

Finite numbers are JSON numbers. Non-finite values are the strings `"NaN"`, `"+Inf"` and `"-Inf"`. Readers round any JSON number form to the nearest double (`serde_json` with `float_roundtrip`). Integers above 2^53 (series ids, sequence numbers) are decimal strings. Output uses the shortest round-tripping decimal.

### 11.2 Verdict stream

One record per line, with keys `series`, `kind`, `first_ns`, `last_ns`, `count`, `value`, `sum`, `min`, `max`, `sketch` (`[[key, count], ...]` in bucket order), `confidence`, `action`, `flags`, `suppressed`, `lag_ms`, `format_version`, `rung`, `threshold_version` and `verdict` (the 16 bytes as 32 hex digits).

Conformance (ADR 4) compares records field by field, `f64` by bit pattern, with all NaNs equal.

## 12. Simulator (ADR 12)

### 12.1 Generator

- PRNG: SplitMix64 seeding xoshiro256** (`rng.rs`). Output depends only on the scenario file.
- Discrete event simulation over `(time, sequence)`. Events: emission, arrival and tick. Arrivals are emitted to the stream in arrival order.
- Model (`model.rs`): customer, api, fraud and payment in zones a, b and c, each with `requests` (counter) and `latency_ms` (gauge). 24 series, ids 1 to 24, sampled once per second with a per-series phase of `37 ms * index`. Load is a triangular diurnal curve over the run (0.6 to 1.4). Counters increase by `round(rate * dt * (1 +- 5 percent))`; gauges are `base * (1 + 0.25 (load - 1)) +- 2`. Arrival delay is uniform 0 to 19 ms.
- Only IEEE arithmetic is used (no transcendental functions), so output is the same on every platform.
- Ticks are emitted once per second of the run. No ticks after the run, so no deadline falls after the end of the data.

### 12.2 Injections

Each injection applies to the series a selector names (`component/zone/metric`, any part may be `*`), for emissions in `[start, end)`.

| Hazard | Effect | Parameters (default) |
|--------|--------|----------------------|
| missing | emissions are dropped | |
| zeroed | value is 0 | |
| overflowed | value is multiplied | `scale` (10000) |
| corrupted | every n-th emission in the interval is NaN | `nan_every` (3) |
| out_of_order | even sequence numbers arrive late | `delay_ms` (1500) |
| too_rapid | emissions every 1/rate seconds | `rate_per_s` (60) |
| too_infrequent | one emission in `keep` is kept | `keep` (3) |
| delayed | arrivals are late | `delay_ms` (8000) |
| coordination | the `version` attribute is `v1` | |
| degradation | value drifts by `drift_per_s * elapsed` | `drift_per_s` (0.5) |

### 12.3 Ground truth

`truth.jsonl`, one injection per line: `hazard`, `number` (1 to 10), `path` (hot or cold), `selector`,
`series` (ids), `start_ns`, `end_ns`, `grace_ns`. The interval is on **arrival** time: for
`delayed` and `out_of_order` the end is extended by the injected delay, because affected
samples arrive that much later. `grace_ns = 3 * 1 s`, which is 3 times the largest expected interval.

### 12.4 Scorer (`score.rs`)

- Detection: an injection is detected if a record of an affected series carries the hazard's bit and its span `[first, last]` overlaps `[start, end + grace]`.
- Time to detect: the earliest matching record's `first` minus `start`, clamped at 0.
- False positives: among records on series with no active injection (including grace), the count of samples in records with any hazard bit set, over all samples in those records. A missing record counts as one.
- The cold-path hazards (2, 9, 10) are reported with path `cold`. The hot path does not set their bits, so they score 0 by design.

### 12.5 Scenarios

Eleven files in `plausibility-sim/scenarios/`: one per hazard (`h01-missing.toml` ... `h10-degradation.toml`) and `clean.toml` (no injections). Each has a `seed`, a `duration_s` of 120 and one injection (`clean` has none).

## 13. Golden corpus (ADR 4)

`corpus/manifest.tsv` has one row per scenario: `scenario`, `seed`, `scenario_sha256`, `input_sha256`, `expected_sha256`, `records`.

- `expected.jsonl` is the output of the Rust reference core (`verdicts.jsonl` from `plausibility-sim run`). **It is provisional**: ADR 4 names the Lean model as the producer, and that model is milestone 4. Until then the corpus checks that the reference core is stable, not that it is correct.
- `scripts/update-corpus.sh` rewrites the manifest and fails if two generations differ.
- `scripts/verify-corpus.sh` regenerates every row twice, fails on any difference between the two, fails on any hash change, and is the CI check.
- Corpus files are not committed (ADR 4); they are regenerated from the manifest's scenarios.

## 14. Values chosen here (open in DESIGN.md)

- Flag bits 0 to 11 as in section 3.1.
- Action codes 0 to 4 as in section 3.2.
- Confidence penalties as in section 3.3; UNCHECKED confidence 128.
- Sketch: 32 buckets, 17-bit keys, nearest-bucket collapse (section 9).
- Timer granularity 1 ms, 4096 slots (section 7).
- Window: 1 s, aligned to multiples of the window length.
- Counter reset is OVERFLOW; the reset value becomes the baseline.
- Staleness deadline is measured from arrival, not from event time.
- Missing records carry the deadline as their time.

# Plausibility hot-path specification, format version 1

Normative for every implementation (Rust `plausibility-core`, Go port, Lean model). Where
ADRs 2, 5, 6, 7, 12 fix a rule it is restated here; choices the ADRs left open are marked
**(chosen)**. The reference is `plausibility-core`; a divergence is settled by this text, then
by the Lean model once it exists.

## 1. Types and arithmetic (ADR 5)

* Times and intervals are `i64` nanoseconds; counts are `u32`/`u64`. All time arithmetic
  saturates (`saturating_sub/add`); windows use floor division (`div_euclid`).
* Values are IEEE binary64. Checks only compare, classify (NaN, infinite) and bit-compare them.
  The only arithmetic on values is `v - prev` (CORRUPTED step check) and `sum += v`
  (summaries, finite values only). No fused multiply-add may be introduced.
* Confidence is `255` minus the saturating sum of integer penalties.

## 2. Verdict (ADR 2)

16 bytes, little endian:

| off | size | field |
| --- | --- | --- |
| 0 | 1 | `confidence` |
| 1 | 1 | `action`: 0 pass, 1 annotate, 2 dedup, 3 summarise, 4 sample |
| 2 | 2 | `flags` |
| 4 | 4 | `suppressed`: samples the record stands for beyond itself |
| 8 | 4 | `lag_ms`: event-to-arrival lag, `max(0, arrival-event) / 1e6`, saturating; max over covered samples |
| 12 | 1 | `format_version` = 1 |
| 13 | 1 | `rung` 0..3 (ladder rung in force when the record was created) |
| 14 | 2 | `threshold_version` of the table in force |

**Flags (chosen).** Hazard *n* (1..10) is bit *n-1*: 0 `MISSING`, 1 `ZEROED`, 2 `OVERFLOWED`,
3 `CORRUPTED`, 4 `OUT_OF_ORDER`, 5 `TOO_RAPID`, 6 `INFREQUENT`, 7 `DELAYED`, 8 `COORDINATION`,
9 `DEGRADED`, 10 `UNCHECKED`, 11 `SUMMARISED`. Bits 12..15 are zero.

**Penalties (chosen)**, in bit order 0..11: `255, 150, 160, 200, 100, 60, 80, 90, 80, 40, 30, 0`.
`confidence = 255 - min(255, sum of penalties of set bits)`.

Action: ladder rung 3 record -> `sample`; run -> `dedup`; summary -> `summarise`; otherwise
`annotate` if any flag is set, else `pass`.

## 3. Input and output

Input operations, in stream order (arrival time non-decreasing):

* `table`: a threshold table (section 4), `max_series` (filter capacity). First line.
* `sample {series u64, seq u64 optional, event_ns, arrival_ns, value}`
* `tick {now_ns}`: advances stream time (section 6). `flush`: end of stream (section 7).

Output records (`expected.jsonl`), each standing for `1 + suppressed` input samples
(`missing` stands for none): `kind` (`sample|run|summary|missing`), `series`,
`first_ns`/`last_ns` (arrival times of the first/last covered sample; the deadline for
`missing`), `value` (sample value; run value; last value of a summary; NaN for missing),
for `summary` also `sum`, `min`, `max`, `p50`, `p99`, and the verdict fields.
JSON Lines encoding: ADR 4 (floats as numbers or `"NaN"`, `"+Inf"`, `"-Inf"`; u64 ids as decimal strings;
conformance compares parsed fields, f64 by bit pattern).

## 4. Threshold table (ADR 8)

Immutable and versioned (`u16`), swapped whole. Global: `window_ns` (default 1 s),
`global_budget` (arrivals per window over all series, default unlimited), `sample_keep`
(default 4), `cold_enabled` (default false), `cold_valid_until_ns`. Per series (override by id,
else `default`): `kind` (gauge|counter), `min`, `max`, `max_step`, `interval_ns`, `stale_ns`,
`infrequent_ns`, `max_lag_ns`, `budget`, `resync_after`, `cold_flags`.
Defaults derived from `interval_ns` **(chosen)**: `stale = 10x`, `infrequent = 3x`, `max_lag = 5x`,
`budget = 8`, `resync_after = 3`, bounds infinite.

## 5. The seven hot-path checks

Per sample, in this order, against the series state (`last_event`, `last_seq`, `prev_value`,
`step_rejects`, `last_arrival`, `missing_reported`):

1. **Out of order (5)**: with a previous accepted sample, `OUT_OF_ORDER` if (`seq` and `last_seq`
   both present and `seq <= last_seq`) or `event_ns < last_event`. An out-of-order sample updates
   no sequence, event or value state. Otherwise state is updated (`last_event`, `last_seq`).
2. **Infrequent (7)**: if not out of order, a previous event exists, no `MISSING` record was
   emitted for the gap just ended, and `event_ns - last_event > infrequent_ns`.
3. **Delayed (8)**: `arrival - event > max_lag_ns`.
4. **Value checks (3, 4)**:
   * NaN: `CORRUPTED`. +-Inf, or `v > max`, or `v < min`: `OVERFLOWED` (covers sign flips).
     Neither updates the baseline.
   * Otherwise, if the sample is not out of order: the first value becomes the baseline;
     for a `counter`, `v < prev`: `OVERFLOWED` (counter reset or wrap), baseline := `v`;
     else if `|v - prev| > max_step`: `CORRUPTED`, and after `resync_after` consecutive rejections the
     baseline := `v`; else baseline := `v`.
5. **Too rapid (6)**: `TOO_RAPID` if the series count in the current window `> budget` or the global
   window count `> global_budget` (counts include this sample, and out-of-order ones).
6. **Missing (1)**: deadline = `last_arrival + stale_ns`. When a sample arrives at or after the deadline,
   or `tick(now)` has `now >= deadline`, and none was yet reported for this gap, emit one record
   `missing` (`first = last =` deadline, flags `MISSING`, confidence 0, action annotate, lag 0,
   current rung). Reported once per gap; cleared by the next sample. A series with no sample has no deadline.
7. **Cold flags and unchecked**: if `cold_enabled`: while `arrival <= cold_valid_until_ns` the series'
   `cold_flags & (ZEROED|CORRUPTED|COORDINATION|DEGRADED)` are OR-ed in; afterwards `UNCHECKED` is set.
   With `cold_enabled` false (the stage-1 default) no cold flag or `UNCHECKED` is produced, except for series
   beyond the cardinality cap (section 8).

The flags computed here are the sample's own flags and are never removed by the ladder.

Hazards 2, 9, 10 (and the redundancy half of 4) are cold-path hazards; the hot path never sets them itself.

## 6. Spike ladder (ADR 6)

Window of a sample: `w = max(floor(arrival / window_ns), series window)`. Per series: `win_count`,
`cur_target` (peak target in the window), `rung`.

* Target of the `n`th arrival in a window: 0 if `n <= b`, 1 if `n <= 4b`, 2 if `n <= 16b`, else 3 (`b` = `budget`).
* **Escalation is immediate**: if `target > rung` the pending run/summary is closed and `rung := target`.
* **De-escalation (chosen)**: when a sample (or `tick`) moves the series to a later window,
  first close the pending record; then `if cur_target < rung { rung -= 1 }`; for `k` extra empty windows
  skipped (`k = min(3, windows_elapsed - 1)`), `rung -= min(rung, k)`; reset `win_count = 0, cur_target = 0`.
  A window that peaked at the current rung therefore holds it once; the ladder never falls faster than one rung per window.
* Global window: `gcount` resets when the global window index changes (`max` of arrival windows seen).

Behaviour by rung of the sample:

* **0 pass**: emit a `sample` record.
* **1 dedup**: a sample whose value is bit-identical to the previous sample's value (any rung) joins the open
  `run` (or opens one); a different value closes any open run and is emitted as a `sample` (rung 1).
  A closed run is `kind=run`, `value` = repeated value, `suppressed = count-1`, `SUMMARISED` if count > 1.
* **2 summarise**: samples accumulate into the open `summary` for the window: exact `count`, `sum`
  (finite values), `min`, `max`, `last`, and the bit-indexed sketch (section 9). Emitted on close with
  `suppressed = count-1`, `SUMMARISED`, action summarise, `p50`, `p99` (lower bound of the bucket).
* **3 sample**: per-series counter `keep_ctr` (starts 0, wraps): the sample is kept if `keep_ctr % sample_keep == 0`
  (then `keep_ctr += 1`; `sample_keep` of 0 is treated as 1). A kept sample is emitted with
  `suppressed` = number of samples dropped since the last kept one, their flags OR-ed in, lag max, `SUMMARISED` if
  `suppressed > 0`, action `sample`. Dropped samples accumulate (count, sum, min, max, sketch). Dropped samples
  left when the window closes are emitted as a `summary`.
* Flags of every absorbed sample are OR-ed into the record that stands for it. Summarisation never hides a hazard.
* The pending record (run, summary or drop accumulator) is closed on: rung change, window change (sample or tick), `flush`.

## 7. `tick` and `flush`

`tick(now)`: for every series in admission order: close the pending record if `floor(now/window) > series window`,
then emit `missing` if `now >= deadline` and not yet reported. Cost O(series); called on a timer, not per sample.
`flush`: close every pending record in admission order. Invariant: after `flush`, the sum of `1 + suppressed`
over all non-`missing` records equals the number of samples observed.

## 8. Bounded state and fail-open (ADR 7)

Series state is allocated at construction (`max_series`), admitted in arrival order. A sample of a
series beyond the cap is emitted at once as a `sample`, flags `UNCHECKED`, action annotate, rung 0,
and counted (`over_cap`). The filter never blocks and never drops a sample without counting it.
`observe`, `tick` and `flush` do not allocate (checked by a test with a counting allocator).

## 9. Sketch (ADR 5)

Bucket of `v > 0` finite: `e = exponent(v)`; if `e < -8` bucket 0; if `e >= 40` the last bucket; else
`((e + 8) << 3) | top-3-mantissa-bits`. 384 buckets. Non-positive, NaN: bucket 0; `+Inf`: last bucket.
Lower bound of bucket `i > 0` is the float with that exponent and mantissa prefix; bucket 0 reports 0.0.
Quantile `q = num/den`: rank `max(1, ceil(count*num/den))`, first bucket whose cumulative count reaches the rank.
Relative error under 12.5 percent (3 mantissa bits; ADR 5's 3 percent needs 5 bits, a table-size trade-off
**(chosen)**, raised if needed by a format change).

## 10. Simulator, ground truth and scoring (ADR 12)

* Series: `{customer,api,fraud,payment}.{a,b,c}.{requests (counter), latency_ms, cpu_pct}`, id = FNV-1a 64 of the name.
  Nominal interval 1 s, per-series random phase, lag 5..50 ms.
* Scenarios in `scenarios/*.toml`: `name`, `seed`, `duration_s`, and `[[injection]]` with `hazard`, `signal` (glob),
  `start_s`, `end_s`, `param`. Injectors: missing (drop), zeroed (value 0), overflowed (counter reset / gauge 1e30),
  corrupted (+4000 or +1e9 jump, NaN every 4th), out_of_order (every 3rd arrival held 1.5 s), too_rapid (`param`
  samples per interval, default 40), infrequent (keep 1 in `param`, default 5), delayed (+`param` s, default 8),
  coordination (ground truth only: no version field exists in the hot-path input), degradation (gauge drifts up
  `param` percent, default 25). A delay adds a `derived` out-of-order injection for the backlog that follows.
* A detected injection has a record on an affected series carrying the hazard's flag between start and end + grace,
  grace = 3 x the largest expected interval of its series. Time to detect = first such record time - start.
  Record time: arrival for `sample`, first-to-last span for `run`/`summary`, deadline for `missing`.
* False-positive rate: weight (`1 + suppressed`, `missing` = 1) of records carrying any hazard bit (bits 0..9) and not
  overlapping any injection window (including derived, plus grace) of their series, divided by the weight of all such records.
* Only hazards 1, 3, 4, 5, 6, 7, 8 are scored as hot-path targets; 2, 9, 10 are reported with `hot_path: false`.

## 11. Golden corpus (ADR 4)

`corpus/manifest.tsv` has one row per scenario: SHA-256 of the scenario file, of the generated `input.jsonl`, of
`expected.jsonl`, and the record count. `plausibility-sim corpus update|verify` regenerates files into `corpus/<name>/`
(git-ignored). **Until the Lean model exists, `expected.jsonl` is produced by the Rust reference**; when the model lands
the manifest is regenerated from it and any difference is a bug in one of them.

# Plausibility hot-path specification, format version 1

This is the written specification every implementation (Rust `plausibility-core`, the Go port,
the Lean model) must follow. It fills the details the design documents left open and is
subordinate to the ADRs: where an ADR decides something, this file only makes it exact.
The Rust core in `crates/plausibility-core` is the reference until the Lean model exists;
where this text and the reference disagree, that is a bug in one of them and the Lean model
(later) decides. **Choices made here that the ADRs left open are marked [choice].**

Conformance is by the golden corpus (ADR 4): outputs are compared record by record, field by
field, f64 by bit pattern with all NaNs equal.

## 1. Arithmetic rules (ADR 5)

* Times, intervals, counts are integers: times `i64` ns, counts `u32`, series ids `u64`.
  Time arithmetic that can overflow is **saturating** (`arrival - event`, deadline `+ stale`).
* Floating point values are IEEE binary64. Only these operations are allowed on them:
  comparison (`<`, `>`; any comparison with NaN is false), bit-equality (`to_bits`), `is_finite`,
  `abs`, one subtraction (`v - prev`, in the `max_step` check) and one addition per summarised
  sample (`sum += v`). No fused multiply-add; no logarithms.
* `div_euclid` (floor for positive divisors) is used for window indices.

## 2. Verdict

### 2.1 Layout (ADR 2)

16 bytes, little endian:

| offset | size | field |
|---|---|---|
| 0 | u8 | confidence |
| 1 | u8 | action |
| 2 | u16 | flags |
| 4 | u32 | suppressed |
| 8 | u32 | lag_ms |
| 12 | u8 | format_version (= 1) |
| 13 | u8 | rung (0..3) |
| 14 | u16 | threshold_version |

### 2.2 Flag bits [choice]

| bit | name | hazard | decided by |
|---|---|---|---|
| 0 | MISSING | 1 | hot (staleness deadline) |
| 1 | ZEROED | 2 | cold |
| 2 | OVERFLOWED | 3 | hot |
| 3 | CORRUPTED | 4 | hot (bounds, step, non-finite) and cold (redundancy) |
| 4 | OUT_OF_ORDER | 5 | hot |
| 5 | TOO_RAPID | 6 | hot |
| 6 | INFREQUENT | 7 | hot |
| 7 | DELAYED | 8 | hot |
| 8 | COORDINATION | 9 | cold |
| 9 | DEGRADED | 10 | cold |
| 10 | UNCHECKED | | the verdict is incomplete (series cap reached, or cold results expired) |
| 11 | SUMMARISED | | the record stands for more than one sample (`suppressed > 0`) |
| 12-15 | reserved | | MUST be zero |

`HAZARD_MASK = 0x03FF`. `COLD_MASK` = bits 1, 3, 8, 9.

### 2.3 Confidence [choice]

`confidence = 255` minus the saturating sum of penalties of every set flag:

| MISSING | ZEROED | OVERFLOWED | CORRUPTED | OUT_OF_ORDER | TOO_RAPID | INFREQUENT | DELAYED | COORDINATION | DEGRADED | UNCHECKED | SUMMARISED |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 200 | 120 | 220 | 220 | 80 | 60 | 60 | 100 | 80 | 40 | 100 | 0 |

Confidence is always a function of the record's final flags.

### 2.4 Action and rung [choice]

`action`: 0 pass, 1 annotate, 2 dedup, 3 summarise, 4 sample. `rung`: 0 pass, 1 dedup, 2 summarise, 3 sample.
For an individual sample verdict: rung 0 gives `pass` if `flags == 0` else `annotate`; rung 1 `dedup`;
rung 2 `summarise`; rung 3 `sample`. Output records carry the action of what the filter did (see 5).
`lag_ms = min(floor(max(arrival - event, 0) / 1_000_000), 2^32-1)`.
`threshold_version` is the `version` of the last `table` record applied (0 before any).

## 3. Input events (ADR 4: JSON Lines)

One JSON object per line, field `t` selects the type. Numbers are JSON numbers or the strings
`"NaN"`, `"+Inf"`, `"-Inf"`; integers above 2^53 (series ids) are decimal strings; a reader
accepts either form for any integer. Float text must be rounded correctly to nearest.

* `{"t":"table", "version", "window_ns", "global_budget", "sample_keep", "cold_enabled", "cold_valid_until_ns", <series defaults>}` all fields optional.
* `{"t":"series", "series", "name"?, <series fields>}` creates the series (if absent, subject to the cap) and patches its configuration. `name` is ignored by the core.
* `{"t":"sample", "series", "seq"?, "event_ns", "arrival_ns", "value"}` `seq` absent or null means none.
* `{"t":"tick", "now_ns"}` advances stream time (4.8).
* `{"t":"flush"}` emits all pending runs and summaries. **End of input implies a flush.**

Samples MUST be in non-decreasing arrival order; ticks interleave in stream order.

### 3.1 Series fields and defaults [choice]

| field | default | meaning |
|---|---|---|
| kind | gauge | `gauge` or `counter` |
| expected_interval_ns | 1 s | if given: `stale_ns = 5x`, `max_interval_ns = 3x` (explicit fields in the same record override) |
| stale_ns | 5 s | silence after the last arrival before MISSING |
| max_interval_ns | 3 s | arrival gap above which INFREQUENT |
| lag_limit_ns | 2 s | lag above which DELAYED |
| budget | 8 | samples per window before TOO_RAPID and the ladder engage |
| min / max | -Inf / +Inf | plausible value range |
| max_step | +Inf | largest plausible `abs(v - prev)` |
| overflow_at | 2^53 | values above are OVERFLOWED |
| cold_flags | 0 | hazard bits the cold path asserts; masked with `COLD_MASK` |

A `table` record's series fields change the **defaults used for series created afterwards**; they never alter existing series.
Table globals: `window_ns` default 1 s (non-positive values are ignored), `global_budget` 1_000_000, `sample_keep` 10
(0 behaves as 1), `cold_enabled` false, `cold_valid_until_ns` 0. Globals take effect immediately.

## 4. Hot-path semantics

State per series is fixed-size (ADR 7). The series table has capacity `max_series` (a construction parameter,
default 100 000), slots numbered in order of first appearance. `sketch_pool` (default 256) quantile sketches are
preallocated.

### 4.1 `observe(sample)`, in order

Let `now = max(now, arrival)`; `window = floor(arrival / window_ns)`.

1. **Global window.** If `window` > global window: global window = `window`, global count = 0. Increment global count (saturating).
   `global_rapid = global count > global_budget`. This counts every sample, tracked or not.
2. **Series lookup.** Unknown series and the table full: the sample passes **unchecked**: emit one `sample` record, rung 0,
   flags `UNCHECKED` (| `TOO_RAPID` if `global_rapid`), action `annotate`, `untracked += 1`. Nothing else changes. Stop.
3. **Window roll (ADR 6).** First sample of a series: its window = `window`. Else if `window` > series window:
   flush any pending record (5.2); `t = target(count, budget)`; `rung = max(t, rung - 1)` (saturating);
   `skipped = min(window - series_window - 1, 3)`; `rung = rung - skipped` (saturating); `count = 0`; series window = `window`.
   If `window` < series window, the series window is used.
4. **Ladder.** `count += 1` (saturating); `rung = max(rung, target(count, budget))` where
   `target(c, b)` = 0 if `c <= b`, 1 if `c <= 4b`, 2 if `c <= 16b`, else 3 (64-bit arithmetic).
5. **Checks.** Flags start at 0.
   * **TOO_RAPID (6):** `count > budget` or `global_rapid`.
   * **DELAYED (8):** `lag_ns > lag_limit_ns`, with `lag_ns = max(arrival - event, 0)` saturating.
   * **INFREQUENT (7):** the series has a previous arrival and `arrival - last_arrival > max_interval_ns` (saturating).
   * **OUT_OF_ORDER (5):** if the sample has `seq` and the series has a last seq: `seq <= last_seq` (duplicates included;
     gaps are not out of order). Otherwise, if the series has a last event time: `event < last_event`.
   * **Value checks** (`in_order` = not OUT_OF_ORDER; `prev` = last accepted value):
     1. `v` not finite → CORRUPTED.
     2. else *overflow class*: `v > overflow_at`, or (`min >= 0` and `v < 0`) (sign flip), or
        (`in_order`, kind counter, `prev` exists and `v < prev`) (wrap or reset) → OVERFLOWED.
     3. else `v < min` or `v > max` → CORRUPTED.
     4. else `in_order`, `prev` exists, `abs(v - prev) > max_step` → CORRUPTED.
     5. else the value is clean.
     The value is **accepted** (becomes `prev`, if `in_order`) when it is clean, or when OVERFLOWED by counter decrease only.
   * **Cold flags:** if `cold_enabled`: while `now <= cold_valid_until_ns`, OR in `cold_flags & COLD_MASK`; otherwise set `UNCHECKED`.
     Without `cold_enabled`, hazards 2, 9, 10 are simply never set.
6. **State update.** If `in_order`: last seq (if present) and last event time are set from the sample, and `prev` if accepted.
   `last_arrival = max(last_arrival, arrival)`. The staleness timer is armed with deadline `last_arrival + stale_ns` (saturating).
7. **Verdict** for this sample (returned to the caller): flags, `confidence_for(flags)`, `suppressed = 0`, `lag_ms`, rung as of step 4,
   action as in 2.4.
8. **Emission by rung**, below.

### 4.2 Emission by rung

Pending state per series is one of: none, `Run`, `Summary`, `Drops` (a series has at most one), with count, first/last arrival,
last event time, OR-ed flags, max lag, the rung it was opened at, and the end of its window.

* **Rung 0:** flush pending; emit a `sample` record with the sample's verdict.
* **Rung 1 (dedup):** if pending is a `Run` whose value is **bit-equal** to `v`: `count += 1`, last arrival/event updated, flags OR-ed,
  max lag updated. Else flush pending and open a `Run` (count 1, this value).
* **Rung 2 (summarise):** if pending is not a `Summary`: flush it and open a `Summary` (taking a sketch from the pool if one is free).
  Accumulate: `count += 1`, `sum += v`, `min = v if v < min`, `max = v if v > max` (initially `+Inf`, `-Inf`), `last = v`, flags OR-ed,
  max lag; finite `v` is added to the sketch.
* **Rung 3 (sample):** `ctr` is the series' keep counter (post-increment, wrapping `u32`). If pending is not `Drops`, flush it.
  If `ctr % sample_keep == 0`: emit a `sample` record with `suppressed = drops.count`, flags `= f | drops.flags`
  (| `SUMMARISED` if suppressed > 0), `lag_ms` from the max of the drops' and this sample's lag, action `sample`; clear drops.
  Otherwise accumulate the sample into `Drops` (same accumulation as a summary, no sketch).

A pending record's window end is `(series window + 1) * window_ns` (saturating). Flags of every merged or dropped sample are OR-ed in:
**summarisation never hides a hazard.**

### 4.3 `tick(now_ns)`

`now = max(now, now_ns)`. Series are visited in slot order. For each series: if it has a pending record whose window end `<= now`,
flush it; then, if the staleness timer is armed and `deadline <= now`, emit a `missing` record and disarm the timer.
(One `missing` record per gap; the next sample re-arms.) The timer wheel of DESIGN.md is an implementation technique:
an implementation MAY use one provided it produces exactly this output order.

`missing` record: `first = last = event = deadline`, count 1, flags `MISSING`, action `annotate`, rung = the series' rung, `lag_ms` 0.

### 4.4 `flush()`

Emit every pending record, in slot order. Does not emit `missing`.

## 5. Output records

### 5.1 Fields

`kind` (`sample` | `run` | `summary` | `missing`), `series`, `first_ns`, `last_ns`, `event_ns`, `count`, `value`, `sum`, `min`, `max`,
`p50`, `p99`, then the verdict fields `confidence`, `action` (name), `flags`, `suppressed`, `lag_ms`, `format_version`, `rung`,
`threshold_version`. All fields are always written. `count = 1 + suppressed`.
`first_ns` / `last_ns` are **arrival** times (the deadline for `missing`); `event_ns` is the event time of the last sample.

| kind | value | sum/min/max | p50/p99 | action |
|---|---|---|---|---|
| sample | the sample value | 0 | 0 | rung-based (2.4); `sample` for a kept rung-3 sample |
| run | the repeated value | 0 | 0 | dedup |
| summary (rung 2) | last value | sum/min/max | sketch quantiles, or 0 if no sketch | summarise |
| summary (flushed `Drops`) | last value | sum/min/max | 0 | sample |
| missing | 0 | 0 | 0 | annotate |

Flags of a run or summary: OR of the flags of its samples, plus `SUMMARISED` iff `count > 1`. `confidence` from those flags,
`lag_ms` the max lag, `rung` the rung it was opened at.

### 5.2 Accounting invariant

After a flush, the sum of `count` over all non-`missing` records equals the number of input samples. No sample is dropped without being counted.

### 5.3 Sketch (ADR 5)

130 `u32` buckets from the bits of the value: bucket 0 for negative (sign bit set), zero, or exponent < -8; bucket 129 for exponent > 23;
otherwise `1 + (exponent + 8) * 4 + top-two-mantissa-bits`. A bucket's value is its lower bound (0.0 for bucket 0, 2^24 for 129).
`quantile(pct)`: `rank = min(n * pct / 100, n - 1)` over the `n` finite values added; the value of the first bucket whose cumulative count exceeds `rank`.
Pool exhaustion means no sketch (quantiles 0); the pool never allocates after construction.

## 6. Output file and corpus

`expected.jsonl` has one `format_record` line per record (field order as in 5.1; f64 as shortest round-trip decimal, NaN/Inf as the
strings above; series ids above 2^53 as strings). Comparison is parsed, per field, f64 by bits (NaN == NaN), never by bytes.

The golden corpus is `corpus/MANIFEST.tsv` (ADR 4): per scenario and seed, the SHA-256 of the scenario file, the generated `input.jsonl`,
the `expected.jsonl` and the record count. `plausibility-sim corpus verify` regenerates and checks; `corpus update` rewrites;
`corpus export --out DIR` writes `DIR/<scenario>/<seed>/{input,expected,truth}.jsonl` for other implementations.
Until the Lean model exists, `expected.jsonl` is produced by the Rust reference core.

## 7. Failure behaviour (ADR 7)

State is bounded (series cap, sketch pool). Beyond the cap new series pass `UNCHECKED` and are counted. The core has no I/O and cannot
block. Expired cold results give `UNCHECKED`, never "passed". (The panic-recovery wrapper is a Collector-processor concern.)

## 8. Simulator and scorer rules (ADR 12)

* PRNG: SplitMix64 seeding xoshiro256**, in `plausibility-sim`. Series id = FNV-1a 64 of `component.zone.metric` OR `1 << 60`.
* Model: components customer, api, fraud_gw, payment; zones a, b, c; five signals each (two counters, three gauges); 60 series, 1 Hz,
  staggered phases, 10-50 ms delivery jitter, compressed diurnal triangle load. All integer arithmetic.
* Injectors: missing (drop, sequence number consumed), zeroed (value 0), overflowed (`value mod modulus`), corrupted (NaN, +Inf, 1e9, -1000, 1e308),
  out-of-order (every `every`-th sample delayed by `delay_ms`), too-rapid (`factor` copies within 0.8 of the interval, new sequence numbers),
  infrequent (one in `factor` sent), delayed (`delay_ms` added), coordination (ground truth only), degraded (linear drift).
* Scoring: as ADR 12. Detection grace = 3 x the interval. A delayed injection also writes **derived** ground truth (infrequent at its start, out-of-order at its end),
  which excludes those records from the false-positive count. Hazards 2, 9 and 10 need the cold path; a hot-path-only run reports them as undetected.
  Release targets: >= 95 % detection per hot-path hazard, <= 0.1 % false positives.

# Plausibility hot-path specification (format version 1)

This file is the written specification that `plausibility-core` (Rust), `go/core` (Go) and the
simulator's scorer implement. ADRs in `docs/adr` override `docs/DESIGN.md`; where those leave a detail
open, the choice below is binding for every implementation. A change of behaviour changes this file first.

## 1. Verdict (ADR 2)

16 bytes, little endian: `confidence u8 | action u8 | flags u16 | suppressed u32 | lag_ms u32 |
format_version u8 | rung u8 | threshold_version u16`. `format_version` is 1.

Flag bits (hazard *n* of DESIGN.md is bit *n-1*):

| bit | name | bit | name |
|---|---|---|---|
| 0 | MISSING | 6 | INFREQUENT |
| 1 | ZEROED (cold) | 7 | DELAYED |
| 2 | OVERFLOWED | 8 | COORDINATION (cold) |
| 3 | CORRUPTED | 9 | DEGRADATION (cold) |
| 4 | OUT_OF_ORDER | 10 | UNCHECKED |
| 5 | TOO_RAPID | 11 | SUMMARISED |

Bits 12-15 are zero. `HAZARD_MASK` = bits 0-9. Actions: 0 pass, 1 annotate, 2 dedup, 3 summarise, 4 sample.
Rungs: 0 pass, 1 dedup, 2 summarise, 3 sample.

**Confidence** = 255 minus the saturating sum of penalties of the set flags (SUMMARISED has none):

`MISSING 255, ZEROED 100, OVERFLOWED 200, CORRUPTED 200, OUT_OF_ORDER 100, TOO_RAPID 40, INFREQUENT 60,
DELAYED 80, COORDINATION 100, DEGRADATION 100, UNCHECKED 128`.

`suppressed > 0` always implies SUMMARISED. `suppressed` saturates at `u32::MAX`. `lag_ms` = `clamp((a - t) / 1_000_000, 0, u32::MAX)`
(truncating division; negative lag is 0), of the last sample the record covers.

## 2. Input and output

Input events (JSON Lines, ADR 4): first line optionally `{"config":{...}}`; `{"cfg":{"series":"<id>",...}}`
sets per-series thresholds; `{"tick": now_ns}`; samples `{"series":"<u64 decimal string>","t":event_ns,"a":arrival_ns,"seq":i64?,"v":value}`.
Values are JSON numbers or `"NaN"`, `"+Inf"`, `"-Inf"`. Readers MUST round numbers correctly to the nearest double
(Rust: serde_json `float_roundtrip`). At end of stream every implementation calls `flush`.
All times are `i64` nanoseconds of *stream time*; the hot path never reads a clock.

Output records: `series, kind (sample|run|summary|missing), t0, t1, a, v, sum, min, max` plus the verdict fields.
`t0/t1` are first/last event time covered (the staleness deadline for `missing`). `v` is the last value; for non-summary kinds `sum=min=max=v`.
Records are compared field by field, floats by bit pattern with all NaNs equal.

## 3. Configuration and defaults

Global: `window_ns` 1e9, `budget` 100, `global_budget` 1 000 000, `sample_keep` 4 (values < 1 act as 1), `max_series` 100 000,
`threshold_version` 1, `stale_factor` 3, `infrequent_factor` 3, `cold_required` false.
Per series (a default plus `cfg` overrides): `expected_interval_ns` 0 (disables INFREQUENT and MISSING), `min` -1e18, `max` 1e18,
`max_step` 0 (disabled), `monotonic` false, `lag_limit_ns` 0 (disabled).

## 4. Per-sample algorithm (`observe`)

1. **Global window**: `w = max(gwin, a/window_ns)` (a < 0 counts as 0). When it advances the global count resets. The count
   includes this sample; `global_rapid = count > global_budget`.
2. **Series lookup**. Series live in a table sized at construction. If the table is full, the sample is emitted at once
   as `sample`, flags `UNCHECKED` only, action annotate, rung 0, and `unchecked_overflow` is incremented. No other state changes.
3. **Ladder windows (ADR 6)**: per-series window `w = max(series.win, a/window_ns)`. If it advanced by *d*, rung drops by
   `min(d, rung)` (one per elapsed window, never below 0) and the window count resets. Then count += 1 and
   `rung = max(rung, rung_for(count))` where `rung_for` is 0 up to `budget`, 1 up to `4*budget`, 2 up to `16*budget`, else 3 (saturating).
4. **Checks**, each setting a flag:
   - `UNCHECKED` if `cold_required` and `a > cold_valid_until` (set by the cold path; initially 0).
   - Value: non-finite -> `CORRUPTED`; else `v < min` or `v > max` -> `OVERFLOWED`.
   - `OUT_OF_ORDER` if the series has a previous in-order sample and (`t < last_t`, or both have `seq` and `seq <= last_seq`).
     Gaps in `seq` are not flagged. Out-of-order samples skip the next two checks and do not update `last_*` state.
   - Otherwise, with a previous finite value and a finite `v`: `monotonic && v < last_finite` -> `OVERFLOWED` (counter reset/wrap);
     `max_step > 0 && |v - last_finite| > max_step` -> `CORRUPTED` (the only float arithmetic besides summary `sum`).
   - `INFREQUENT` if there is a previous in-order sample, `expected_interval_ns > 0` and `t - last_t > expected * infrequent_factor`.
   - `DELAYED` if `lag_limit_ns > 0` and `a - t > lag_limit_ns`.
   - `TOO_RAPID` if `rung > 0` or `global_rapid`.
5. **State update** (in-order samples only): `last_t`, `last_seq`, `last_bits`, and `last_finite` (if finite). `last_a = max(last_a, a)` for every sample;
   `missing_fired` is cleared.
6. **Dispatch on the rung** (`same` = bit pattern equal to the previous in-order value):
   - Rung 0: flush any pending record, emit the sample (action pass if flags = 0, else annotate).
   - Rung 1: if `flags & ~TOO_RAPID == 0` and `same`, the sample is absorbed into a *run* (pending kind run, same window; otherwise the old
     pending record is flushed first); the run's `suppressed` is absorbed count - 1. Otherwise flush pending and emit the sample.
   - Rung 2: every sample joins the window's *summary* (`count, sum, min, max, last`, flags OR-ed). `sum` starts as `0.0 + v`.
     `min`/`max` update with strict `<` / `>`. A different window or kind flushes the previous pending record first.
     (v1 omits the quantile sketch of ADR 5; the bucket mapping is not yet specified.)
   - Rung 3: a per-series counter `keep_ctr` keeps one sample in `sample_keep` (counter % keep == 0, then counter += 1).
     A kept sample is emitted with action sample; if samples were dropped before it, it also absorbs them: `suppressed` = dropped count,
     flags OR-ed, `t0` = first dropped time. Dropped samples accumulate in a pending *dropped* record, which carries across windows.
   - Pending records: run (action dedup), summary (action summarise), dropped (action sample, kind `sample`). A flushed record with
     *n* samples has `suppressed = n - 1`, flags OR-ed with SUMMARISED when `n > 1`, `a`/lag/rung of the last sample.
   - Flags of every absorbed sample are OR-ed into its record, so the ladder never hides a hazard (property tested).
7. Emission order within one `observe`: the flushed pending record (if any), then the sample's own record.

## 5. `tick(now)` and `flush`

`tick(now)` visits series in creation order. For each: if its pending record's window `< now/window_ns`, flush it. Then, if the series
has a previous sample, `expected_interval_ns > 0`, `missing_fired` is false and `now - last_a > expected * stale_factor`, emit a `missing`
record (flags MISSING, confidence 0, action annotate, `t0=t1=last_a + stale`, `a=now`, value 0, rung = current) and set `missing_fired`
(cleared by the next sample). `flush` emits every pending record in creation order. A `missing` record is not a sample for accounting.

**Accounting invariant**: after `flush`, the sum of `1 + suppressed` over all non-`missing` records equals the number of samples observed.

## 6. Scoring (ADR 12)

An injection is detected if a record for an affected series carries its hazard flag and its time span (`a` for samples, `t0..t1` for runs and
summaries, the deadline for `missing`) intersects `[start, end + grace]`, grace = 3 x the series interval (3 s in the shipped scenarios).
Time to detect = first such time (clamped to start) - start. False-positive rate = samples with any hazard flag bit 0-9 on records
that do not intersect any injection's `[start, max(end + grace, exclude_until)]` for that series, divided by all samples in such records
(a record counts `1 + suppressed`). `delayed` and `degradation` injections have `exclude_until` extended by the delay and a `derived` ground-truth row records
the backlog window. Hazards 2, 8, 9 are *cold*: the hot path never sets those bits, and the scorer reports them with path `cold` (detection 0 in the hot-path-only configuration).

## 7. Choices that the documents left open

Flag bit assignment and penalties (section 1), `budget` 100 and the window defaults, staleness and infrequency factors of 3, the ladder
multipliers 4x/16x exactly as ADR 6, `sample_keep` 4, absorption only of unflagged repeats at rung 1, the `unchecked_overflow` record,
and corpus expected output being produced by the Rust reference (no Lean model exists yet; ADR 9 and ADR 4 name Lean as the arbiter,
so `expected.jsonl` must be regenerated from Lean once it exists).

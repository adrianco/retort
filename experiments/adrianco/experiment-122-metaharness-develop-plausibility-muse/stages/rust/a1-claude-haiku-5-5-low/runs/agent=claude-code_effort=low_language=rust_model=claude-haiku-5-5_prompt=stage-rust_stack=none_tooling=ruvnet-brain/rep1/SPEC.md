# Plausibility hot-path specification (format version 1)

This file records every choice the design documents in `docs/` left open. Where it
differs from the documents, the ADRs win (ADR 2, 5, 6, 7, 20). Stage 1 implements
milestones 1 and 2 of `TASK.md`. The Lean model (ADR 9) and the Go port are later stages,
so this file is the only written statement of the behaviour for now.

## 1. Verdict (ADR 2)

16 bytes, little-endian, fixed layout:

| Offset | Size | Field | Notes |
| --- | --- | --- | --- |
| 0 | u8 | confidence | 255 minus the saturating sum of penalties of the set flags |
| 1 | u8 | action | 0 pass, 1 annotate, 2 dedup, 3 summarise, 4 sample |
| 2 | u16 | flags | bit layout below |
| 4 | u32 | suppressed | samples this record stands for beyond itself |
| 8 | u32 | lag_ms | max event-to-arrival lag of the samples it stands for, floor ms, clamped to 0..=u32::MAX |
| 12 | u8 | format_version | always 1 |
| 13 | u8 | rung | 0 pass, 1 dedup, 2 summarise, 3 sample (rung of the series when emitted) |
| 14 | u16 | threshold_version | version of the table in force when the sample arrived |

Flag bits (hazard h is bit h-1):

| Bit | Flag | Hazard | Decided by |
| --- | --- | --- | --- |
| 0 | MISSING | 1 | hot (staleness) |
| 1 | ZEROED | 2 | cold (table `cold_flags`) |
| 2 | OVERFLOW | 3 | hot |
| 3 | CORRUPT | 4 | hot (hot part) + cold (table `cold_flags`) |
| 4 | OUT_OF_ORDER | 5 | hot |
| 5 | TOO_RAPID | 6 | hot |
| 6 | INFREQUENT | 7 | hot |
| 7 | DELAYED | 8 | hot |
| 8 | COORDINATION | 9 | cold |
| 9 | DEGRADATION | 10 | cold |
| 10 | UNCHECKED | - | hot (fail-open, cold validity lapsed, cardinality cap) |
| 11 | SUMMARISED | - | hot (record stands for more than one sample) |
| 12-15 | reserved | - | MUST be zero in version 1 |

Default penalties (table field, one per bit 0..11): MISSING 255, ZEROED 200, OVERFLOW 255,
CORRUPT 255, OUT_OF_ORDER 60, TOO_RAPID 40, INFREQUENT 60, DELAYED 60, COORDINATION 120,
DEGRADATION 120, UNCHECKED 128, SUMMARISED 0.

Action: rung 0 gives `annotate` if any hazard bit is set, else `pass`; rung 1 gives `dedup`;
rung 2 gives `summarise`; rung 3 gives `sample`.

## 2. Input stream (ADR 4, JSON Lines)

One JSON object per line, processed in order. Numbers are JSON numbers; values may also be the
strings `"NaN"`, `"+Inf"`, `"-Inf"`. Series ids and any integer above 2^53 are decimal strings.

- `{"t":"table", ...}` publishes a threshold table (section 4). Takes effect for later samples.
- `{"t":"sample","series":"<id>","seq":<u64, optional>,"event_ns":<i64>,"arrival_ns":<i64>,"value":<f64>}`
- `{"t":"tick","now_ns":<i64>}` runs the staleness scan (section 5.1).
- `{"t":"flush"}` emits everything still held (end of stream).

Output records (`expected.jsonl`), one per line:
`{"series":"<id>","kind":"sample|run|summary|missing","time_ns":..,"end_ns":..,"value":..,"sum":..,"min":..,"max":..,"count":..,"suppressed":..,"confidence":..,"flags":..,"action":..,"lag_ms":..,"rung":..,"threshold_version":..}`
Values use the same encoding as input. `count` is the number of samples the record stands for,
and `suppressed = count - 1` for sample, run and summary records; `missing` records have count 1, suppressed 0.

## 3. Time and arithmetic (ADR 5)

- Times are i64 nanoseconds. Windows, EWMAs and rates are integers. EWMAs are `e += (x - e) >> k` on i64 (arithmetic shift = floor).
- Sample values are f64. The only arithmetic on them is `value - last` (step check) and `sum += value`.
- Comparisons on values are IEEE comparisons; NaN compares false everywhere except the non-finite test.
- No allocation on the sample path. Each filter preallocates its state at construction.

## 4. Threshold table

Global parameters: `version` (u16), `window_ns` (default 1e9), `global_budget` (u32 arrivals per window, all series), `stale_factor` (default 5), `stale_min_ns` (default 2e9), `infrequent_factor` (default 3), `penalties` ([u8; 12]), `default` config, `series` overrides `{id, config}`, `clusters` (`{member, cluster}` pairs, ADR 20).

Per-series config: `min`, `max` (f64, default -inf/+inf), `max_step` (f64, default +inf), `counter` (bool, default false), `budget` (u32 arrivals per window, default 5), `sample_keep` (u32 >= 1, default 4), `delay_margin_ns` (i64, default 1e9), `cold_checked` (bool, default false), `cold_flags` (u16, default 0), `cold_valid_until_ns` (i64, default 0).

Validation (table build fails, not sample path): budget >= 1, sample_keep >= 1, window_ns > 0, min <= max, a cluster member may map to one cluster only, and penalties apply to bits 0..11.

Clusters (ADR 20): for series `s`, `rep(s)` is the smallest member of its cluster, or `s` if unclustered. Precomputed when the table is built. The effective id is `e = rep(s)`.

## 5. Hot-path rules

State per effective series: last seq, last event time, last arrival time, last value, window index and count, expected interval EWMA with its gap count, lag EWMA with its sample count, staleness deadline, missing-reported flag, rung, sample phase, and one open accumulator (section 5.5). Series capacity `max_series` is fixed at construction.

### 5.1 `observe(sample)` (order of records matters)

Let `s` be the received id and `e = rep(s)`.

1. **Staleness for `e`.** If `e` has a deadline `d < arrival` and no missing record yet, flush its open accumulator, then emit `missing` (time = `d`, value = last value, flags = MISSING), and set missing-reported.
2. **Lazy retire (ADR 20).** If `s != e` and `s` holds state, flush that state's open accumulator (no missing), free it, and continue. Its records come before the sample's own.
3. **Cardinality cap.** If `e` has no state and `max_series` are in use, emit the sample as `sample`, rung 0, flags UNCHECKED, and count it in the unchecked-series counter. Do not create state.
4. Resolve config: entry for `e`, else default. Create state if missing.
5. **Window roll.** `w = arrival.div_euclid(window_ns)`. If `w != state.window`: flush the open accumulator; `elapsed = w - state.window` (if the series was new, skip the roll); `prev = count` if `elapsed == 1` else 0; `rung = max(target(prev), rung.saturating_sub(elapsed))`; reset the count to 0; set window to `w`.
6. Count the sample: `count += 1`. Escalation: `target(count)` > rung raises rung immediately (flush open first if the rung changes).
7. Global window: `gw = arrival.div_euclid(window_ns)`; the global counter rolls like the per-series one. If the global count after this sample exceeds `global_budget`, TOO_RAPID is set.
8. Compute checks (section 6) against the state before this sample, then update the state.
9. Route by rung (section 5.5).

`target(n)`: n <= budget gives 0; n <= 4·budget gives 1; n <= 16·budget gives 2; otherwise 3.

### 5.2 `tick(now)`

For each live state in slot order: flush any open accumulator whose window is older than `now`'s window; if `!missing_reported` and `deadline < now`, emit `missing` at the deadline as in 5.1 step 1.

### 5.3 `flush()`

For each live state in slot order, flush its open accumulator. Used at end of stream.

### 5.4 Deadline

`deadline = last_arrival + max(stale_min_ns, stale_factor * interval_ewma)`, where the interval term is zero until two gaps have been seen. The deadline is set by every accepted sample.

### 5.5 Routing and the open accumulator

The open accumulator holds `mode` (none, dedup, summary, dropped), `count`, `first_ns`, `last_ns`, `sum`, `min`, `max`, `last`, `flags` (OR of the samples), `lag_ms` (max). It is always flushed at a window roll, at a rung change, at staleness, at retire and at `flush`, so no run or summary spans windows.

Flush emits: count 1 gives `sample`; otherwise dedup mode gives `run`, and summary and dropped mode give `summary`. Its time is `first_ns`, its end is `last_ns`, its suppressed is count − 1, and SUMMARISED is set when count > 1.

- **Rung 0 (pass):** emit `sample`, suppressed 0.
- **Rung 1 (dedup):** if the open is dedup and the value's bits equal `last`, absorb. Otherwise flush and start a dedup accumulator with this sample.
- **Rung 2 (summarise):** absorb into a summary accumulator (flush first if the mode differs).
- **Rung 3 (sample):** if `phase == 0`, emit `sample` with suppressed = open.count, flags = sample flags OR open.flags, and clear the open; otherwise absorb into a dropped accumulator. Then `phase = (phase + 1) % sample_keep`. Dropped samples are counted and their flags are never lost.

### 5.6 Series capacity and state

Slots come from a preallocated pool with a free list. The index is open-addressing with linear probing, tombstones, and a fixed probe bound. Freed slots are reused in LIFO order. Everything is deterministic.

## 6. The seven hot-path checks

Let `v` be the value, `last` the previous value, and `cfg` the config of `e`.

1. **Missing (MISSING)** via section 5.1 and 5.2.
2. **Overflow (OVERFLOW)**: `v < min` or `v > max` for finite `v`; or `cfg.counter` and `v < last`. A sign flip is covered by bounds when `min >= 0`.
3. **Corrupt (CORRUPT)**: `v` is NaN or infinite; or `|v - last| > max_step` when both are finite.
4. **Out of order (OUT_OF_ORDER)**: `seq <= last_seq` when a seq is present; or `event_ns < last_event_ns`. Last values are kept at their maxima.
5. **Too rapid (TOO_RAPID)**: `count > budget` in the series window, or the global count exceeds `global_budget`.
6. **Infrequent (INFREQUENT)**: after at least 3 gaps, `arrival - last_arrival > infrequent_factor * interval_ewma`. The interval EWMA (shift 3) is updated with every gap, flagged or not. (Simplification: the value-change dimension of ADR 17 is not checked.)
7. **Delayed (DELAYED)**: after at least 3 samples, `lag > lag_ewma + delay_margin_ns`, where `lag = arrival - event`. The lag EWMA (shift 4) is updated only from samples not flagged DELAYED. The first sample initialises it.

Cold flags: `flags |= cfg.cold_flags & COLD_MASK` (bits 1, 3, 8, 9) while `arrival <= cold_valid_until_ns`. If `cfg.cold_checked` and `arrival > cold_valid_until_ns`, set UNCHECKED. The lapse of a cold table in force therefore becomes UNCHECKED, never a pass (ADR 7).

## 7. Accounting and fail-open properties tested

- For every effective id, the samples received for it equal the sum of `count` over its emitted sample, run and summary records, after `flush`.
- Every flag set on a sample appears on the record that stands for it.
- The filter never panics on any input (saturating arithmetic, bounded loops).

## 8. Simulator scoring (ADR 12, with simplifications)

An injection of hazard `h` on signals `S` over `[start, end]` is detected if a record of a series in `S` with flag `h` has its time within `[start, end + grace]`, where `grace = 3 × the largest expected interval in S`. Time to detect is the first such record time minus `start`. The false-positive rate is the count of samples on series with no active injection (including grace) that carry a hazard flag, divided by all samples on such series. A missing record counts as one sample.

## 9. Known deviations and open choices (for later stages)

- The Lean model, the Go port, the FFI crate and the cold path are not built in stage 1.
- The golden corpus `expected.jsonl` is produced by this Rust core, not by the Lean model.
- Quantile sketches (ADR 5 summary sketch) are not implemented; summaries carry count, sum, min, max and last.
- `observe` fires staleness for its own series only; the global scan is `tick`. A timer wheel is not used; `tick` scans the slots.
- The per-sample table lookup is a binary search over sorted series overrides, which allocates nothing.
- Table publication is a plain call on the single-threaded filter, not an atomic swap. Loom checks are not run.
- Kani is not used (TASK.md).

# Plausibility hot-path specification, version 1

This file is the specification the Rust reference (`plausibility-core`) and the Go port
(`go/core`) must both implement. It refines `docs/DESIGN.md` and follows `docs/adr/`.
Where this file leaves no choice, it is a decision: the value chosen is written here and
applies in every implementation. A change to behaviour is a change to this file first.

Choices marked **(choice)** are values or rules that the ADRs left open.

## 1. Time, numbers and integer rules

- Times are `i64` nanoseconds of stream time. Division of times to window indices is
  floor division (`div_euclid` in Rust, `floorDiv` in Go), so negative times are handled.
- Counts are `u64`. Lag in milliseconds is `u32`, saturating at `u32::MAX`.
- Sample values are IEEE binary64. The only value operations are comparisons, bit
  equality, `abs(v - last)` compared with `max_step`, and the summary `sum`
  (`sum += v`). No fused operations.
- Min and max are updated with strict comparisons (`if v < min`). A NaN therefore
  never becomes a min or max after the first value, which is the same in every language.

## 2. Configuration (threshold table, version 1)

| Field | Default | Meaning |
| --- | --- | --- |
| `version` | 1 | Threshold table version, written into every verdict (`threshold_version`) |
| `window_ns` | 1 000 000 000 | Window for the spike ladder. Clamped to at least 1 |
| `budget` | 100 | Samples per series per window that pass at rung 0 |
| `global_budget` | 10 000 | Samples across all series per window before `TOO_RAPID` is set everywhere |
| `sample_keep` | 10 | Rung 3 keeps one sample in `sample_keep`. Clamped to at least 1 |
| `max_series` | 100 000 | Capacity of the series table |
| `interval_ns` | 1 000 000 000 | Expected interval between samples of a series |
| `infrequent_factor` | 2 | A gap above `interval_ns * infrequent_factor` is too infrequent |
| `missing_after_ns` | 5 000 000 000 | Staleness deadline. A gap above it is missing |
| `max_lag_ns` | 5 000 000 000 | Arrival minus event time above this is delayed |
| `min`, `max` | -inf, +inf | Bounds for overflow |
| `max_step` | +inf | Largest allowed change from the last finite value before corrupted |
| `cold_required` | false | Whether the cold path is expected. If true and the sample's event time is after `cold_valid_until_ns`, the sample is flagged `UNCHECKED` |
| `cold_valid_until_ns` | 0 | Validity deadline of cold results, stream time |

The table applies to every series in version 1. Per-series overrides are out of scope
for version 1.

## 3. Verdict format (ADR 2)

16 bytes, little-endian:

| Offset | Size | Field | Notes |
| --- | --- | --- | --- |
| 0 | 1 | `confidence` | 0 to 255, see section 7 |
| 1 | 1 | `action` | 0 pass, 1 dedup, 2 summarise, 3 sample |
| 2 | 2 | `flags` | bit layout below |
| 4 | 4 | `suppressed` | samples this record stands for beyond itself |
| 8 | 4 | `lag_ms` | `max(0, arrival - event)` in ms, from the newest sample in the record |
| 12 | 1 | `format_version` | 1 |
| 13 | 1 | `rung` | ladder rung in force when the record was made, 0 to 3 |
| 14 | 2 | `threshold_version` | from the table |

Flag bits **(choice, fixes the open bit assignment)**:

| Bit | Flag | Set by |
| --- | --- | --- |
| 0 | `MISSING` | hazard 1 |
| 1 | `ZEROED` | hazard 2, cold path only (never set in version 1 hot path) |
| 2 | `OVERFLOWED` | hazard 3 |
| 3 | `CORRUPTED` | hazard 4 |
| 4 | `OUT_OF_ORDER` | hazard 5 |
| 5 | `TOO_RAPID` | hazard 6 |
| 6 | `TOO_INFREQUENT` | hazard 7 |
| 7 | `DELAYED` | hazard 8 |
| 8 | `COORDINATION` | hazard 9, cold path only |
| 9 | `DEGRADATION` | hazard 10, cold path only |
| 10 | `UNCHECKED` | fail-open, cardinality cap, expired cold verdict |
| 11 | `SUMMARISED` | record stands for more than one sample |
| 12 to 15 | reserved | always zero in format version 1 |

The hazard mask is bits 0 to 9 (`0x03FF`).

## 4. Confidence (choice)

`confidence = 255`, then for each set bit `b` in 0 to 11, subtract (saturating at 0)
the penalty:

| Bit | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Penalty | 200 | 200 | 150 | 150 | 60 | 60 | 40 | 40 | 80 | 60 | 127 | 0 |

So `MISSING` alone gives 55, `UNCHECKED` alone gives 128, and nothing set gives 255.
Calibration is a later change to this table, not to the format (ADR 2).

## 5. Hot-path checks (per sample, in this order)

Let `s` be the sample, `st` its series state. Flags are accumulated into `flags`.

1. **Window and global budget (hazard 6).** `w = floorDiv(arrival, window_ns)`.
   If the global window index differs from `w`, reset the global window and its count to 0.
   Increment the global count. If it exceeds `global_budget`, set `TOO_RAPID`.
2. **Gaps (hazards 1 and 7).** If the series has seen a sample before:
   - if `arrival - st.last_arrival > missing_after_ns` and `!st.missing_reported`, set `MISSING`;
   - if `event - st.last_event > interval_ns * infrequent_factor`, set `TOO_INFREQUENT`.
   Then set `st.missing_reported = false`.
3. **Order (hazard 5).** If `s.seq != NO_SEQ`: set `OUT_OF_ORDER` if `st.last_seq != NO_SEQ`
   and `s.seq <= st.last_seq`; then `st.last_seq = max(st.last_seq, s.seq)` (treating
   `NO_SEQ` as absent). Otherwise, set `OUT_OF_ORDER` if the series has a previous sample
   and `event < st.last_event`.
   Then, if the series has no previous sample or `event > st.last_event`, set `st.last_event = event`.
   Set `st.last_arrival = arrival` and mark the series as seen.
4. **Delay (hazard 8).** If `arrival - event` (clamped at 0) `> max_lag_ns`, set `DELAYED`.
5. **Bounds and step (hazards 3 and 4).** If `v` is finite:
   - `v < min` or `v > max`: `OVERFLOWED`;
   - kind is counter, a previous finite value exists and `v < last_finite`: `OVERFLOWED` (counter reset);
   - a previous finite value exists and `|v - last_finite| > max_step`: `CORRUPTED`;
   - then `last_finite = v`.
   If `v` is NaN or infinite: `CORRUPTED`.
6. **Cold expiry.** If `cold_required` and `event > cold_valid_until_ns`, set `UNCHECKED`.
7. **Duplicate.** `dup` is true if the series has a previous raw value and `v` has the same
   bit pattern. Then `last_raw = v`.
8. **Ladder (section 6).** Decide the action for this sample, which may emit a record.

Hazards 2, 9 and 10 are never set on the hot path in version 1. The table is the cold
path's responsibility (ADR 8).

## 6. Spike ladder (ADR 6)

Per series, per window. State: `window`, `win_count`, `rung`, `sample_ctr`, and a
pending aggregate.

**Window roll.** If `st.window != w`: set `st.window = w`, `win_count = 0`,
`rung = max(0, rung - 1)`. If the pending aggregate is non-empty and its action is
`SUMMARISE`, it is closed into a record (action `SUMMARISE`), and that record is the
output of this call (see "one record per call" below).

**Count.** `win_count += 1`. If `win_count > budget`, set `TOO_RAPID`.

**Target rung.** `target = 0` if `win_count <= budget`; `1` if `<= 4*budget`;
`2` if `<= 16*budget`; otherwise `3`. Then `rung = max(rung, target)`.
Escalation is immediate; de-escalation is one rung per window roll.

**Decision.** `forced = (flags & 0x03FF & ~TOO_RAPID) != 0`.
- Rung 0: emit.
- Rung 1: emit, unless `dup && !forced`, in which case the sample is absorbed.
- Rung 2: absorb.
- Rung 3: `sample_ctr += 1`. Emit if `(sample_ctr - 1) % sample_keep == 0` or `forced`; otherwise absorb.

**Absorb.** Fold the sample into the pending aggregate and set the pending action to the
action for the current rung (0 to 3 maps to pass, dedup, summarise, sample).

**Emit.** Fold the sample into the pending aggregate, clear the pending aggregate, and
make a record with the action for the current rung.

**One record per call (choice).** `observe` returns at most one record. If a window roll
closed a `SUMMARISE` aggregate in this call, the current sample is absorbed into a new
pending aggregate even if the rung would have emitted it. It is then reported by a later
record. This keeps the output of one call bounded and is part of the conformance contract.

**Pending aggregate.** Fields: count `n`, `sum`, `min`, `max`, `last`, first and last
arrival, `lag_ms`, OR of flags, action, and window index. Adding a newer sample: `n += 1`,
`sum += v`, strict min and max updates, `last = v`, `last_arrival = arrival`,
`lag_ms` of the newer sample, flags OR-ed, window = the sample's window.

**Record.** `count = n`, `suppressed = n - 1` (saturating), `flags = OR of flags`,
plus `SUMMARISED` if `n > 1`, and `confidence` from section 4.

**Tick flush.** See section 8.

## 7. Records and counts

Every sample is either in an emitted record or in the pending aggregate of its series.
Summing `count` over all records plus all pending aggregates gives the number of samples
observed. Suppressed samples are reported on the next emitted record of their series
(ADR 6). Flags of every absorbed sample are OR-ed into the record that reports it
(ADR 6), so no hazard is dropped by the ladder.

## 8. Tick (missing and flush)

`tick(now)`, visiting series in table slot order:
- If the series has seen a sample, `!missing_reported`, and `now > last_arrival + missing_after_ns`:
  emit a MISSING record with `count = 0`, `suppressed = 0`, action `PASS`, `rung` of the
  series, `first = last = deadline` (`last_arrival + missing_after_ns`), and set
  `missing_reported = true`. The scorer counts it as one (ADR 12).
- If the pending aggregate has `n > 0` and its window index is less than `floorDiv(now, window_ns)`:
  emit it as a record and clear it.

## 9. Fail-open and bounded state (ADR 7)

- The series table has a fixed capacity, `2 * max_series` rounded up to a power of two.
  A new series is admitted only while fewer than `max_series` series are tracked. Beyond
  that, a sample is returned at once as a record with `UNCHECKED`, action `PASS`, `count = 1`,
  and the sample's own value. The counter `unchecked_samples` is incremented.
- Table placement: `slot = mix(key) & mask` with linear probing, where `mix` is the
  splitmix64 finaliser (section 10). Tick order follows slot order, so output is
  deterministic.
- The Collector processor (Go) recovers from panics and passes affected data with `UNCHECKED`.

## 10. Hash function

`mix(x)`: `x ^= x >> 30; x *= 0xbf58476d1ce4e5b9; x ^= x >> 27; x *= 0x94d049bb133111eb; x ^= x >> 31`,
on `u64` with wrapping multiplication.

## 11. Conformance corpus (ADR 4)

A corpus is a directory `corpus/<scenario>/` with:
- `input.jsonl`: one operation per line, `{"op":"sample", ...}` or `{"op":"tick","now_ns":N}`.
  A sample has `series` (decimal string), `kind` (`"gauge"` or `"counter"`), `value`,
  `event_ns`, `arrival_ns`, and `seq` (integer, or `null` for `NO_SEQ`).
- `expected.jsonl`: one line per emitted record, in order, with `series` (decimal string),
  `action`, `flags`, `confidence`, `suppressed`, `lag_ms`, `rung`, `threshold_version`,
  `count`, `sum`, `min`, `max`, `last`, `first_ns`, `last_ns`.

Float encoding: a JSON number, or the strings `"NaN"`, `"+Inf"`, `"-Inf"`. Readers compare
f64 by bit pattern, with all NaNs equal. Integers above 2^53 are decimal strings.

The corpus is generated by the simulator from a seed, with the Rust core as the expected
output producer. The Lean model that ADR 4 names as the producer is **not built yet**
(milestone 4 scope; see README). Until it exists, the Rust core is the tie-breaker and
the Go port is checked against it.

## 12. Scoring (ADR 12)

- An injection of hazard `h` on signal `g` over `[start, end)` is **detected** if a record for
  a series of `g` carries flag `h` and its time overlaps `[start, end + grace)`. Grace is
  `3 * max expected interval` among the injection's series. Time to detect is the first such
  record time minus `start`.
  A record's time is its arrival for a single sample, first to last arrival for a merged
  record, and the deadline for a MISSING record.
- A record accounts for `count` samples; a MISSING record accounts for one.
- The false-positive rate is flagged samples on series with no active injection divided by all
  samples on such series. An injection is active from its start to its end, plus grace, plus 8 s
  for a delay (hazard 8), because a delayed sample's effect is seen that much later. "Flagged"
  means a hazard bit is set.
- Hazards 2, 9 and 10 cannot be detected on the hot path. Their scenarios are scored and
  reported as undetected. That is the correct result for version 1.

## 8. Cold path and C ABI (choices, version 1)

These apply to `plausibility-memory` (cold path, ADRs 8, 10, 14) and `plausibility-ffi`.
They are not part of the hot-path verdict rules above, and the Go port does not implement them.

- **Ring.** Micro-batches go through a bounded ring of 64 batches. When full, the oldest is
  dropped and counted (`dropped_batches`).
- **Table.** Each run publishes an immutable table with `version + 1` (starting at 1),
  `cold_flags` per series and `cold_valid_until_ns = newest record last_ns + 60 s`.
  The hot path reads it through a swap. Without a table, or past the deadline, cold hazards
  are `UNCHECKED` (R19).
- **Hazard 2 (zero while neighbours busy).** A record with value 0 on a series with `FEEDS`
  edges is `ZEROED` when every feeder is present and has `|value| >= 1.0`.
- **Hazard 4 (cross-signal).** Two `REDUNDANT` series disagree when
  `|a - b| > 0.1 * max(|a|, |b|)` (non-finite values disagree). Both get `CORRUPTED`.
- **Hazard 9 (version mismatch).** Two `COORDINATES` series whose schema versions differ
  both get `COORDINATION`.
- **Hazard 10.** A canary (expected value bit-exact, lag at most 5 000 ms, record times
  non-decreasing) that fails sets `DEGRADATION` on itself and on its `PATH` neighbours.
  Separately, a two-sided CUSUM on each series' lag (k = 0.5, h = 5, baseline = mean of the
  first 8 observations) sets `DEGRADATION` when it alarms, then resets.
- **Topology.** Series are nodes in `ruvector-graph` (git, pinned at `36563ff`). Series ids are
  decimal strings in the graph (ADR 4).
- **C ABI.** `plz_filter_new`, `plz_observe_batch` (one call judges n samples, output buffer
  must hold n records), `plz_tick`, `plz_filter_free`. All return negative statuses on
  error or panic. The header is `plausibility-ffi/include/plausibility.h`.

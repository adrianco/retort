# Plausibility hot-path specification (format version 1)

This file is the written specification of the hot path. It closes the open
details left by `docs/DESIGN.md` and the ADRs in `docs/adr`, and applies to
`plausibility-core` (Rust) and `go/core` (Go). Where this file and an ADR
disagree, the ADR wins and this file must be amended.

Every value chosen here is a default or a version-1 constant. Changing any of
them means changing `FORMAT_VERSION` or `threshold_version`, and the golden
corpus must be regenerated in the same commit.

## 1. Verdict wire format (ADR 2)

16 bytes, little-endian:

| Offset | Size | Field             | Meaning                                        |
|-------:|-----:|-------------------|------------------------------------------------|
| 0      | u8   | `confidence`      | 0..255, computed from flags (section 5)        |
| 1      | u8   | `action`          | 0 pass, 1 annotate, 2 dedup, 3 summarise, 4 sample |
| 2      | u16  | `flags`           | hazard bits (section 2)                        |
| 4      | u32  | `suppressed`      | samples this record stands for beyond itself   |
| 8      | u32  | `lag_ms`          | max event-to-arrival lag of members, saturating |
| 12     | u8   | `format_version`  | 1                                              |
| 13     | u8   | `rung`            | ladder rung in force when the record was made  |
| 14     | u16  | `threshold_version` | from `Config::threshold_version`             |

## 2. Flag bits (ADR 2)

| Bit | Flag              | Hazard (DESIGN.md) | Set by |
|----:|-------------------|--------------------|--------|
| 0   | `MISSING`         | 1 missing updates  | hot, timer (tick) |
| 1   | `ZEROED`          | 2 zeroed           | cold only (reserved in v1 hot path) |
| 2   | `OVERFLOW`        | 3 overflowed       | hot |
| 3   | `CORRUPTED`       | 4 corrupted        | hot (non-finite, max step, time order) |
| 4   | `OUT_OF_ORDER`    | 5 out of order     | hot |
| 5   | `TOO_RAPID`       | 6 too rapid        | hot (ladder rung > 0 or global budget) |
| 6   | `TOO_INFREQUENT`  | 7 infrequent       | hot |
| 7   | `DELAYED`         | 8 delayed          | hot |
| 8   | `COORDINATION`    | 9 coordination     | cold only |
| 9   | `DEGRADATION`     | 10 degradation     | cold only |
| 10  | `UNCHECKED`       | fail-open marker   | hot (table full, internal failure, cold unavailable) |
| 11  | `SUMMARISED`      | suppression marker | hot (dedup and summarise records) |
| 12-15 | reserved        | -                  | MUST be zero in version 1 |

## 3. Confidence penalty table (version 1, uncalibrated)

`confidence = 255 saturating-minus Σ penalty(flag)` over the set flags.

| Flag | Penalty | | Flag | Penalty |
|------|--------:|-|------|--------:|
| MISSING | 255 | | TOO_RAPID | 40 |
| ZEROED | 200 | | TOO_INFREQUENT | 60 |
| OVERFLOW | 200 | | DELAYED | 80 |
| CORRUPTED | 255 | | COORDINATION | 120 |
| OUT_OF_ORDER | 60 | | DEGRADATION | 120 |
| UNCHECKED | 128 | | SUMMARISED | 0 |

## 4. Integer and float rules (ADR 5)

- Times are `i64` nanoseconds. Counts are `u64`. Rates are not computed.
- Comparisons on values: `NaN` and `±Inf` are "non-finite".
- The only value arithmetic is `v - last` (max-step check) and `sum += v`
  (summaries). Both are single IEEE operations; no multiplication or fused
  expression is used on value data, so no FMA can occur.
- Non-finite values are counted but excluded from `sum`, `min` and `max`.
  Dedup equality compares bit patterns (`to_bits`).
- `min` and `max` of an empty set of finite values are `+Inf` and `-Inf`.

## 5. Series table, cap and fail-open (ADR 7)

- A fixed table of `max_series` slots, open addressing with linear probing,
  starting at `splitmix64(series) mod max_series`. Allocated once at
  construction.
- A series is registered explicitly (`register`), or on its first sample with
  `Config::default_spec`.
- When the table is full and a new series arrives, the sample is passed with
  `UNCHECKED` (action pass, count 1) and `unchecked_series` is incremented.
- Samples and ticks never panic on valid input. The Go processor wraps the core
  in recover and passes data with `UNCHECKED` on panic.

## 6. Series specification (defaults in `Config::default_spec`)

| Field | Default | Meaning |
|-------|---------|---------|
| `kind` | `Gauge` | `Counter` enables the decrease check |
| `min`, `max` | `-Inf`, `+Inf` | inclusive value bounds |
| `non_negative` | false | negative values are OVERFLOW |
| `max_step` | 0 (off) | `|v - last| > max_step` is CORRUPTED |
| `expected_interval_ns` | 0 (off) | enables MISSING and TOO_INFREQUENT |
| `max_lag_ns` | 0 (off) | `arrival - event > max_lag_ns` is DELAYED |

## 7. Global configuration

| Field | Default | Meaning |
|-------|---------|---------|
| `max_series` | 100 000 | table capacity |
| `window_ns` | 1 000 000 000 | window length (ADR 6), also global window |
| `budget` | 100 | samples per series per window before rung 1 |
| `global_budget` | 1 000 000 | samples across all series per window before TOO_RAPID everywhere |
| `sample_keep` | 4 | rung 3 keeps one in N |
| `gap_mult` | 3 | MISSING deadline and TOO_INFREQUENT threshold, in multiples of `expected_interval_ns` |
| `threshold_version` | 1 | written into every verdict |

Validation: `max_series >= 1`, `window_ns > 0`, `budget >= 1`,
`global_budget >= 1`, `sample_keep >= 1`, `gap_mult >= 1`.

## 8. Per-sample checks (hot path, in this order)

Let `event` be the event time, `arrival` the arrival time, `lag = max(0,
arrival - event)`.

1. **Time order.** `event > arrival` sets CORRUPTED. `lag > max_lag_ns` (when
   enabled) sets DELAYED.
2. **Out of order.** Sets OUT_OF_ORDER when `seq <= last_seq` (if the sample
   has a sequence number and one has been seen) or `event < last_event`.
   Out-of-order samples skip checks 3 to 5 and do not update last value.
3. **Infrequent.** In-order sample with `event - last_event > gap_mult *
   expected_interval_ns` (when enabled and a previous sample exists) sets
   TOO_INFREQUENT.
4. **Value.** Non-finite sets CORRUPTED and skips the rest. Otherwise:
   `v < min`, `v > max`, or `non_negative && v < 0` sets OVERFLOW; for a
   counter, `v < last_value` sets OVERFLOW (reset or wrap); for `max_step > 0`,
   `|v - last_value| > max_step` sets CORRUPTED. Value checks use only the
   last finite in-order value.
5. **Rate.** The series window counter is incremented. The series rung is
   `max(current rung, target(count))`, where `target(c) = 0 if c <= budget, 1 if
   c <= 4*budget, 2 if c <= 16*budget, else 3` (saturating). The global window
   counter is incremented; if it exceeds `global_budget`, TOO_RAPID is set. If
   the series rung is above 0, TOO_RAPID is set.
6. **State update.** Clears the reported-missing latch. In-order samples
   update `last_event` (maximum), `last_seq` (maximum) and the last finite
   value.

Missing detection (section 9) is the only check that runs without a sample.

## 9. Ticks, windows and missing updates

`tick(now)` visits every registered series in slot-index order and, for each:

1. If `expected_interval_ns > 0`, a previous sample exists, the missing latch
   is clear and `now > last_event + gap_mult * expected`, it emits a MISSING
   record with `time = end = deadline (last_event + gap_mult*expected)`,
   `count = 1`, `value = last finite value (0 if none)`, action ANNOTATE, and
   sets the latch.
2. If the series window has ended (`now >= window_start + window_ns`), it rolls
   the window (below).

`observe` rolls the series window when `arrival >= window_start + window_ns`
before checking the sample. The global window rolls the same way on arrival.

**Rolling a window** (`roll`): flush the pending run (section 10), then flush
the pending dropped samples as a SAMPLE record, then set `window_start` to the
window boundary containing `now` (`window_start += k * window_ns`, where `k =
(now - window_start) / window_ns`), reset the window count, and decrement the
rung by one (saturating at 0). De-escalation is therefore at most one rung per
window elapsed.

## 10. Ladder actions and records (ADR 6)

Every accepted sample is accounted for exactly once: in an emitted record, or
in pending state (run or dropped). A record's `count = 1 + suppressed` is the
number of samples it stands for.

| Rung | Action | Behaviour |
|-----:|--------|-----------|
| 0 | PASS | Emit a single-sample record immediately. |
| 1 | DEDUP | Consecutive samples with bit-identical values merge into a run. A value change, a mode change or a window roll flushes the run. Flags are OR-ed and SUMMARISED is set on the flushed record. |
| 2 | SUMMARISE | Accumulates count, sum, min, max, last, first and last arrival and max lag per window. Flushed on window roll. SUMMARISED set. |
| 3 | SAMPLE | Keeps one in `sample_keep` by a per-series counter (the first, the (N+1)-th, ...). The kept record merges the pending dropped samples with itself, `suppressed` = dropped count, flags are OR-ed. Other samples are added to the pending dropped aggregate with their flags OR-ed. |

Record fields: `time_ns` = first arrival of members (or the sample's arrival
for single records); `end_ns` = last arrival; `value` = last value; `count`,
`sum`, `min`, `max` over the members.

## 11. Fail-open and accounting invariants

- No sample is discarded without being counted: `Σ count(emitted) + pending
  samples = accepted samples` (checked by tests and the Lean model when it
  exists).
- `drain()` flushes all pending state at end of stream (used by the corpus).
- Series table overflow yields UNCHECKED records; they are counted in
  `unchecked_series`.

## 12. Golden corpus format (ADR 4, version 1)

`corpus/<scenario>/input.jsonl` contains, in order:

- one `{"op":"config", ...}` line with the scalar fields of section 7;
- zero or more `{"op":"register","series":S,"kind":"gauge"|"counter","min":F,
  "max":F,"non_negative":B,"max_step":F,"expected_interval_ns":N,
  "max_lag_ns":N,"cold":B}` lines (`cold` defaults to false);
- `{"op":"sample","series":S,"event_ns":N,"arrival_ns":N,"seq":N|null,"value":F}`
  and `{"op":"tick","now_ns":N}` lines in stream order.

Floats are JSON numbers or the strings `"NaN"`, `"+Inf"`, `"-Inf"`. Series ids
are below 2^53.

`expected.jsonl` has one line per emitted record, in emission order:
`{"series":S,"time_ns":N,"end_ns":N,"value":F,"count":N,"sum":F,"min":F,"max":F,"verdict":"<32 lowercase hex digits>"}`.

Readers compare field by field, with floats compared by bit pattern.

Corpus storage (ADR 4): the generated files are git-ignored and the committed
file is `corpus/manifest.tsv`, one row per scenario with the SHA-256 of the
scenario, input and expected output, and the record count.
`scripts/verify-corpus.sh` regenerates them.

Deviation (to be closed by ADR 9): the expected output is currently produced by
the Rust reference, not by the Lean model, because the Lean model is milestone
4. The corpus must be regenerated from Lean when it exists.

## 13. Simulator scoring (ADR 12) summary

- Detection: a hazard injection is detected if a record for an affected series
  carries the hazard flag with `time` in `[start, end + 3 * expected interval]`.
- Time to detect: first such record time minus `start`.
- False-positive rate: flagged samples (count of samples, `1 + suppressed`) on
  series with no active injection (including grace), divided by all samples on
  those series. Only hazard bits 0..9 count as flags. Detection of hazards the
  hot path cannot decide (zeroed, coordination, degradation) is reported as
  "cold path", not scored as a miss.

## 13. Cold path interface and threshold tables (ADR 8, version 1)

The cold path publishes a `ThresholdTable` and the hot path installs it with
`install_table` (Rust) or `InstallTable` (Go). A table is immutable and replaces the
previous one as a whole. It carries:

- `version` (u16): written into `threshold_version` of every later verdict. Versions
  increase by one per table, so the reader can tell which table judged a record.
- `valid_until_ns` (i64): the table covers samples arriving at or before this time.
- `cold_flags`: per-series hazard flags, limited to the cold hazard bits `ZEROED`,
  `CORRUPTED`, `COORDINATION` and `DEGRADATION` (SPEC section 2). They are OR-ed into
  every later record of that series.

Rules for series with `cold = true` (hazards 2, 4 cross-signal, 9 and 10):

1. A valid table covers the sample (arrival <= `valid_until_ns`): the series'
   `cold_flags` are OR-ed into the record.
2. No table, or the table has expired: the record gets `UNCHECKED` and is never
   reported as passed.

Series with `cold = false` are unaffected. `clear_table` removes the table.

The hot path reads the table without locks: the Rust filter is single-owner, so the
swap is a call on that owner. The cold path publishes whole tables, never partial
updates. A cross-thread swap is the caller's responsibility (the FFI and Go processor
run one filter per shard).

Cold hazards in version 1: `ZEROED` (zero while every neighbour is busy),
`CORRUPTED` (redundant measures disagree beyond tolerance), `COORDINATION` (threshold
version mismatch within a cluster), `DEGRADATION` (failed canaries, or a latched
two-sided CUSUM on per-series lag).

Default validity of a published table: 60 s (`ColdConfig::default`).

## 14. Benchmark and interfaces

- `cargo bench -p plausibility-core --bench observe` measures per-sample `observe`
  over 10 000 active series and counts allocations in the measured loop (must be 0).
- `plausibility-ffi` exports the hot path as a C ABI (`include/plausibility.h`) with
  a batch observe that reports how many samples it consumed.
- Version 1 remains `FORMAT_VERSION = 1`. Adding `cold` to the corpus register line
  and regenerating the corpus is the only change to golden files in this revision.


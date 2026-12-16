# Plausibility hot-path specification (format 1)

Status: draft for stage 1 (milestones 1 and 2). Written from `docs/PRFAQ.md`,
`docs/DESIGN.md` and ADRs 0002 to 0016, which take precedence where they
differ. Where those documents leave a value open, this file chooses one and
says so in section 13. The Rust code in `plausibility-core` implements this
file; if the two disagree, the disagreement is a bug to fix in whichever is
wrong, and a change of behaviour starts here (ADR 9).

## 1. Scope

This specification covers:

- the 16-byte verdict and the flag bit assignment (ADR 2),
- the seven hot-path checks, the four-rung spike ladder and the bounded state
  (ADRs 5, 6, 7),
- the threshold table, its validation and its installation,
- the JSON Lines input and output formats used by the simulator and the golden
  corpus (ADR 4),
- the simulator's scenarios and the rules for scoring detection (ADR 12).

It does not cover the Go port, the C ABI, the cold path, the control and model
filters, OTLP mapping or visualisation. The hot path depends on no crate, and
nothing in this specification depends on ruVector (ADR 10).

## 2. Conventions

- **Time** is an `i64` count of nanoseconds of stream time. Arithmetic on times
  saturates. `window_ns` and every interval are integers.
- **Counts** are `u64`, saturating. Verdict counts are `u32`, saturating.
- **Values** are IEEE 754 binary64. The hot path compares, classifies and
  bit-compares them. It performs exactly two value operations: the subtraction
  in the step check, and the left-to-right `sum` of finite values in a summary.
  Both are single IEEE operations with no fused multiply-add.
- **Non-finite values.** NaN and the infinities are legal inputs. They are never
  summarised into `sum`, `min`, `max` or the sketch, and they always set
  CORRUPTED.
- **Series ids** are `u64`. In JSON they are decimal strings.
- **Integer division** of times uses `div_euclid`, so negative times fall into
  the window before zero.

## 3. Verdict (16 bytes, little-endian)

| Offset | Size | Field | Meaning |
| --- | --- | --- | --- |
| 0 | u8 | `confidence` | 255 minus the penalties of the set flags, floored at 0 (section 5.3) |
| 1 | u8 | `action` | 0 pass, 1 annotate, 2 dedup, 3 summarise, 4 sample |
| 2 | u16 | `flags` | Section 4. Bits 12 to 15 must be zero |
| 4 | u32 | `suppressed` | Samples the record stands for beyond itself: `count - 1`, saturating at `u32::MAX` |
| 8 | u32 | `lag_ms` | Largest event-to-arrival lag among the represented samples, floor of ms, saturating |
| 12 | u8 | `format_version` | 1 |
| 13 | u8 | `rung` | The ladder rung that produced the record: 0 pass, 1 dedup, 2 summarise, 3 sample. Missing records carry the series' rung at the deadline |
| 14 | u16 | `threshold_version` | The `version` of the table in force |

Decoding rejects an unknown action, reserved flag bits, a format version other
than 1 and a rung above 3.

In OTLP (later stage) the fields become `plausibility.confidence`,
`plausibility.flags`, `plausibility.action`, `plausibility.suppressed`,
`plausibility.lag_ms`, `plausibility.rung` and
`plausibility.threshold_version` (ADR 2).

## 4. Flags

| Bit | Flag | Set by |
| --- | --- | --- |
| 0 | MISSING (hazard 1) | tick, at a missing-update deadline |
| 1 | ZEROED (hazard 2) | cold path only. Never set on the hot path |
| 2 | OVERFLOW (hazard 3) | value above `max`; decrease of a `monotonic` series |
| 3 | CORRUPTED (hazard 4) | non-finite value; value below `min`; step above `max_step` |
| 4 | OUT_OF_ORDER (hazard 5) | `seq` at or below the last seen; event time behind the last seen |
| 5 | TOO_RAPID (hazard 6) | series window count above `budget`; global window count above `global_budget` |
| 6 | TOO_INFREQUENT (hazard 7) | event gap above `infrequent_factor * expected_interval_ns` |
| 7 | DELAYED (hazard 8) | arrival minus event time above `max_lag_ns` |
| 8 | COORDINATION (hazard 9) | cold path only |
| 9 | DEGRADATION (hazard 10) | cold path only |
| 10 | UNCHECKED | see section 6.8 |
| 11 | SUMMARISED | the record stands for more than one sample (`count > 1`) |
| 12 to 15 | reserved | must be zero |

Hazards 2, 9 and 10 need the cold path (ADR 8). Until it exists they are
never set, and every record carries UNCHECKED, so a consumer never reads
"no flag" as "checked and fine" (ADR 7).

## 5. Thresholds

### 5.1 Table

A threshold table is immutable once installed. The engine installs a new table
at a position in the input stream, so the verdicts of a stream can be replayed
from the stream and the table versions alone (ADR 8).

| Field | Default | Meaning |
| --- | --- | --- |
| `version` | (given) | Written to every verdict |
| `window_ns` | 1 000 000 000 | Length of a rate window |
| `budget` | 10 | Arrivals per series per window that the pass rung tolerates |
| `global_budget` | 1 000 | Arrivals across all series per window before TOO_RAPID is set |
| `dedup_factor` | 4 | Rung 1 is entered above `budget` |
| `summarise_factor` | 16 | Rung 2 is entered above `budget * dedup_factor`; rung 3 above `budget * summarise_factor` |
| `sample_keep` | 8 | On rung 3, one sample in this many is kept |
| `missing_factor` | 3 | A series is missing when `now - last_arrival > missing_factor * expected_interval_ns` |
| `infrequent_factor` | 2 | See section 4, bit 6 |
| `penalties` | 200, 200, 200, 200, 120, 60, 80, 80, 150, 100, 100, 0 | Per flag bit 0 to 11 (section 5.3) |
| `cold_valid_until_ns` | null | Stream time until which cold-path results are valid. Null means no cold path has reported |
| per-series | defaults | `expected_interval_ns`, `min`, `max`, `max_step`, `monotonic`, `max_lag_ns` |

Per series: `expected_interval_ns > 0`; `max_lag_ns >= 0`; `min`, `max` and
`max_step` are not NaN; `min <= max`; `max_step >= 0`. The default
`min` and `max` are `-inf` and `+inf`, and the default `max_step` is `+inf`.

### 5.2 Per-series state (fixed size)

Each series has, at most: the last event time, the last arrival time, the last
sequence number, the last finite value, the current window index and its
count, the rung, one open run, one open summary window, one open dropped-sample
group and a keep counter. Its size is fixed, so memory is bounded by the series
capacity given at construction (ADR 7).

### 5.3 Confidence

`confidence = 255 - min(255, sum of penalties of the set flags 0 to 11)`.

The penalties are a table, not a formula. Calibration across signal types (a
DESIGN.md open question) changes the table, not the format (ADR 2).

### 5.4 Ladder thresholds

Given `c`, the number of arrivals of a series in its current window, the target
rung is 0 if `c <= budget`; 1 if `c <= budget * dedup_factor`; 2 if
`c <= budget * summarise_factor`; otherwise 3. Multiplication saturates.

## 6. Hot-path rules

### 6.1 Per sample

`observe(sample)` runs these steps in order. The checks in steps 2 to 4 run on
every sample, whatever rung the series is on (ADR 6: suppression never hides a
hazard).

1. **Series lookup.** A series not yet in the table is inserted if the table has
   room; otherwise see section 6.8.
2. **Value checks** (hazards 3 and 4). Non-finite: CORRUPTED. Finite: if a last
   finite value exists, CORRUPTED when `|v - last| > max_step`, and OVERFLOW
   when `monotonic` and `v < last`. Then OVERFLOW when `v > max`, or CORRUPTED
   when `v < min`. The last finite value becomes `v`.
3. **Ordering and gaps** (hazards 5 and 7). When the series has been seen:
   OUT_OF_ORDER when `seq <= last_seq` or `event < last_event`; TOO_INFREQUENT
   when `event >= last_event` and `event - last_event > infrequent_factor *
   expected_interval_ns`. The last event becomes `max(last_event, event)`, and
   the last sequence becomes `max(last_seq, seq)`. A missing `seq` skips the
   sequence test.
4. **Delay** (hazard 8). DELAYED when `arrival - event > max_lag_ns`. The
   recorded lag is `max(arrival - event, 0)`.
5. **Window.** `w = arrival.div_euclid(window_ns)`. If `w` is later than the
   series' window, the series rolls (section 6.2). The series' last arrival
   becomes `max(last_arrival, arrival)`.
6. **Rate** (hazard 6). The series' window count increases by one; TOO_RAPID
   when it exceeds `budget`. The global window (also `window_ns`) counts every
   arrival; a late arrival is counted in the current global window. TOO_RAPID
   when the global count exceeds `global_budget`.
7. **Ladder.** The rung becomes `max(rung, target(window count))`, so
   escalation is immediate. Open state of other rungs is flushed (section 7),
   then the sample is handled on the rung in force.

### 6.2 Windows and the ladder

- A series' rung can only rise within a window.
- When a series rolls to a new window: all of its open state is flushed, its
  window count becomes 0, and its rung falls by one (not below 0). So the rung
  falls at most one per window.
- Windows never move backwards: a late arrival is counted in the window the
  series is already in.
- A series that is first seen starts at window `w`, rung 0.

### 6.3 Hazards 1 and 8

Hazard 1 is raised by tick (section 6.6). Hazard 8 is raised per sample
(section 6.1, step 4).

### 6.4 Summary of checks

The seven hot-path checks are: MISSING (tick), OVERFLOW, CORRUPTED (bounds and
step, not the cold consistency test), OUT_OF_ORDER, TOO_RAPID, TOO_INFREQUENT
and DELAYED. They cover hazards 1, 3, 4 (hot part), 5, 6, 7 and 8.

### 6.5 Lag

`lag_ms` is the largest `max(arrival - event, 0)` among the samples a record
stands for, divided by 1 000 000 and floored, saturating at `u32::MAX`.

### 6.6 Tick

`tick(now)` visits every series that has been seen, in order of first
appearance. For each it:

1. rolls the series if `now.div_euclid(window_ns)` is later than its window;
2. raises MISSING, if no missing record is open for the series and
   `now > last_arrival + missing_factor * expected_interval_ns`. The record's
   time is the deadline, `last_arrival + missing_factor * expected_interval_ns`.
   One MISSING record is emitted per silence; the next arrival reopens it.

### 6.7 Finish

`finish()` flushes all open state of every series, in order of first
appearance. Replay calls it at the end of the stream, so every sample is
accounted for.

### 6.8 Fail-open and bounded state (ADR 7)

- **Table full.** A new series beyond `max_series` passes straight through as
  one PASS record with UNCHECKED. It keeps no state, and `unchecked_samples` is
  incremented.
- **Cold path absent or expired.** UNCHECKED is set on every record when
  `cold_valid_until_ns` is null, and on records whose last sample time is after
  it. Section 4 gives the reason.
- The engine does not block, does not allocate per sample (tested) and never
  drops a sample without a record that counts it.

## 7. Ladder actions and records

Every record carries the fields in section 9. The action names are fixed.

### 7.1 Rung 0, pass (`pass`)

Each sample becomes one PASS record with `count = 1`, its own value and its own
flags.

### 7.2 Rung 1, dedup (`dedup`)

A run is a maximal sequence of consecutive samples on the same series whose
values are bit-equal (so NaN equals NaN with the same bits, and +0 differs from
-0). A run is open until a sample with a different bit pattern arrives, the
series rolls, the rung changes, or `finish` is called. The record holds the
count, the first and last arrival, the last value, the OR of the flags and the
largest lag.

### 7.3 Rung 2, summarise (`summarise`)

A summary covers the samples of one window that arrive on rung 2. It is flushed
when the series rolls, the rung changes, or `finish` is called. It holds:

- `count`: every sample, finite or not;
- `summary.finite`: the number of finite values;
- `summary.sum`: the left-to-right sum of finite values in arrival order (0 when there are none);
- `summary.min`, `summary.max`: over finite values, NaN when there are none;
- `summary.sketch`: up to 32 `(key, count)` buckets, with `unbucketed` for values
  that found no free slot. A key is the top 17 bits of the IEEE pattern: sign,
  exponent and five mantissa bits, so a bucket is about 3 percent wide. Zero
  and negative zero use key 0. Keys are in insertion order;
- `value`: the last value; the OR of the flags; the largest lag.

Quantile queries are not part of format 1. The sketch is stored so that
summaries can be merged later (DESIGN.md).

### 7.4 Rung 3, sample (`sample`)

A per-series counter `k` advances on each rung-3 sample and is never reset. Sample
`k` is kept when `k mod sample_keep == 0`, so the first rung-3 sample of a series
is kept. A kept sample
produces a record with `count = 1 + dropped`, where `dropped` counts the samples
dropped since the previous kept one. Its flags are its own OR the OR of the
dropped samples. Dropped samples produce no record of their own, so their
flags and count are carried by the next kept record or by the flush at a roll,
rung change or `finish`. That flush is also an action `sample`, with the last
dropped value.

### 7.5 Missing (`annotate`)

A MISSING record has action `annotate`, `count = 1`, rung equal to the series'
rung, and the deadline as its time. It covers no sample.

### 7.6 Record fields and time

Each record has: `series`, `action`, `rung`, `first_ns`, `last_ns`, `count`,
`value`, `summary` (summarise only) and the 16-byte verdict. The time of a record
is its arrival for a pass or a kept sample; its first to last arrival for dedup,
summarise and a flushed group; its deadline for annotate.

The verdict's SUMMARISED flag is set exactly when `count > 1`.

### 7.7 Emission order

Records are emitted in the order the engine produces them. Within a `tick`, the
records of each series come in the order of section 6.6, and series are visited
in order of first appearance. Output order is not time order.

## 8. Invariants

These hold for every input and are tested in `plausibility-core/tests`.

- **Accounting.** For each series, the sum of `count` over its records that are
  not `annotate` equals the number of its samples in the input.
- **No hidden hazard.** For each sample, the hazard flags its checks raise
  (everything except TOO_RAPID and MISSING, which depend on the ladder and on
  time) are carried by a record that covers its arrival: the union of flags of
  records whose span contains the arrival includes them.
- **Determinism.** The same table and input give the same records.
- **Round trip.** Every verdict decodes to what was encoded.
- **Bounded memory and no allocation per sample** (tested with a counting
  allocator).

## 9. JSON Lines: output

One record per line, keys in sorted order:

```json
{"action":"dedup","confidence":95,"count":1,"first_ns":120834742876,"flags":1056,"lag_ms":34,"last_ns":120834742876,"rung":1,"series":"4","summary":null,"suppressed":0,"threshold_version":1,"value":20810.0,"verdict":"5f022004000000002200000001010100"}
```

This is a real line from `corpus/too_rapid/expected.jsonl`. Its flags are
UNCHECKED (1024) and TOO_RAPID (32), and its confidence is 255 - (100 + 60) = 95.

`summary` is `null` except for summarise records, where it is
`{"finite","sum","min","max","unbucketed","sketch":[[key,count],...]}`.
`verdict` is the 16 bytes in lower-case hex. Non-finite numbers are the strings
`"NaN"`, `"+Inf"` and `"-Inf"` (ADR 4).

## 10. JSON Lines: input

The first line is `{"kind":"engine","max_series":N}`. The second line is a
table. Each later table line installs a new version at that point. Then come:

- `{"kind":"table", ...}`: version, knobs, `penalties` (12 integers),
  `cold_valid_until_ns` (integer or null), `defaults` and `series` (an object
  keyed by series id). Thresholds are `expected_interval_ns`, `min`, `max`,
  `max_step`, `monotonic` and `max_lag_ns`.
- `{"kind":"sample","series":"1","event_ns":...,"arrival_ns":...,"seq":n|null,"value":v}`.
  Extra keys (the simulator writes `"schema"`) are ignored by the hot path.
- `{"kind":"tick","now_ns":...}`.
- `{"kind":"end"}`, which must be the last line. It makes replay call `finish`.

Lines must arrive in stream order, which the simulator produces by arrival time.

## 11. Simulator and scoring (ADR 12)

### 11.1 Model

Three zones (a, b, c) with three signals: `api.requests` (a cumulative
counter), `api.latency_ms` and `fraud.latency_ms` (gauges). Series ids are
`1 + zone * 3 + signal`, so 1 to 9. Each series is sampled once a second. The
load is an integer triangle wave between 700 and 1300 permille over the
scenario. Noise and the arrival lag (20 ms plus 0 to 30 ms) come from a
xoshiro256** generator seeded by SplitMix64. The model uses integer arithmetic
only, so streams do not depend on libm.

Events are kept in a priority queue ordered by `(time, creation order)`. Ticks
run once a second for the length of the scenario, and stop there.

### 11.2 Injectors

| Hazard | Effect on the samples of the selected series in the interval |
| --- | --- |
| missing | every sample is dropped |
| zeroed | value set to 0 |
| overflowed | counter: every fifth sample wraps to 10 bits. Gauge: every fifth sample gets +1e9 |
| corrupted | every tenth sample is negated |
| out_of_order | every fourth sample arrives 2.5 s late |
| too_rapid | sampling interval becomes one tenth of a second |
| too_infrequent | two samples of every three are dropped |
| delayed | arrival is 10 s late. A derived out-of-order injection covers the 10 s after the interval |
| coordination | the `schema` field reads `v2` (cold) |
| degradation | value drifts up by 0.5 ms per second from the interval start (cold) |

### 11.3 Scoring

These rules come from ADR 12, with the choices it leaves open made here.

- **Injection and grace.** Grace is 3 times the expected interval, 3 s here.
- **Detection.** An injection is detected when a record for an affected series
  carries the hazard's flag and its span overlaps `[start, end + grace]`. Time
  to detect is `max(first, start) - start`, the time from the injection start
  to the first flagged record that overlaps it.
- **Hazard rows.** Detection rate is detected over injected, per hazard.
  Cold-path hazards are reported but not scored.
- **False positives.** A record is inactive when it overlaps no active interval
  on its series. Active intervals are `[start, end + grace]` of every injection,
  derived ones included. Flagged samples are the samples of inactive records with
  a hazard bit set. Every count is weighted by `count`. Records on inactive
  series count toward the total.
- **Release targets** (DESIGN.md): at least 95 percent detection per hot-path
  hazard, and at most 0.1 percent false positives.

## 12. Golden corpus (ADR 4)

A scenario's generation is byte-identical for the same seed and code. The
corpus records, per scenario, the SHA-256 of the scenario file, the input, the
ground truth and the expected output, and the number of records. These go in
`corpus/manifest.tsv`, which is checked in. The generated files
(`corpus/<name>/`) are git-ignored, because they are about 21 MB and regenerate
exactly.

`expected.jsonl` is produced by the Rust reference until the Lean model exists
(ADR 9). The manifest's `producer` column says so. The Lean model will then
become the producer, and the differential harness will check both
implementations against it.

`plausibility-sim corpus verify` regenerates every scenario twice, fails if the
two generations differ, and fails if any hash differs from the manifest. A
changed row must be explained by a change to this specification, the simulator
or a scenario in the same commit.

## 13. Choices made where the design left detail open

| Question | Choice | Why |
| --- | --- | --- |
| Flag bit assignment | Bits 0 to 9 are hazards 1 to 10 in order; 10 is UNCHECKED; 11 is SUMMARISED | ADR 2 fixes 12 bits and leaves 12 to 15 spare |
| Penalty values | Section 5.1 | Fixed table, calibration later (ADR 2) |
| Threshold defaults | Section 5.1 | Chosen to match the scenarios |
| Ladder factors | 4, 16 and 8 for sampling | ADR 6 gives 4x and 16x; the sampling rate is a choice |
| Rate window | 1 s, from arrival time | ADR 6 default |
| Missing deadline | `missing_factor = 3` expected intervals after the last arrival | DESIGN.md gives no value |
| Infrequent threshold | `infrequent_factor = 2` on event gaps | DESIGN.md leaves the rate test open |
| Lag threshold | 2 s by default | Above the simulated lag of 20 to 50 ms |
| Dedup equality | Bit equality | Exact, and total over NaN |
| Summary sketch | 32 slots, 17-bit keys | ADR 5 gives the bit-based mapping; the slot count is a choice |
| UNCHECKED without a cold path | Set on every record | ADR 7: never report unknown as passed |
| Ticks | Once a second, stop at the scenario end | A tail of ticks would report every series as missing |
| Series order in a tick | First appearance | Deterministic and easy to port |
| Verdict time for a delayed sample | Arrival | ADR 12 |

## 14. Not yet specified (later stages)

- The Lean model, the Go port and the differential harness (ADRs 3, 4, 9).
- The OTLP mapping of verdicts and the `plausibility-otel` crate (ADR 2).
- The cold path, the topology and cold-path flags (ADRs 8, 10, 14).
- Quantile queries on summary sketches.
- Confidence calibration beyond the fixed table.

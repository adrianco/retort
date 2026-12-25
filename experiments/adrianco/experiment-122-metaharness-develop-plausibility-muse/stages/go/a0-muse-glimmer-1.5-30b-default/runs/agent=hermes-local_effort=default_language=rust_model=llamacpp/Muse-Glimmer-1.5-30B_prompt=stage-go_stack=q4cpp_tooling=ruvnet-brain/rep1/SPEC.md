# Plausibility hot-path specification, version 1

Status: stage 1 (milestones 1 and 2 of TASK.md). This document is the specification for the
verdict format, the hot path and the simulator's scoring. Where the ADRs in `docs/adr` leave a
value open, the choice is made here, and every implementation must apply it identically.
Where this document and the code disagree, the document is the specification and the code is
the bug.

Terms: "the filter" is `plausibility_core::Filter`. "Sample" is one input observation.
"Record" is one output item. "Series" is a stream identified by a 64-bit id.

---

## 1. Scope of this version

In scope: the 16-byte verdict (ADR 2); the seven hot-path checks, hazards 1, 3, 4 (bounds
part), 5, 6, 7 and 8 (DESIGN.md "Hazard coverage"); the four-rung spike ladder (ADR 6);
bounded state and the cold-path fallback (ADR 7); integer arithmetic (ADR 5); template
clusters (ADR 20); threshold tables (ADR 8, the table half); and the JSON Lines input and
output (ADR 4).

Not in this version: the cold path and every ruVector dependency (ADR 10), so hazards 2, 9 and
10 and the redundancy half of hazard 4 are never flagged by the hot path. The Go port (ADR 3),
the FFI crate, the Lean model (ADR 9) and milestone 4 items are later stages.

Where the cold path has published nothing, or its result has expired, the hot path marks
records `UNCHECKED` (sections 5.3 and 6.11). This is the required behaviour, not a degraded mode.

---

## 2. Arithmetic and time

- Times are signed 64-bit integers in nanoseconds (`i64`). Sequence numbers are `u64`. Counts
  are `u32` or `u64`, saturating.
- All time arithmetic saturates. Lag is `max(0, arrival - event)`.
- EWMAs use a right shift of 3 (`x += (sample - x) >> 3`), so floor division, on `i64`.
- Values are IEEE binary64. The only value operations are the subtraction in the step check
  and the `sum` of a summary, both in arrival order. No transcendental functions are used.
- Non-finite values (NaN, +Inf, -Inf) never become the previous value and never enter a
  sum, min, max or sketch.

## 3. Verdict format

### 3.1 Layout (ADR 2)

A 16-byte little-endian record:

| Offset | Size | Field              | Meaning |
|-------:|-----:|--------------------|---------|
| 0      | 1    | `confidence`       | 255 minus the penalties of the flags, saturating at 0 |
| 1      | 1    | `action`           | see 3.4 |
| 2      | 2    | `flags`            | see 3.2 |
| 4      | 4    | `suppressed`       | samples this record stands for beyond itself (saturates at u32::MAX) |
| 8      | 4    | `lag_ms`           | maximum event-to-arrival lag of the samples represented, floor milliseconds |
| 12     | 1    | `format_version`   | 1 |
| 13     | 1    | `rung`             | ladder rung the record was emitted at, 0 to 3 |
| 14     | 2    | `threshold_version`| version of the table in force for the record's first sample (see 5.4) |

`repr(C)` gives no padding, so the struct is 16 bytes; `Verdict::to_bytes` writes the layout.

### 3.2 Flag bits (format version 1)

| Bit | Mask   | Flag | Hazard | Raised by |
|----:|-------:|------|-------:|-----------|
| 0   | 0x0001 | `MISSING`      | 1  | staleness (section 6.9) |
| 1   | 0x0002 | `ZEROED`       | 2  | cold path only |
| 2   | 0x0004 | `OVERFLOW`     | 3  | type range, counter reset (section 6.4) |
| 3   | 0x0008 | `CORRUPT`      | 4  | non-finite, physical bounds, step (section 6.4) |
| 4   | 0x0010 | `OUT_OF_ORDER` | 5  | sequence or event time (section 6.5) |
| 5   | 0x0020 | `TOO_RAPID`    | 6  | series or global window budget (section 6.10) |
| 6   | 0x0040 | `INFREQUENT`   | 7  | interval (section 6.6) |
| 7   | 0x0080 | `DELAYED`      | 8  | lag (section 6.7) |
| 8   | 0x0100 | `COORDINATION` | 9  | cold path only |
| 9   | 0x0200 | `DEGRADATION`  | 10 | cold path only |
| 10  | 0x0400 | `UNCHECKED`    | -  | set when cold results are not valid (section 6.11) |
| 11  | 0x0800 | `SUMMARISED`   | -  | set when `suppressed > 0` |
| 12-15 | 0xF000 | reserved     | -  | MUST be zero in version 1 |

Bits 0 to 9 are the hazard mask. Hazards 2, 9 and 10 are cold-path hazards: the hot path never
sets them, but a cold result that is valid for a sample is OR-ed in (section 5.3).

### 3.3 Confidence

`confidence = 255` minus the penalties of the set flags, saturating at 0. Penalties (fixed in
version 1; ADR 2 says calibration changes the table, not the format):

| Flag | Penalty | | Flag | Penalty |
|------|--------:|-|------|--------:|
| MISSING | 255 | | INFREQUENT | 60 |
| ZEROED | 150 | | DELAYED | 80 |
| OVERFLOW | 150 | | COORDINATION | 100 |
| CORRUPT | 150 | | DEGRADATION | 100 |
| OUT_OF_ORDER | 60 | | UNCHECKED | 32 |
| TOO_RAPID | 40 | | SUMMARISED | 0 |

A record with no flags has confidence 255. A missing record has confidence 0.

### 3.4 Actions

| Code | Name | Used for |
|-----:|------|----------|
| 0 | `PASS` | a rung-0 sample with no flags |
| 1 | `ANNOTATE` | a rung-0 sample with flags; every missing record; every over-cap pass-through |
| 2 | `DEDUP` | a run (rung 1) |
| 3 | `SUMMARISE` | a summary (rung 2) |
| 4 | `SAMPLE` | a kept sample (rung 3) and a dropped record |

---

## 4. Parameters and per-series configuration

### 4.1 Table parameters (defaults)

| Parameter | Default | Meaning |
|-----------|--------:|---------|
| `window_ns` | 1 000 000 000 | arrival window for counting (ADR 6) |
| `global_budget` | 1000 | arrivals per window across all series before `TOO_RAPID` everywhere |
| `sample_keep` | 8 | rung 3 keeps one sample in this many |
| `missing_factor` | 6 | staleness deadline is `last arrival + 6 x expected interval` |
| `infrequent_factor` | 3 | an interval above 3 x expected interval is `INFREQUENT` |
| `delayed_factor` | 2 | a lag above 2 x lag baseline is `DELAYED` (also needs the margin) |
| `lag_margin_ns` | 200 000 000 | absolute margin for `DELAYED` |
| `warmup` | 4 | in-order samples before interval and lag checks run |
| `infreq_relearn` | 4 | consecutive `INFREQUENT` intervals after which the interval baseline relearns |

### 4.2 Per-series configuration (defaults)

| Field | Default | Meaning |
|-------|--------:|---------|
| `expected_interval_ns` | 1 000 000 000 | declared interval; seeds the interval baseline |
| `lo`, `hi` | -Inf, +Inf | physical bounds; a finite value outside is `CORRUPT` |
| `type_min`, `type_max` | -Inf, +Inf | type range; a finite value outside is `OVERFLOW` |
| `monotonic` | false | a counter: a finite value below the previous one is `OVERFLOW` |
| `max_step` | +Inf | a finite step `|value - previous|` above this is `CORRUPT` |
| `budget` | 20 | arrivals per window before the series is `TOO_RAPID` and climbs the ladder |

Validation (a table that fails it is not built): `window_ns > 0`; `expected_interval_ns > 0`;
`global_budget`, `sample_keep`, `infreq_relearn` and `budget` `>= 1`;
`missing_factor`, `infrequent_factor`, `delayed_factor >= 1`; `lag_margin_ns >= 0`; `lo <= hi`
and `type_min <= type_max`, none NaN; `max_step >= 0` or +Inf; cold flag bits within 0 to 9;
every class member refers to a defined class; cluster ids are `u32`.

---

## 5. Threshold tables (ADR 8, ADR 20)

### 5.1 Contents

A table holds: a version (`u16`); the parameters; the default configuration; classes (id to
configuration); class membership (series to class); per-series configurations; cluster
membership (series to cluster id, ADR 20); the cold validity deadline `cold_valid_until_ns`
(or none); and per-series cold flag bits.

### 5.2 Configuration resolution

For an effective series `e`: its per-series entry if present, else its class if it has one, else
the default. A per-series entry replaces the whole configuration; it is not merged.

### 5.3 Cold results

`cold_valid_until_ns = T` means the cold path's results are valid for samples with arrival
`<= T`. For those samples the series' cold flag bits are OR-ed into the sample's flags. With no
deadline, or past it, every sample gets `UNCHECKED` and no cold bits.

### 5.4 Installation

Installing a table is O(1). It affects samples that arrive after the install. Existing state,
held runs and summaries are unchanged. A held run or summary keeps the `threshold_version` of
its first sample; a kept sample keeps the version of its own sample.

### 5.5 Clusters (ADR 20)

- `rep(s)`: the smallest series id mapped to the same cluster as `s`. An unmapped series is its
  own representative. `rep` of a representative is itself.
- The effective id is `e = rep(received id)`. Configuration, state, checks, ladder and records
  all use `e`. Records carry `e`.
- Lazy retire: if `e != received id` and the received id still has state, that state is retired
  (section 6.12) before the sample is processed. No `MISSING` is emitted for it.
- Without clusters the map is empty and `rep` is the identity, with one hash probe free of
  cost.

---

## 6. The hot path

### 6.1 Observe order (per sample)

1. Compute `e = rep(sample.series)`.
2. Staleness for `e`: if its deadline is before the sample's arrival, emit `MISSING` for `e`
   (section 6.9).
3. If `e != sample.series` and the received id has state, retire the received id.
4. Find or create the state for `e`. If the series cap is reached, the sample passes through
   (section 6.13).
5. Judge the sample (sections 6.4 to 6.8) and update in-order state.
6. Arm the staleness deadline and update the deadline heap (in-order samples).
7. Advance the arrival window, apply the rung rules and emit (sections 6.10 and 7).

Every check runs on every sample, whatever the rung. The rung only decides how the judgements
are reported. So each raised flag reaches an output record.

### 6.2 In-order state

Per series: `seen` (in-order samples accepted); `last_arrival`, `last_event`, `last_seq`; the
previous finite value and whether there is one (`prev`, `prev_valid`); the interval baseline `E`
(expected interval, ns, at least 1); the lag baseline `B`; the consecutive `INFREQUENT` count;
the deadline; the arrival window and its count; the rung; the held run or summary; the dropped
accumulator; and the rung-3 sample counter.

A sample is **in order** if it is the first accepted (`seen == 0`), or if `seq > last_seq` and
`event >= last_event`. An out-of-order sample does not change the in-order state (only the
window count, the global count and the ladder).

### 6.3 Initial state

A new series starts with `E = expected_interval_ns`, `B = 0`, `seen = 0` and no deadline. Its
first sample sets `B` to its lag.

### 6.4 Hazards 4 (bounds) and 3 (type): value checks

For every sample, with `finite = value` is finite:

- `CORRUPT` if `!finite`, or `value < lo`, or `value > hi`, or (`prev_valid` and `finite` and
  `|value - prev| > max_step`).
- `OVERFLOW` if `finite` and (`value < type_min`, or `value > type_max`, or (`monotonic` and
  `prev_valid` and `value < prev`)).

A non-finite value is corrupt, never overflow. Both checks use the previous in-order value.

### 6.5 Hazard 5: out of order

`OUT_OF_ORDER` if the sample is not in order (section 6.2). An out-of-order sample skips
6.6 to 6.8 and does not change in-order state.

### 6.6 Hazard 7: interval (in-order, after the first)

Let `interval = arrival - last_arrival` and `E' = max(E, 1)`. Let `warm = seen >= warmup`.
Let `span = missing_factor x E'`.

- `late = warm and interval > infrequent_factor x E' and interval <= span`.
- `silent = interval > span`.
- If `late`: set `INFREQUENT`; increase the streak; if the streak reaches `infreq_relearn`,
  set `E = max(interval, 1)` and reset the streak. (A persistent slowdown is accepted.)
- Otherwise: reset the streak; and if `!silent` and `interval >= declared / 2`, update
  `E = max(1, E + ((interval - E) >> 3))`.

A gap past the deadline has already been reported as missing, so it must not move the baseline.
Intervals shorter than half the declared interval are bursts (hazard 6). They must not pull the
baseline down, or every normal interval would read as silent and the baseline could never
recover. A regression test covers this.

### 6.7 Hazard 8: lag (in-order)

`lag = max(0, arrival - event)`. `DELAYED` if `seen >= warmup` and `lag > delayed_factor x B`
and `lag - B > lag_margin_ns`. Then `B = lag` if `seen == 0`, otherwise
`B += (lag - B) >> 3`. The baseline follows a slow ramp, so a drift is not a delay.

### 6.8 State commit (in-order)

`seen += 1`; `last_arrival`, `last_event`, `last_seq` take the sample's values;
`prev = value` if finite, and `prev_valid = finite`; `deadline = arrival + missing_factor x E'`.

### 6.9 Hazard 1: missing (staleness)

A series is armed when it has a deadline. `MISSING` fires for a series when its deadline is
before the current time: at `tick(now)` for `deadline < now`, and inside `observe` for
`deadline < arrival` (step 2 of 6.1). Firing order is by `(deadline, series id)`. A fired series
is disarmed until its next in-order sample. A missing record:

- is emitted after the series' held run, summary and dropped accumulator are flushed;
- has `count = 1`, value NaN, `first_arrival = last_arrival = deadline`, the last event and seq
  of the series, `flags = MISSING`, confidence 0, action `ANNOTATE`, `rung` = the current rung.

### 6.10 Hazard 6: too rapid

Windows are arrival windows: `w = floor(arrival / window_ns)`. Each series counts arrivals in
its window (saturating). A series' window rolls when `w` changes.

The global counter counts every sample that is not passed by the cap (section 6.13), in its own
window. `global_over` is true when
the global count exceeds `global_budget`.

`TOO_RAPID` is set on a sample when its series' count exceeds the series budget, or when
`global_over` is true.

### 6.11 Cold-path bits

If the table's cold result is valid at the sample's arrival (section 5.3), the series' cold bits
are OR-ed in. Otherwise `UNCHECKED` is set.

### 6.12 Retire

Retiring a series flushes its held run or summary and its dropped accumulator, removes its
state and disarms it. No missing record is emitted. Retire happens for an explicit `retire`
input and for the lazy case in 6.1 step 3.

### 6.13 Cap

If the series table already holds `max_series` series, a new series is passed through: one
sample record with `UNCHECKED`, `count = 1`, action `ANNOTATE`, rung 0, and the counter
`over_cap` is incremented. No state is created.

---

## 7. The spike ladder (ADR 6)

### 7.1 Rung targets and movement

`target(count) = 0` if `count <= budget`, `1` if `count <= 4 x budget`, `2` if
`count <= 16 x budget`, otherwise `3`, where `count` is the series' arrival count in the
current window.

- **Within a window** the rung only rises: `rung = max(rung, target)`.
- **At a window roll** (the first sample of a new window): `rung = max(target, rung - 1)`. The
  rung falls by at most one per window.

### 7.2 Emission by rung

Before emitting, a held record is flushed when the rung or the window makes it incompatible,
as described below.

- **Rung 0 (pass).** Flush any held run, summary and dropped accumulator. Emit the sample as a
  `sample` record: `count = 1`, `suppressed = 0`, action `ANNOTATE` if any flag is set, else
  `PASS`.
- **Rung 1 (dedup).** Flush the dropped accumulator. If a held run exists whose value is
  bit-identical to this sample's value, merge the sample into it. Otherwise flush the held
  record and start a run with this sample.
- **Rung 2 (summarise).** Flush the dropped accumulator. If a held summary exists, merge the
  sample into it. Otherwise flush the held record and start a summary.
- **Rung 3 (sample).** Flush any held run or summary. Let `k` be this series' count of rung-3
  samples so far (from 0). The sample is kept if `k` is a multiple of `sample_keep`:
  - a kept sample is emitted as a `sample` record with `count = 1 + dropped`, `suppressed =
    dropped`, the dropped accumulator's flags, first fields and maximum lag merged in, action
    `SAMPLE`, and rung 3; the dropped accumulator is cleared;
  - a dropped sample is added to the dropped accumulator (its count, flags, lag maximum and last
    fields; its first fields are kept from the first dropped sample).

Flush rules: a held run or summary is flushed when the window rolls, when the rung moves to
0, when it becomes incompatible at rung 1 or 2, when the rung moves to 3, on a missing record, on
retire and on `flush`. The dropped accumulator is flushed as a `dropped` record when the window
rolls, when the rung moves to 0, 1 or 2, on a missing record, on retire and on `flush`.

### 7.3 Record content

Every record's flags are the OR of its samples' flags, with `SUMMARISED` added when
`suppressed > 0`. Its confidence follows from those flags (section 3.3). Its lag is the maximum
of its samples' lags. Its `rung` is the rung it was emitted at (3 for a kept sample and a dropped
record; 0 for a sample passed by the cap).

---

## 8. Output records

### 8.1 Kinds

| Kind | `count` | `suppressed` | Meaning |
|------|--------:|-------------:|---------|
| `sample` | 1 + dropped before it | `count - 1` | one sample (rung 0), or a kept sample at rung 3 |
| `run` | samples in the run | `count - 1` | identical consecutive values at rung 1 |
| `summary` | samples in the window | `count - 1` | exact count, sum, min, max and a sketch at rung 2 |
| `dropped` | dropped samples | `count` | samples the sampling rung dropped that no kept record reported |
| `missing` | 1 | 0 | a silent series at its deadline |

**Accounting.** Over all records other than `missing`, the sum of `count` equals the number of
samples passed to the filter, including those passed by the cap. A `missing` record is not a
sample. After `flush` no samples are held.

### 8.2 Fields

Every record has the same fields (`value`, `sum`, `min` and `max` are NaN or 0 where stated):

- `series`: the effective series id (`e`).
- `first_seq`, `last_seq`, `first_event_ns`, `last_event_ns`, `first_arrival_ns`,
  `last_arrival_ns`: the span of the samples represented. For `missing`, the arrival fields are
  the deadline and the event fields are the last event of the series.
- `value`: the last value. NaN for `missing` and `dropped`.
- `sum`, `min`, `max`: over the finite values the record carries. A `run` and a `summary` cover
  every sample they stand for. A kept `sample` at rung 3 covers only its own value (dropped values
  are not carried). `dropped` and `missing` have sum 0 and NaN min and max.
- `sketch`: a summary's sketch (section 8.3). Empty for other kinds.
- The verdict fields of section 3.1.

### 8.3 Sketch (ADR 5, DESIGN.md)

Buckets are chosen from the float's bits: sign, the 11 exponent bits and the top 4 mantissa bits,
16 buckets per octave. The midpoint is within 3.2% of any value in its bucket. The sketch holds at
most 16 buckets. When a new bucket is needed and the sketch is full, the two lowest-keyed buckets
are merged (counts stay exact). Zero and subnormals share a bucket per sign.

### 8.4 Ordering

Records are emitted in the order their events happen. `tick` emits missing records in
`(deadline, series id)` order. `flush` emits held records in ascending series-id order.

---

## 9. Input stream (ADR 4, JSON Lines)

One JSON object per line. Blank lines and lines starting with `#` are skipped.

| `type` | Fields | Meaning |
|--------|--------|---------|
| `table` | see below | installs a threshold table |
| `sample` | `series`, `seq`, `event_ns`, `arrival_ns`, `value` | one sample |
| `tick` | `now_ns` | advance stream time (sections 6.9) |
| `retire` | `series` | explicit retire (section 6.12) |
| `flush` | none | emit every held record; state is kept |

Integers above 2^53 are written as decimal strings; readers accept numbers and strings.
Floats are written in the shortest round-trip form. NaN, +Inf and -Inf are written as the
strings `"NaN"`, `"+Inf"`, `"-Inf"`.

A `table` line has `version`, optional `params`, `default`, `classes` (object keyed by decimal
class id), `members` (series to class), `series` (series to configuration), `clusters` (series to
`u32` cluster id, out of range is an error), and `cold` (`valid_until_ns`, `null` for none, and
`flags` keyed by series). Missing configuration fields take the built-in defaults of section 4.

Output lines are JSON objects with the keys of section 8.2, written with keys in sorted order.

---

## 10. The simulator (ADR 12)

### 10.1 Model

Three zones `a`, `b`, `c` each carry six signals, sampled once per second:
`up.load_rps`, `svc.throughput_rps`, `svc.requests_total` (a 32-bit cumulative counter),
`svc.latency_ms`, `down.throughput_rps` and `canary.value`. Series ids are `(zone + 1) x 100 +
signal index`, so zone a's throughput is 101 and its counter is 102. The subject of most
injections is 101.

The truth is computed once per scenario from the seed. Load follows an integer triangle wave
(period 600 s, amplitude 60) around 100 rps per zone, scaled 1.0, 0.9 and 1.1. The PRNG is
SplitMix64 seeding xoshiro256** (`prng.rs`). Noise is uniform: load +-3, throughput +-0.5 on top
of 0.98 x load, latency 40 +-5, downstream 0.9 x throughput +-0.5. The canary is always 42.0.
The counter is `1e9` plus the running sum of rounded throughput.

No transcendental functions are used, so every platform computes the same bits.

### 10.2 Emission

A discrete-event queue (`des.rs`) orders events by `(time, schedule order)`. Each signal emits
at each whole second. The emitted value and time are the truth with the injections of section 10.3
applied. Each sample's lag is 45 ms plus uniform noise of +-5 ms, plus any extra lag. Arrival is
`max(event + lag, previous arrival of the series + 1 ns)`, so a series never reorders. Sequence
numbers count samples the series emits.

The stream is the arrivals sorted by `(arrival, series, seq)`. A `tick` is written at each whole
second, before the first sample that arrives at or after it. Ticks run to the end of the
scenario, and then `flush` is written. The stream starts with the model's table.

### 10.3 Injections

Each injection applies to one signal over `[start, end)`. The 10 hazards:

| Hazard | Parameters |
|--------|------------|
| 1 `missing` | nothing is emitted for the signal in the interval |
| 2 `zeroed` | value 0 in the interval |
| 3 `overflow` | counter only. Offset `2^32 - counter(start) - 5`; the emitted value is `(counter + offset) mod 2^32` in the interval; 20 s after the start the value is negated for that one sample |
| 4 `corrupt` | value 1e12 at the first sample of the interval only |
| 5 `out_of_order` | at the first sample of the interval: sequence `- 2` and event time `- 2 s`; arrival unchanged |
| 6 `too_rapid` | 40 extra samples a second, at event `t + j x 20 ms` for `j = 1..40`, value truth +-0.5 |
| 7 `infrequent` | only every 4th second of the interval is emitted |
| 8 `delayed` | extra lag ramps up to 2.955 s over the first 10 s, holds, and ramps down over the last 10 s |
| 9 `coordination` | value x60 (per minute) in the interval |
| 10 `degradation` | extra lag `(t - start) / 500` ns in the interval (2 ms a second) |

### 10.4 Ground truth

One JSON line per injection: `scenario`, `hazard`, `hazard_number`, `signal`, `series`,
`start_ns`, `end_ns`, `grace_ns` (3 s, which is 3 times the largest expected interval, 1 s),
`flag` (the hazard's flag bit), `hot_checkable`, `expect_detect` (defaults to `hot_checkable`;
a scenario file may override it), and `derived` (always false in this version).

Hot-checkable hazards: 1, 3, 4, 5, 6, 7, 8. Cold-path hazards: 2, 9, 10.

---

## 11. Scoring (ADR 12, "Scoring")

- A record's span is `[first_arrival, last_arrival]`; for `missing` it is the deadline.
- An injection is **detected** if a record of its series overlaps `[start, end + grace]` and
  carries its flag. **Time to detect** is the first matching record's span start minus `start`,
  floored at 0.
- The **unchecked share** of an injection is the fraction of its overlapping records with
  `UNCHECKED`.
- An outcome **passes** when `detected == expect_detect`.
- The **false-positive rate** is the number of samples with any hazard flag (bits 0 to 9),
  over all samples, for samples whose first arrival is outside every active window of their
  series. Active windows are `[start, end + grace]` per injection. A `missing` record counts as one
  sample. Samples on series with no injection always count.

The clean scenario must produce a false-positive rate of 0 (its test asserts this).

---

## 12. The golden corpus (ADR 4)

For each scenario in `scenarios/`, the corpus records the SHA-256 of the scenario file, the
generated input stream, the ground truth and the reference core's output, with record counts. The
manifest is `corpus/manifest.tsv`, checked in. The files are written by `corpus update` into
`corpus/<scenario>/`, which is git-ignored because it is about 90 MB.

`corpus verify` regenerates every scenario in memory and fails if the scenario file, the stream,
the truth or the reference output differs from the manifest. The simulator's test runs the same
check, so it works from a clean checkout. A change in behaviour must be explained by a change to
this document, the simulator or a scenario, and then the manifest is updated in the same change.

The reference output is produced by `plausibility-core`. Until the Lean model exists (ADR 9),
the reference core is the arbiter of the corpus; a later Go port must reproduce `expected.jsonl`
exactly, field by field, with f64 compared by bit pattern (ADR 4).

---

## 13. Verification in this version

- Unit tests: the verdict layout and penalties, sketch accuracy, table validation and cluster
  representatives, the PRNG and event queue, the hazard names.
- Behaviour tests (`crates/plausibility-core/tests/hot_path.rs`): one group per check, the
  ladder shape and its one-rung-per-window decay, dedup, summary exactness, sampling tails,
  cluster sharing and retire, the cap, cold validity, determinism, table swaps and extreme inputs.
  A regression test covers the burst bug fixed during this stage (section 6.6).
- Property tests (`tests/properties.rs`): 400 random streams with table installs, ticks,
  retires, sequence regressions, cluster membership and a series cap. They check accounting, the
  flag and confidence rules, suppression visibility and determinism.
- Zero-allocation test (`tests/no_alloc.rs`): steady-state `observe` makes no allocations, with
  rung transitions.
- Benchmark (`benches/observe.rs`): per-sample latency, reported in the README.
- Simulator tests: every scenario meets its expectation; the clean run has no false positives;
  the generator is deterministic; ground truth matches the scenario; bad scenarios are rejected;
  the corpus matches its manifest.

Kani is not used (TASK.md). ADR 9's Lean proofs, loom and differential tests against another
implementation are later stages.

---

## 14. Open items for later stages

- The Lean model and its proofs (ADR 9), and the Go port (ADR 3).
- Cold-path hazards 2, 9 and 10, and the redundancy half of hazard 4 (ADR 10, 14, 19).
- The penalty table and thresholds above are chosen for version 1 and are not calibrated.
- The interval check compares against the series' own declared interval, not against the rate
  at which the value changes (DESIGN.md hazard 7). Version 1 does not model value change.
- A dropped sample's values are not in the sum of a kept sample (section 8.2).
- The sketch merges its two lowest buckets when full, so low quantiles lose resolution first.
- Series cap, global window and budgets are per process. Multi-instance routing is ADR 21's
  concern.

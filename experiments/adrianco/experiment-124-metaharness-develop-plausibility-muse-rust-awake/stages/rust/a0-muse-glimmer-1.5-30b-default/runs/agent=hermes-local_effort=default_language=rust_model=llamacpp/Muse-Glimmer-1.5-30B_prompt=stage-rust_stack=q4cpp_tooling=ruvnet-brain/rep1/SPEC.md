# Plausibility hot-path specification (v1)

Status: stage 1 / milestone 1-2. This document fixes every detail the design
documents (`docs/PRFAQ.md`, `docs/DESIGN.md`, `docs/adr/*`) leave open, so that
the Rust reference (`crates/plausibility-core`) and later ports (Go, Lean)
produce identical verdicts. Where an ADR and `DESIGN.md` differ, the ADR wins.
The hot path has **no dependencies** and no I/O: `observe(sample) -> verdict(s)`,
integer arithmetic only (ADR 0005). Sample values are IEEE binary64 but are
only compared, classified, bit-compared, and (for summaries) added once.

## 1. Verdict wire format (ADR 0002)

16-byte little-endian record:

| Offset | Field | Type | Meaning |
|---|---|---|---|
| 0 | confidence | u8 | 255 - sum of flag penalties (see 2), saturating at 0 |
| 1 | action | u8 | 0 pass, 1 annotate, 2 dedup, 3 summarise, 4 sample |
| 2 | flags | u16 | One bit per hazard plus UNCHECKED and SUMMARISED |
| 4 | suppressed | u32 | Samples this record stands for, beyond itself |
| 8 | lag_ms | u32 | Event-to-arrival delay in whole milliseconds |
| 12 | format_version | u8 | 1 |
| 13 | rung | u8 | Spike-ladder rung of the series at emission (0-3) |
| 14 | threshold_version | u16 | Version of the threshold table in force |

Flag bits (fixed; bits 12-15 reserved, MUST be zero in version 1):

| Bit | Value | Name | Path |
|---|---|---|---|
| 0 | 1 | MISSING | hot (staleness deadline) |
| 1 | 2 | ZEROED | cold only (`cold_flags`) |
| 2 | 4 | OVERFLOW | hot (counter decrease) |
| 3 | 8 | CORRUPT | hot (non-finite, out of bounds, step) |
| 4 | 16 | OUT_OF_ORDER | hot (sequence / event time) |
| 5 | 32 | TOO_RAPID | hot (window or global budget) |
| 6 | 64 | INFREQUENT | hot (interval too long) |
| 7 | 128 | DELAYED | hot (lag above baseline) |
| 8 | 256 | COORDINATION | cold only (`cold_flags`) |
| 9 | 512 | DEGRADATION | cold only (`cold_flags`) |
| 10 | 1024 | UNCHECKED | fail-open (ADR 0007) |
| 11 | 2048 | SUMMARISED | run/summary record stands for >1 sample |

Penalty table (confidence = 255 - sum, saturating at 0):
MISSING 40, ZEROED 35, OVERFLOW 35, CORRUPT 30, OUT_OF_ORDER 25,
TOO_RAPID 20, INFREQUENT 25, DELAYED 20, COORDINATION 30, DEGRADATION 35,
UNCHECKED 0, SUMMARISED 0. A clean sample has confidence 255.

Action rule: rung 0 emits `annotate` iff any hazard bit 0-9 is set, else
`pass` (a lone UNCHECKED is still `pass`). Rungs 1-3 emit `dedup`,
`summarise`, `sample` respectively, regardless of flags.

## 2. Input and output JSON Lines (ADR 0004)

One JSON object per line. Series ids are always decimal **strings** (may
exceed 2^53). Values are JSON numbers, or the strings `"NaN"`, `"+Inf"`,
`"-Inf"`. Number parsing must round to the nearest binary64.

Input lines:

- Sample: `{"type":"sample","series":"<dec>","event_ns":i64,
  "arrival_ns":i64,"seq":u64|null,"value":number|"NaN"|"+Inf"|"-Inf",
  "version":u32|null}`. `version` is carried but ignored by the hot path
  (coordination is a cold-path check).
- Tick: `{"type":"tick","now_ns":i64}` - drives staleness and pending
  run/summary flushing.
- Publish: `{"type":"publish","table":{...}}` - swaps the threshold table
  without clearing series state.

Output records (`expected.jsonl`), one per line, fields in this order:
`series`, `event_ns`, `arrival_ns`, `action` (string), `confidence`, `flags`,
`suppressed`, `lag_ms`, `rung`, `threshold_version`, plus exactly one of:

- `"value"` - sample and dedup records (dedup also has `"run"`); missing
  records use `"value":null`.
- `"run":{"count":u32,"first_event_ns":i64,"last_event_ns":i64}` - dedup.
- `"summary":{"count":u32,"sum":number,"min":number,"max":number,
  "last":number,"sketch":[u32;2048]}` - summarise only, no `"value"`.

Finite f64 values serialize with Rust's shortest round-trip `Display`
(e.g. `99`, not `99.0`); NaN/Infinity serialize as strings.

## 3. Threshold table

```json
{"version":u16,"cold_enabled":bool,"defaults":{Config},
 "per_series":[{"series":"<dec>","config":{Config}},...],
 "clusters":{"<dec series>":u32 cluster_id,...}}
```

Config resolution for a series: its `per_series` entry, else `defaults`.
All Config fields are optional in JSON. Defaults:

| Field | Default | Meaning |
|---|---|---|
| min_value, max_value | -inf, +inf (null = unbounded) | Range bound; violation = CORRUPT |
| is_counter | false | Counter decrease = OVERFLOW |
| max_step | +inf (null) | \|value - last\| > max_step = CORRUPT |
| expected_interval_ns | 1_000_000_000 | Nominal sample interval |
| infrequent_factor | 3 | interval > factor * expected = INFREQUENT |
| lag_min_ms | 200 | DELAYED requires lag above this absolute floor |
| lag_tolerance_ms | 100 | DELAYED requires lag > EWMA + tolerance |
| lag_ewma_shift | 3 | EWMA: `ewma += (lag - ewma) >> shift` (floor division) |
| window_ns | 1_000_000_000 | Spike-ladder window length |
| budget | 10 | Arrivals per window for rung 0 (0 treated as 1) |
| global_budget | 10_000 | Global arrivals per window; excess = TOO_RAPID |
| sample_keep | 4 | Keep 1 in `sample_keep` at rung 3 |
| staleness_factor | 3 | Deadline = last_arrival + factor * expected_interval |
| cold_flags | 0 | Cold-path flag bits, masked to 0..=9 |
| cold_valid_until_ns | 0 | 0 = no expiry |

`cold_flags` apply only when the table's `cold_enabled` is true. When
`cold_enabled` and the series has no per-series entry, or its entry is
expired (`cold_valid_until_ns != 0 && arrival_ns > cold_valid_until_ns`),
the record carries UNCHECKED (ADR 0007) instead of cold flags.

## 4. The seven hot-path checks

All state is per series: last event/arrival time, last sequence, last value,
lag EWMA, staleness deadline, window count, rung, pending run/summary.
State lives in a fixed-capacity open-addressing table (`max_series`, set at
construction). Beyond the cap, new series pass through with UNCHECKED and
no state (ADR 0007); a counter records them. Malformed input lines are
errors, never panics.

Processing order for each sample (ADR 0020):

1. **Staleness.** Every series whose deadline (`last_arrival +
   staleness_factor * expected_interval_ns`) is <= the sample's arrival
   (or `tick` time) and which has not already reported, emits one missing
   record: `event_ns` = deadline, `arrival_ns` = current time,
   action `annotate`, flags MISSING (+ applicable cold flags), suppressed 0,
   lag 0, value null. It is not re-reported until a new sample arrives.
2. **Cluster retire** (section 6).
3. **Cap check** (above).
4. **Checks**, against the previous sample of the same (effective) series:
   - non-finite value, or value < min_value / > max_value -> CORRUPT
   - `is_counter` and value < last_value -> OVERFLOW
   - both finite and |value - last_value| > max_step -> CORRUPT
   - seq present in both and seq <= last_seq -> OUT_OF_ORDER
   - event_ns < last_event_ns -> OUT_OF_ORDER
   - interval (event_ns - last_event_ns) > 0 and > infrequent_factor *
     expected_interval_ns -> INFREQUENT (interval <= 0 is out-of-order
     only, never also infrequent)
   - lag_ms = max(0, (arrival_ns - event_ns) / 1_000_000); if an EWMA
     exists and lag_ms > lag_min_ms and lag_ms > lag_ewma + lag_tolerance_ms
     -> DELAYED. The EWMA then updates on every sample (first sample sets
     it), using power-of-two shift with floor division.
5. **Spike ladder** (section 5), which may instead defer output into a
   pending run/summary or drop the sample under sampling.
6. Update last_* state (always, even for dropped rung-3 samples).

`tick` fires staleness as in step 1, then flushes pending runs/summaries
whose window has ended. `flush` emits all pending runs/summaries
(slot-index order). `retire(series)` flushes that series' pending records
and clears its state, using the raw id (no representative lookup).

## 5. Spike ladder (ADR 0006)

Each series counts arrivals in fixed windows of `window_ns` (arrival time).
Rung target from the current window count: <= budget -> 0 (pass);
<= 4*budget -> 1 (dedup); <= 16*budget -> 2 (summarise); else 3 (sample).
Escalation is immediate within a window. De-escalation happens only at a
window roll, at most one rung, based on the count of the window just ended.
A global window count above `global_budget` sets TOO_RAPID on every sample
in that window (per-series rung > 0 also sets TOO_RAPID).

- Rung 1 (dedup): consecutive samples with bit-identical values collapse
  into one run record (value, count, first/last event time, OR-ed flags,
  max lag). Suppressed = count - 1, flag SUMMARISED. Flushed on value
  change, window roll, tick after window end, flush, or retire.
- Rung 2 (summarise): one record per window with count, sum (single IEEE
  addition per sample, no fusion), min, max, last (finite values only for
  sum/min/max/last), and a 2048-bucket sketch indexed from the float's
  exponent and top 3 mantissa bits: NaN -> 2, Inf -> 3, zero -> 0,
  negative -> 1, else `((exp * 8) + top3) % 2048`. Suppressed = count - 1,
  flag SUMMARISED, flags OR-ed.
- Rung 3 (sample): keep every `sample_keep`-th arrival by a per-series
  counter; the next kept record reports `suppressed` = number dropped since
  the last kept record. Dropped samples emit nothing but still update
  last_* state. Suppression is therefore always visible (ADR 0006).

## 6. Template clusters (ADR 0020)

For a series `s` mapped in the table's `clusters` to cluster `c`,
`rep(s)` is the **smallest series id** mapped to `c` in the table in force;
an unmapped series is its own representative. The series-to-representative
map is precomputed (sorted) at publish time, so lookup is one binary
search, allocation-free. After staleness, the sample is processed in every
respect as a sample of `e = rep(s)`: configuration, state, checks, ladder,
cold flags, cap check. Records carry `e` (including the echoed sample
record). If `e != s` and the received id still holds state, that state is
retired exactly as an explicit retire (pending records flushed, no
MISSING), after the staleness records and before the sample's own record.
Cluster keys in JSON are decimal series-id strings, values u32 integers;
an out-of-range value is malformed input.

## 7. Simulator and scoring (ADR 0012)

`plausibility-sim` is a deterministic discrete-event generator (integer
nanosecond time; SplitMix64 seeding -> xoshiro256**; no `rand` crate).
Model system: customer/API/fraud/payment components in zones a, b, c,
8 series (7 throughput/latency gauges plus one counter), 1 sample/s,
diurnal-free steady load with integer-hash noise, 20 ms base lag,
120 s default duration, seed 42. Scenarios live in `corpus/<name>/` with
`input.jsonl`, `truth.jsonl` (ground truth: hazard, flag bit, series,
interval, hot/cold path), and `expected.jsonl` (the core's output on the
input). `corpus/manifest.json`/`manifest.csv` pin SHA-256 hashes and
record counts; `plausibility-sim verify` regenerates everything and fails
on any hash or count change, then scores it.

Scenarios (all injections on `api.throughput{a}`, 30-70 s, unless noted):

| Scenario | Hazard | Path | Hot-path expectation |
|---|---|---|---|
| clean | none | - | No flags, false-positive rate 0.0 |
| missing | MISSING | hot | Detected (deadline 3 s) |
| zeroed | ZEROED | cold | No hot flag by design |
| overflow | OVERFLOW (+ CORRUPT at s=31) | hot | Counter decrease, then > max_value |
| corrupt | CORRUPT | hot | Two max_step violations |
| out_of_order | OUT_OF_ORDER | hot | Duplicate event time / sequence |
| too_rapid | TOO_RAPID | hot | 50 samples in 1 window -> rung 2 |
| infrequent | INFREQUENT | hot | 10 s intervals |
| delayed | DELAYED | hot | Lag ramps 20 ms -> 2000 ms |
| coordination | COORDINATION | cold | Version 1 -> 2 only |
| degradation | DEGRADATION | cold | Lag ramps 45 -> 123 ms at 2 ms/s; below lag_min_ms, hot EWMA tracks it - no hot flag by design |

Scoring (ADR 0012): an injection is detected if a record for an affected
series carries the hazard flag between injection start and end + grace,
grace = 3 x largest expected interval among the injection's series
(3 s here). Record time is arrival for sample/dedup/summarise (span
[first, last] event time for dedup runs) and the deadline (event_ns) for
missing records. A record accounts for `1 + suppressed` samples; a missing
record counts as one. False-positive rate = flagged samples on series with
no active injection (including its grace period) / all samples on such
series. Time to detect = first flag - injection start.

## 8. Out of scope for this stage

Go port and Collector processor (milestone 3), FFI crate, Lean model,
visualisation, cold path / ruVector, control and model filters, Kubernetes
packaging (milestones 4+). Hazards 2, 9 and 10 are represented only as
`cold_flags` in the table; the simulator scores them as cold-only.

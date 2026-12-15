# Plausibility hot-path specification, format version 1

This is the normative specification of the verdict format and the hot-path
rules (DESIGN.md, ADRs 2, 5, 6, 7, 8). It records every value the design
documents left open. `plausibility-core` (Rust, reference) and `go/core` (Go
port) implement it exactly; the golden corpus and the differential batch
(`scripts/verify-corpus.sh`) check that they agree. Where this file and the
code disagree, that is a bug in one of them; the Lean model
(`spec/lean`) decides for the parts it covers.

## 1. Arithmetic (ADR 5)

- Times, intervals and lags are `i64` nanoseconds. Counts are `u32`
  (saturating at `u32::MAX`). All `i64` additions, subtractions and
  multiplications on the hot path **saturate** at `i64::MIN`/`i64::MAX`.
- Window index of a time `t`: `floor(t / window_ns)` (Euclidean division;
  `window_ns < 1` is treated as 1).
- EWMA: `ewma(old, x, s) = old + floor((x - old) / 2^s)` (arithmetic right
  shift), saturating.
- Sample values are IEEE binary64. The hot path only compares and classifies
  them, plus exactly two arithmetic operations: `v - last` in the `max_step`
  check and `sum += v` in aggregates, each a single unfused IEEE operation.
- `min`/`max` of an aggregate are updated by `if v < min { min = v }` and
  `if v > max { max = v }` (so a NaN never replaces an ordered value, and
  an aggregate starting with NaN keeps NaN).
- Dedup identity ("same value"): equal bit patterns, **with all NaNs equal**.
  (NaN sign and payload are not representable in the JSON corpus; found by the
  differential test.)

## 2. Verdict wire format (ADR 2)

16 bytes, little-endian:

| Offset | Field | Type | Notes |
| --- | --- | --- | --- |
| 0 | confidence | u8 | §4 |
| 1 | action | u8 | 0 pass, 1 annotate, 2 dedup, 3 summarise, 4 sample |
| 2 | flags | u16 | §3 |
| 4 | suppressed | u32 | samples this record stands for beyond itself (`count - 1`) |
| 8 | lag_ms | u32 | `floor((arrival - event) / 1e6)` of the last sample, 0 if negative, saturating |
| 12 | format_version | u8 | 1 |
| 13 | rung | u8 | 0 pass, 1 dedup, 2 summarise, 3 sample |
| 14 | threshold_version | u16 | version of the configuration/threshold table in force |

A reader rejects a verdict whose reserved flag bits are set, whose format
version is not 1, or whose action/rung is out of range.

OTLP attributes: `plausibility.confidence` (int), `plausibility.flags` (int),
`plausibility.action` (string), `plausibility.suppressed` (int),
`plausibility.lag_ms` (int), `plausibility.rung` (string),
`plausibility.threshold_version` (int). Records standing for more than one
sample, and missing records, also carry `plausibility.kind`,
`plausibility.count`, `plausibility.sum`, `plausibility.min`,
`plausibility.max`.

## 3. Flag bits

| Bit | Name | Hazard # | Decided by |
| --- | --- | --- | --- |
| 0 | MISSING | 1 | hot (tick) |
| 1 | ZEROED | 2 | cold |
| 2 | OVERFLOWED | 3 | hot |
| 3 | CORRUPTED | 4 | hot + cold |
| 4 | OUT_OF_ORDER | 5 | hot |
| 5 | TOO_RAPID | 6 | hot |
| 6 | INFREQUENT | 7 | hot |
| 7 | DELAYED | 8 | hot |
| 8 | COORDINATION | 9 | cold |
| 9 | DEGRADATION | 10 | cold |
| 10 | UNCHECKED | — | hot (fail open) |
| 11 | SUMMARISED | — | hot (ladder) |
| 12–15 | reserved, must be 0 | | |

`HAZARD_MASK = 0x03FF`. `COLD_MASK = ZEROED | CORRUPTED | COORDINATION | DEGRADATION`.

## 4. Confidence

`confidence = 255` minus, saturating at 0, the penalty of every set bit:

| Bit | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Penalty | 255 | 128 | 192 | 192 | 96 | 32 | 64 | 64 | 64 | 48 | 16 | 0 |

Confidence is uncalibrated in version 1 (ADR 2): calibration changes this
table and the threshold version, not the format.

## 5. Configuration and defaults (threshold version 1)

| Name | Default | Meaning |
| --- | --- | --- |
| `max_series` | 4096 | series table capacity (fixed at construction) |
| `window_ns` | 1 s | ladder and rate window |
| `budget` | 8 | per-series samples per window before TOO_RAPID |
| `global_budget` | 100 000 | all-series samples per window before TOO_RAPID |
| `sample_keep` | 8 | sample rung: one record per this many samples |
| `value_limit` | 1e12 | larger magnitudes are CORRUPTED |
| `overflow_limit` | 2^63 | magnitudes ≥ this are OVERFLOWED |
| `max_step` | 1e9 | gauge step larger than this is CORRUPTED |
| `ewma_shift` | 3 | EWMA weight 1/8 |
| `warmup` | 4 | intervals/lags needed before INFREQUENT/DELAYED baselines apply |
| `infrequent_num/den` | 3/2 | INFREQUENT if interval > 1.5 × baseline |
| `stale_factor` | 3 | staleness deadline = arrival + 3 × interval baseline |
| `delay_factor` | 4 | DELAYED if lag > 4 × lag baseline + slack |
| `delay_slack_ns` | 50 ms | |
| `max_lag_ns` | 5 s | DELAYED unconditionally above this |
| `cold_enabled` | false | whether cold flags are expected (gateway tier) |
| `threshold_version` | 1 | written into every verdict |

## 6. `observe(sample)`

A sample has `series u64`, `seq u64` (0 = none), `event_ns`, `arrival_ns`,
`value f64`, `kind` (gauge or counter). Steps, in order:

1. **Global window.** `w = window(arrival)`. If this is the first sample or
   `w > global_window`: `global_window = w`, `global_count = 0`. Then
   `global_count += 1`; `global_over = global_count > global_budget`.
2. **Series lookup.** If the series is unknown and the table holds
   `max_series` series, emit a `sample` record with flags
   `UNCHECKED | (TOO_RAPID if global_over)`, rung pass, action annotate if any
   hazard bit else pass, and count it in `unchecked_over_cap`. Stop.
   Otherwise the series is created (insertion order is the iteration order of
   `tick` and `flush`).
3. **Series window and ladder.** On the series' first sample the window is
   `w` with count 0. Otherwise, if `w > window`: emit the pending aggregate
   (§7), `rung -= min(rung, w - window)`, `window = w`, `count = 0`.
   Then `count += 1`; if `target(count) > rung`: emit the pending aggregate
   and `rung = target(count)`, where `target(c)` is 0 if `c ≤ budget`, 1 if
   `c ≤ 4·budget`, 2 if `c ≤ 16·budget`, else 3.
4. **Checks** (with `lag = arrival - event`, and the state *before* this
   sample):
   - TOO_RAPID: `count > budget` or `global_over`.
   - DELAYED: `lag > max_lag_ns`, or (`lag_n ≥ warmup` and
     `lag > lag_ewma × delay_factor + delay_slack_ns`).
   - OUT_OF_ORDER: `n > 0` and ((`seq ≠ 0` and `last_seq ≠ 0` and
     `seq ≤ last_seq`) or `event < last_event`).
   - INFREQUENT: with `interval = event - last_event` (0 if `n = 0`):
     `ivl_n ≥ warmup` and `interval > 0` and
     `interval × den > ivl_ewma × num`.
   - Value: NaN → CORRUPTED; ±Inf or `|v| ≥ overflow_limit` → OVERFLOWED;
     `|v| > value_limit` → CORRUPTED; otherwise for a counter `v < 0` or
     (`has_value` and `v < last_value`) → OVERFLOWED (wrap or reset); for a
     gauge with `has_value`, `|v - last_value| > max_step` → CORRUPTED.
     The value is *ok* unless one of the first three cases applied.
   - Cold: if `cold_enabled` and `arrival < cold_valid_until`, OR in
     `cold_flags & COLD_MASK`; otherwise set UNCHECKED (ADR 7: never "passed").
5. **State update.**
   - Interval baseline, only if neither OUT_OF_ORDER nor TOO_RAPID is set, the
     series is on the pass rung and `interval > 0`: the first interval sets
     `ivl_ewma`; afterwards `x = min(interval, 2·ivl_ewma)` and
     `ivl_ewma = ewma(ivl_ewma, x, shift + 3)` if `x < ivl_ewma` else
     `ewma(ivl_ewma, x, shift)`. `ivl_n += 1`. (Slow to shrink, capped
     growth: bursts and single gaps cannot wreck the baseline.)
   - Lag baseline, only if not DELAYED and `lag ≥ 0`: first lag sets
     `lag_ewma`, then `ewma(lag_ewma, lag, shift)`; `lag_n += 1`.
   - `last_value = v`, `has_value = true` if the value is ok.
   - `last_seq = seq` if `seq > last_seq`; `last_event = event` if `n = 0` or
     `event > last_event`; `last_arrival = arrival`; `n += 1`;
     `missing_reported = false`.
   - Staleness deadline: `arrival + ivl_ewma × stale_factor` if `ivl_n ≥ 1`,
     else none.
6. **Output by rung.**
   - Pass: emit a `sample` record (count 1, sum = min = max = value), action
     annotate if any hazard bit is set, else pass.
   - Dedup / summarise / sample: the record kind is `run` / `summary` /
     `sample`. The sample is absorbed into the pending aggregate if it is
     active with the same kind and rung and, for `run`, the same value
     (§1); otherwise the pending aggregate is emitted and a new one starts
     with this sample. Absorbing: `count += 1`, `last_ns = arrival`,
     `value = v`, `sum += v`, min/max per §1, flags OR-ed, `lag_ms` of this
     sample. On the sample rung, when the aggregate's count reaches
     `sample_keep` it is emitted.

## 7. Aggregates, `tick(now)` and `flush()`

An emitted aggregate has flags = its OR-ed flags `| SUMMARISED`, action
dedup (run), summarise (summary) or sample (sample), `suppressed = count - 1`,
`first_ns`/`last_ns` = first and last arrival, `value` = last value, rung =
the rung it was built on. Every sample is therefore in exactly one record
and every hazard flag of a suppressed sample is visible on its record.

`tick(now)`, for each series in insertion order:

1. If an aggregate is pending and `window(now) > window`, emit it.
2. If not yet reported and a deadline exists and `now > deadline`: emit the
   pending aggregate, then a `missing` record: `first_ns = last_ns =
   deadline`, value NaN, count 1, sum 0, min = max = NaN, flags
   `MISSING | cold-bits(now)`, action annotate, lag 0, current rung. Set
   `missing_reported`; the next sample clears it.

`flush()` emits every pending aggregate in insertion order.

## 8. Cold path interface (ADR 8)

`apply_cold(series, flags, valid_until_ns)` installs cold flags (masked to
`COLD_MASK`) for a series (creating it subject to the cap). The cold path
publishes a versioned `ThresholdTable` (series → flags, validity) that the
hot path applies; past `valid_until`, verdicts carry UNCHECKED instead. At
the gateway tier, the cold path also re-judges hot records: it ORs in the
hazards it decided for samples inside the record's span, clears UNCHECKED
for series it judged, and recomputes confidence.

Cold-path rules in version 1 (`plausibility-memory`):

- ZEROED: an `rps` gauge reads 0 while every topology neighbour's latest
  `rps` is non-zero. The incoherent node is located with `ruvector-mincut`.
- CORRUPTED (redundancy): a `requests` counter's rate over ≥ 0.5 s differs
  from its service's `rps` gauge by more than 25 % (floor 10/s), unless the
  gauge is itself judged ZEROED.
- COORDINATION: a sample's schema version differs from the majority version
  of the same metric across all series (ties: the lower version).
- DEGRADATION: a canary reads other than 42 or lags more than 1 s; or a
  two-sided CUSUM on lag (ms; k = 0.5, h = 10, 30-sample baseline, scale
  floor 5 ms) alarms upward. The detector re-learns after each alarm.

## 9. Invariants (checked by property tests, partly proved in Lean)

- Accounting: Σ `count` over non-missing records = samples observed.
- Every record: `count = suppressed + 1`, `confidence = confidence(flags)`,
  reserved bits zero, verdict bytes round-trip.
- Aggregates carry SUMMARISED; action pass implies no hazard bit.
- With no valid cold table, every verdict carries UNCHECKED.
- De-escalation is at most one rung per window; escalation is immediate.
- Determinism: the same input stream and threshold version give the same
  records.

## 10. Stream format (ADR 4)

JSON Lines. Input ops: `{"op":"reset","config":{…§5 names…}}`,
`{"op":"sample","series":"<u64 decimal>","seq":n,"event_ns":n,"arrival_ns":n,"value":x,"kind":"gauge|counter","version":n,"name":"…"}`
(`version` and `name` are ignored by the hot path),
`{"op":"cold","series":"…","flags":n,"valid_until_ns":n}`,
`{"op":"tick","now_ns":n}`, `{"op":"flush"}`.
Output records: `kind, series, first_ns, last_ns, value, count, sum, min, max,
confidence, flags, action, suppressed, lag_ms, rung, format_version,
threshold_version`. Floats are JSON numbers or `"NaN"`, `"+Inf"`, `"-Inf"`;
series ids are decimal strings. Records are compared field by field, floats
by bit pattern with all NaNs equal.

## 11. Simulator and scoring (ADR 12)

- Model system: services api, fraud, payment × zones a, b, c, each emitting
  `rps`, `latency_ms` (gauges), `requests`, `errors` (counters); one canary
  per zone (constant 42). Period 1 s with ±2 % jitter, lag 5–20 ms. Series id
  = FNV-1a 64 of the name. Topology: `api.z → fraud.z → payment.z`.
- PRNG: SplitMix64 seeding xoshiro256**; all noise integer.
- Ticks every `tick_ms` (100 ms) of arrival time, up to the scenario end; a
  tick at T follows all samples with arrival ≤ T.
- Injector magnitudes (scenario `magnitude`, 0 = default): too_rapid copies
  per period (40); infrequent keep 1 in N (4); delayed extra lag ms (3000);
  coordination version (2); degradation lag growth µs per second (10 000).
  Corrupted alternates NaN and 7.5e13; overflowed wraps counters mod 4096
  and sets gauges to +Inf; out_of_order delays every other sample by 1.5
  periods; zeroed sets the value (and that series' traffic) to 0.
- A delayed injection adds a derived out_of_order truth row for
  `[end, end + delay]`.
- Scoring exactly as ADR 12, grace = 3 × the largest period (3 s).

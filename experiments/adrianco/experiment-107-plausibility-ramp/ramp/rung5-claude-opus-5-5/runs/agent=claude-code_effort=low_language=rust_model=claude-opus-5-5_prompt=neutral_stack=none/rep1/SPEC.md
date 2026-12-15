# Plausibility hot-path specification, format version 1

This document is the normative specification of the hot path implemented by
`crates/plausibility-core` (Rust reference) and `go/core` (Go port), and of the
corpus format both read. It fills in every detail the design documents leave
open. Any choice made here applies identically in every implementation.
Where it conflicts with `docs/DESIGN.md`, the ADRs win; where the ADRs leave a
value open, this file decides it.

## 1. Verdict wire format (ADR 2)

16 bytes, little-endian:

| Offset | Field | Type |
| --- | --- | --- |
| 0 | confidence | u8 |
| 1 | action | u8 |
| 2 | flags | u16 |
| 4 | suppressed | u32 |
| 8 | lag_ms | u32 |
| 12 | format_version | u8 (= 1) |
| 13 | rung | u8 |
| 14 | threshold_version | u16 |

### Flag bits

| Bit | Name | Hazard # | Decided by |
| --- | --- | --- | --- |
| 0 | MISSING | 1 | hot (tick) |
| 1 | ZEROED | 2 | cold |
| 2 | OVERFLOW | 3 | hot |
| 3 | CORRUPTED | 4 | hot (bounds, step) + cold (redundancy) |
| 4 | OUT_OF_ORDER | 5 | hot |
| 5 | TOO_RAPID | 6 | hot |
| 6 | INFREQUENT | 7 | hot |
| 7 | DELAYED | 8 | hot |
| 8 | COORDINATION | 9 | cold |
| 9 | DEGRADATION | 10 | cold |
| 10 | UNCHECKED | - | hot |
| 11 | SUMMARISED | - | hot |
| 12-15 | reserved, MUST be 0 | | |

`COLD_MASK` = ZEROED | CORRUPTED | COORDINATION | DEGRADATION (`0x030A`).

### Action codes
0 `pass`, 1 `annotate`, 2 `dedup`, 3 `summarise`, 4 `sample`.

### Rung codes
0 `pass`, 1 `dedup`, 2 `summarise`, 3 `sample`.

### Confidence (uncalibrated, fixed penalty table)

`confidence = 255` minus, saturating at 0, the sum of the penalties of every
set flag:

| Flag | Penalty |
| --- | --- |
| MISSING | 255 |
| ZEROED | 160 |
| OVERFLOW | 160 |
| CORRUPTED | 200 |
| OUT_OF_ORDER | 80 |
| TOO_RAPID | 40 |
| INFREQUENT | 60 |
| DELAYED | 60 |
| COORDINATION | 100 |
| DEGRADATION | 60 |
| UNCHECKED | 100 |
| SUMMARISED | 0 |

### OTLP attributes
`plausibility.confidence` (int), `plausibility.flags` (int),
`plausibility.action` (string action name), `plausibility.suppressed` (int),
`plausibility.lag_ms` (int), `plausibility.rung` (string rung name),
`plausibility.threshold_version` (int).

## 2. Parameters and defaults

Global parameters (input record `params`, must precede all others; omitted
fields take the default):

| Name | Default | Meaning |
| --- | --- | --- |
| window_ns | 1_000_000_000 | ladder and global-rate window |
| global_budget | 100_000 | samples per window across all series |
| max_series | 4096 | fixed capacity of the series table |
| sample_keep | 4 | keep 1 in N at rung `sample` |
| stale_factor | 3 | MISSING when no arrival for stale_factor x interval |
| infrequent_factor | 2 | INFREQUENT when event gap > infrequent_factor x interval |
| cold_enabled | false | gateway mode: apply cold flags or UNCHECKED |
| interval_ns | 1_000_000_000 | default expected interval for new series |
| max_lag_ns | 2_000_000_000 | default delay threshold |
| min / max | -1e300 / 1e300 | default value bounds |
| max_step | 0 (disabled) | default maximum step between successive values |
| counter | false | default: series is not a monotonic counter |
| budget | 10 | default per-series samples per window |

Per-series config (record `config`) carries `interval_ns, max_lag_ns, min,
max, max_step, counter, budget`. Missing fields take the global default.

## 3. Input records (JSON Lines, ADR 4)

Every line is one JSON object with a `t` field:

```
{"t":"params", ...parameters...}
{"t":"config","series":"7", ...config...}
{"t":"cold","series":"7","flags":2,"valid_until_ns":5000000000,"version":3}
{"t":"sample","series":"7","event_ns":1,"arrival_ns":2,"seq":0,"value":1.5}
{"t":"tick","now_ns":3000000000}
{"t":"flush","now_ns":3000000000}
```

* Series ids are u64, encoded as decimal strings (numbers accepted on read).
* Values are JSON numbers or the strings `"NaN"`, `"+Inf"`, `"-Inf"`, rounded
  correctly to the nearest binary64.
* `seq` 0 means "no sequence number".

## 4. Output records

One JSON object per line:

```
{"series":"7","kind":"sample","time_ns":..,"first_ns":..,"last_ns":..,
 "value":..,"count":..,"sum":..,"min":..,"max":..,
 "confidence":..,"flags":..,"action":"pass","suppressed":0,"lag_ms":..,
 "rung":"pass","format_version":1,"threshold_version":0}
```

`kind` is one of `sample`, `run`, `summary`, `dropped`, `missing`.
Conformance compares records field by field, floats by bit pattern with all
NaNs equal (ADR 4).

* `sample`: time = first = last = arrival; value = sum = min = max = the
  sample value; count 1.
* `run`/`summary`/`dropped`: aggregate over `count` samples; first/last are
  the first and last arrival; time = last; suppressed = count - 1; flags are
  the OR of all absorbed samples' flags plus SUMMARISED; lag_ms is the maximum
  lag absorbed; `value` is the last value absorbed.
* `missing`: time = first = last = the staleness deadline; value, sum, min,
  max are NaN; count 0; flags MISSING; action `annotate`; rung = current rung.

## 5. State

Series table: fixed capacity `max_series`, allocated at construction. Series
are kept in a dense array in insertion order (a hash index points into it);
iteration (tick, flush) is in insertion order. Nothing is allocated per sample.

Per series: config; `has_last`, `last_event_ns`, `last_arrival_ns`,
`last_seq`, `last_value`; `missing_reported`; ladder `window_idx`,
`window_count`, `rung`, `sample_ctr`; one aggregate slot (kind none / run /
summary / dropped with first, last, count, sum, min, max, last value, flags,
max lag, rung, window); cold flags, `cold_valid_until_ns`, `cold_set`.

Global: `global_window_idx`, `global_count`, `threshold_version` (u16, last
cold record version), `overflow_series` (count of samples refused by the cap).

All integer arithmetic is saturating; window index is
`floor(arrival_ns / window_ns)` (Euclidean division).

## 6. Processing a `sample` (series S, event e, arrival a, seq q, value v)

1. **Lookup.** If S is unknown and the table is full: increment
   `overflow_series` and emit a `sample` record with flags UNCHECKED (plus
   DELAYED if `a - e > default max_lag_ns`), action `annotate`, rung `pass`.
   Stop. If unknown and there is room, insert with the default config.
2. **Lag.** `lag = a - e`; `lag_ms = 0` if lag <= 0 else
   `min(lag / 1_000_000, u32::MAX)`. DELAYED if `lag > max_lag_ns`.
3. **Order.** If `has_last`: OUT_OF_ORDER if `e < last_event_ns`, or if
   `q != 0 && last_seq != 0 && q <= last_seq`.
4. **Interval.** If `has_last` and not OUT_OF_ORDER: INFREQUENT if
   `e - last_event_ns > infrequent_factor * interval_ns`.
5. **Value.** NaN: CORRUPTED. +/-Inf: OVERFLOW. Otherwise CORRUPTED if
   `v < min || v > max`; if `counter && has_last && last_value is finite &&
   v < last_value`: OVERFLOW (counter reset or wrap); if `max_step > 0`,
   `has_last`, not OUT_OF_ORDER and `last_value` finite:
   CORRUPTED if `|v - last_value| > max_step` (single IEEE subtraction).
6. **Window.** `w = floor(a / window_ns)`. If this is the first sample of the
   series, `window_idx = w`, rung pass. Else if `w > window_idx`: close the
   aggregate (§8); `rung -= min(w - window_idx, rung)` (de-escalate at most one
   rung per elapsed window); `window_count = 0`; `window_idx = w`. (If
   `w < window_idx` the sample counts in the current window.)
   `window_count += 1`. Global: if `w > global_window_idx` (or first sample
   ever) reset `global_count = 0` and set the index; `global_count += 1`.
7. **Rate.** TOO_RAPID if `window_count > budget` or
   `global_count > global_budget`.
8. **Escalation.** `target = pass if c <= b, dedup if c <= 4b, summarise if
   c <= 16b, sample otherwise` (c = window_count, b = budget, in u64). If
   `target > rung`: close the aggregate, `rung = target`, and if the new rung
   is `sample`, `sample_ctr = 0`.
9. **Cold.** If `cold_enabled`: if `cold_set && a <= cold_valid_until_ns`, OR
   in `cold_flags & COLD_MASK`; else set UNCHECKED.
10. **Update.** `missing_reported = false`; `last_seq = max(last_seq, q)`;
    `last_event_ns = max(last_event_ns, e)` (or e on first);
    `last_arrival_ns = max(last_arrival_ns, a)` (or a on first);
    if not OUT_OF_ORDER and v finite: `last_value = v`; `has_last = true`.
11. **Emit by rung.**
    * `pass`: emit a `sample` record; action `annotate` if flags != 0 else
      `pass`.
    * `dedup`: if the aggregate is a run whose value has the same bit pattern
      as v, absorb; otherwise close the aggregate and open a run with v.
    * `summarise`: if the aggregate is a summary, absorb; otherwise close the
      aggregate and open a summary with v.
    * `sample`: `k = sample_ctr; sample_ctr += 1`. If `k % sample_keep == 0`
      keep: if the aggregate is a `dropped` aggregate, the kept record's
      `suppressed` is its count and its flags are OR-ed in (plus SUMMARISED),
      and the aggregate is cleared; any other aggregate is closed first. Emit
      a `sample` record with action `sample`. Otherwise drop: absorb into a
      `dropped` aggregate (closing any other aggregate first).

Absorbing: `count += 1`, `sum = sum + v` (one IEEE add), `min = v if v < min
or min is NaN`, `max = v if v > max or max is NaN`, `last = v`, `last_ns = a`,
`flags |= F`, `lag = max(lag, lag_ms)`. Opening sets all from the sample with
count 1, rung = current rung, window = `window_idx`.

## 7. `tick` (now) and `flush` (now)

`tick`, for each series in insertion order:
1. If an aggregate is open and `now >= (agg_window + 1) * window_ns`, close it.
2. If `has_last`, not `missing_reported`, and
   `now > last_arrival_ns + stale_factor * interval_ns`: emit a `missing`
   record at that deadline, set `missing_reported`.

`flush`: close every open aggregate, in insertion order.

## 8. Closing an aggregate

Emit one record of kind `run` (action `dedup`), `summary` (action
`summarise`) or `dropped` (action `sample`) as in §4, then clear the slot.

## 9. `cold` and `config` records

`config` creates the series if absent (subject to the cap; ignored if full)
and replaces its config, keeping its state. `cold` creates the series likewise,
sets `cold_flags = flags & COLD_MASK`, `cold_valid_until_ns`, `cold_set`, and
sets the global `threshold_version` to `version`. Neither emits output.

## 10. Simulator and scoring (ADR 12)

* PRNG: SplitMix64 seeds xoshiro256**. Uniform integers by `next_u64() % n`.
* Series id: `service * 1000 + zone * 100 + metric` (services api=1, fraud=2,
  payment=3, canary=9; zones a=0, b=1, c=2; metrics requests=1, latency_ms=2,
  errors=3).
* Ticks are emitted every 250 ms of stream time; a final `flush` ends the
  stream.
* Grace period = 3 x the largest expected interval among the injection's
  series. Detection, time-to-detect and false-positive rate follow ADR 12.
* Scenario files: a TOML subset (`key = value` pairs, `[[injection]]` tables,
  strings, integers, floats, booleans, arrays of integers).

## 11. Cold path choices (ADRs 8, 10, 14)

ruVector cannot be fetched in this build environment, so each ruVector role is
a trait in `plausibility-memory` (`Topology`, `Coherence`, `Absence`, `Drift`,
`Clusterer`, `Gate`) with a small dependency-free implementation; swapping in
the ruVector crate is a change behind the trait (ADR 10).

* Zeroed (hazard 2): a gauge or counter delta that is exactly 0 while at least
  two topology peers are non-zero in the same micro-batch.
* Redundancy (hazard 4): requests delta of a service-zone versus the sum of
  its upstream neighbour deltas differ by more than 50 % (with a floor of 20).
* Coordination (hazard 9): a series' agent/schema version differs from the
  majority version of its peers.
* Degradation (hazard 10): two-sided CUSUM on per-series lag in ms with
  baseline from the first 10 observations, slack k = 20 ms, threshold h = 2000
  ms·samples; canaries checked for value and interval.
* Cold flags are published with validity of 3 micro-batches (3 s).

## 12. Deviations from the design documents

* The golden corpus `expected.jsonl` files are written by the Rust reference
  and regenerated independently by the compiled Lean executable model
  (`spec/lean/HotPath.lean`, a full transcription of §6–§9); the two must be
  identical (`scripts/lean_corpus.sh`). Proofs in `spec/lean/Plausibility.lean`
  cover confidence, flags, the ladder and accounting; remaining properties are
  listed as open in `spec/lean/README.md`.
* The small corpus is checked in directly (it is a few hundred KB) together
  with a SHA-256 manifest; `scripts/verify_corpus.sh` regenerates and checks.
* The Go Collector processor (`go/processor`) is written against a minimal
  in-repo model of pdata metrics and logs because module downloads are not
  available; it has the `processor` shape (`ConsumeMetrics`, `ConsumeLogs`,
  panic recovery to UNCHECKED) and is adaptable to `processorhelper`.
* Kani harnesses are deliberately not written (task constraint).
* The visualiser is a single static page (`viz/index.html`, plain JavaScript,
  SVG topology, canvas timeline) rather than a compiled TypeScript bundle; live
  mode streams over Server-Sent Events instead of WebSocket (std-only server).
  The Prometheus/Grafana validation step of ADR 11 is not done.
* loom is not used (no crates can be fetched); the threshold table is applied
  as stream records (`cold`) so replay is deterministic, and the hot/cold ring
  (`plausibility-memory::ring`) is mutex-based.
* The Go `TestNoAllocationPerSample` checks zero allocations per sample; the
  Rust core allocates only at construction.


## 13. Control filter (ADR 13)

Control-hazard flags use the same 16-bit field:

| Bit | Name | Check |
| --- | --- | --- |
| 0 | NOT_PROVIDED | a trigger fired and no allowed action followed within `trigger_deadline_ms` (reported by `tick`) |
| 1 | UNSAFE | target outside the action's selector, blast radius above limit, or action not in contract |
| 2 | TOO_EARLY | readiness signal absent or outside `[min, max]` |
| 3 | TOO_LATE | later than `useful_window_ms` after the last trigger |
| 4 | WRONG_SEQUENCE | an action listed in `after` has not been taken on this target |
| 5 | STOPPED_TOO_SOON | action ended before its declared effect appeared (`end_action`) |
| 6 | APPLIED_TOO_LONG | `max_repeats` in `repeat_window_ms` (default 1 h) reached, or open longer than `max_duration_ms` |
| 7 | CONFLICT | another controller acted on the target in the opposite direction, or a declared conflicting action, within 600 s |
| 8 | COORDINATION | that other controller has a different version and config version |
| 9 | DEGRADATION | action not exercised within `exercise_within_ms` |
| 10 | UNCHECKED | no contract for the controller |

Gate (`RuleGate`): deny on UNSAFE, CONFLICT, APPLIED_TOO_LONG, WRONG_SEQUENCE,
COORDINATION; hold on TOO_EARLY; then low-confidence inputs (any contract
signal below its `min_confidence`) follow the declared policy: `hold` → hold,
`escalate` → hold with escalation reason, `fallback` → deny and return
`fallback_action`; then hold on TOO_LATE; else allow. Decision confidence =
`min(255 − 40 × flags set, lowest input confidence)`. Receipts are a SHA-256
hash chain over `seq|prev|controller|action|target|now|decision|flags`.

## 14. Model filter (ADR 15)

| Bit | Name | Check |
| --- | --- | --- |
| 0 | MODEL_MISMATCH | at the effect deadline the signal moved less than half the declared magnitude in the declared direction |
| 1 | MISSING_INPUTS | a contract signal is absent or below its `min_confidence` |
| 2 | MISSING_UPDATES | a system change older than the time constant postdates the last contract revision |
| 3 | TOO_RAPID | two contract revisions closer than the shortest effect deadline |
| 4 | INFREQUENT | ≥ 5 system changes since the last contract revision |
| 5 | DELAYED | the controller's newest read sample is older than its time constant |
| 6 | COORDINATION | controllers that acted on one target declare different versions |
| 7 | DEGRADATION | CUSUM (k = 0.5, h = 2, baseline 0) on relative prediction error |

Samples with confidence < 128 are excluded from effect tracking. Effects
learned from ≥ 3 action/outcome pairs are used when none is declared; their
report confidence is halved.

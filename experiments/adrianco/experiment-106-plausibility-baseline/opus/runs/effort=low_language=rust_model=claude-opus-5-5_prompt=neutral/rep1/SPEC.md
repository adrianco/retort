# Plausibility hot-path specification, version 1

This is the written specification required by DESIGN.md ("Language strategy")
and ADRs 2, 4, 5, 6 and 7. Where DESIGN.md and the ADRs left a detail open,
the value chosen is recorded here, and both implementations (`crates/plausibility-core`
in Rust and `go/core` in Go) apply it identically. The golden corpus and the
differential random streams check this mechanically.

Normative words: MUST, MUST NOT, SHOULD.

## 1. Model

The hot path is a pure, deterministic state machine with three entry points:

- `observe(sample, sink)`: judge one sample; emits 0, 1 or 2 records.
- `tick(now_ns, sink)`: advance stream time; closes finished ladder windows and reports missing updates.
- `flush(sink)`: emit every pending aggregate (end of stream, shutdown).

It performs no I/O and no allocation after construction. All times are `i64`
nanoseconds. Integer overflow is saturating wherever it can occur (lag, deadlines,
window ends, counters). Values are IEEE-754 binary64 and are only compared,
classified and bit-compared, except for two single, unfused operations: the
`max_step` subtraction and the summary `sum` addition (ADR 5).

A sample is `(series: u64, event_ns: i64, arrival_ns: i64, seq: optional u64, value: f64)`.
Arrival times SHOULD be non-decreasing; if not, a sample whose arrival window is
earlier than the series' current window is counted in the current window.

## 2. Verdict wire format (ADR 2)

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

Decoders MUST reject format versions other than 1, non-zero flag bits 12-15,
actions > 4 and rungs > 3.

Actions: `0 pass`, `1 annotate`, `2 dedup`, `3 summarise`, `4 sample`.
Rungs: `0 pass`, `1 dedup`, `2 summarise`, `3 sample`.

OTLP attributes: `plausibility.confidence` (int), `plausibility.flags` (int),
`plausibility.action` (string name), `plausibility.suppressed` (int),
`plausibility.lag_ms` (int), `plausibility.rung` (string name),
`plausibility.threshold_version` (int). The Go processor additionally sets
`plausibility.kind` and, on aggregates, `plausibility.count/sum/min/max`.

## 3. Flag bits (choice)

| Bit | Mask | Name | Hazard # | Decided by |
| --- | --- | --- | --- | --- |
| 0 | 0x0001 | MISSING | 1 | hot (tick) |
| 1 | 0x0002 | ZEROED | 2 | cold |
| 2 | 0x0004 | OVERFLOWED | 3 | hot |
| 3 | 0x0008 | CORRUPTED | 4 | hot (bounds) + cold |
| 4 | 0x0010 | OUT_OF_ORDER | 5 | hot |
| 5 | 0x0020 | TOO_RAPID | 6 | hot |
| 6 | 0x0040 | INFREQUENT | 7 | hot |
| 7 | 0x0080 | DELAYED | 8 | hot |
| 8 | 0x0100 | COORDINATION | 9 | cold |
| 9 | 0x0200 | DEGRADATION | 10 | cold |
| 10 | 0x0400 | UNCHECKED | - | fail-open marker |
| 11 | 0x0800 | SUMMARISED | - | record stands for an aggregate |
| 12-15 | 0xF000 | reserved, MUST be 0 | | |

`HAZARD_MASK = 0x03FF`, `COLD_MASK = ZEROED|CORRUPTED|COORDINATION|DEGRADATION = 0x030A`.
A record is "flagged" (for scoring) when `flags & HAZARD_MASK != 0`; UNCHECKED and SUMMARISED alone are not hazards.

## 4. Threshold table (choices)

An immutable table, swapped atomically by the cold path (ADR 8). Defaults:

| Field | Default | Meaning |
| --- | --- | --- |
| version | 1 | threshold_version written into verdicts |
| window_ns | 1 000 000 000 | ladder and global-budget window |
| global_budget | 2^64-1 (off) | samples per window across all series |
| sample_keep | 4 | keep 1 in N on the sample rung |
| stale_mult | 3 | missing deadline = last arrival + 3 × expected interval |
| infrequent_mult | 2 | infrequent if event gap > 2 × expected interval |
| cold_enabled | false | whether cold flags / expiry apply |
| cold_valid_until_ns | 0 | cold flags valid while arrival ≤ this |
| default | see below | per-series config for series without an override |
| series | [] | per-series overrides, sorted by id |

Per-series config defaults: `expected_interval_ns = 0` (disables MISSING and
INFREQUENT), `kind = gauge`, `min = -Inf`, `max = +Inf`, `max_step = +Inf`,
`lag_limit_ns = 0` (disables DELAYED), `budget = 100`, `cold_flags = 0`.

Normalisation (applied when a table is parsed or a filter is constructed):
sort overrides by id with a stable sort, keep the **last** of duplicate ids;
`window_ns <= 0 → 1e9`; `sample_keep == 0 → 1`; `stale_mult <= 0 → 3`;
`infrequent_mult <= 0 → 2`. Per-series entries in JSON inherit unspecified
fields from the table's `default`.

A series caches its config with the table version; when the table version
changes, the config is re-read lazily at the next `observe` or `tick`.

Constant: `OVERFLOW_LIMIT = 2^63 = 9223372036854775808.0`.

## 5. Confidence (choice: fixed penalty table, ADR 2)

`confidence = 255 − Σ penalty[bit]` over set bits, saturating at 0, evaluated in bit order.

| Bit | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Penalty | 255 | 128 | 160 | 192 | 96 | 32 | 64 | 64 | 64 | 48 | 32 | 0 |

So a missing report always has confidence 0; a summarised but clean record has 255.

## 6. `observe` — exact order of operations

1. `samples_in += 1`.
2. **Global window.** `gw = floor(arrival / window_ns) * window_ns` (Euclidean floor).
   If this is the first sample or `gw > global_window`: `global_window = gw`, `global_count = 0`.
   `global_count += 1` (saturating). `global_rapid = global_count > global_budget`.
3. **Series lookup** in the fixed table (§7). If the table is full, emit a pass-through
   record: kind `sample`, count 1, sum=min=max=last=value, `first_ns = last_ns = arrival`,
   flags `UNCHECKED`, action `annotate`, rung `pass`, lag as in step 5; increment
   `overflow_series`; stop.
4. Refresh the cached config if the table version changed.
5. **DELAYED.** `lag = sat(arrival − event)`; `lag_ms = 0 if lag ≤ 0 else min(lag / 1e6, 2^32−1)` (integer division).
   If `lag_limit_ns > 0 && lag > lag_limit_ns` set DELAYED.
6. **OUT_OF_ORDER / INFREQUENT** (only if the series has a previous sample):
   OUT_OF_ORDER if `(seq present && series has a seq && seq ≤ last_seq) || event < last_event`.
   Otherwise, if `expected_interval_ns > 0` and `sat(event − last_event) > sat(infrequent_mult × expected_interval_ns)`, set INFREQUENT.
7. **OVERFLOWED** if `value` is ±Inf, or `value ≥ OVERFLOW_LIMIT`, or `value ≤ −OVERFLOW_LIMIT`;
   for counters also if `value < 0` or (series has a last value and `value < last_value`).
8. **CORRUPTED** if `value` is NaN; or (not overflowed and (`value < min || value > max`));
   or (series has a last value, both finite, and with `d = value − last_value`: `d > max_step || −d > max_step`).
9. **Ladder window.** `w = floor(arrival / window_ns) * window_ns`.
   If the series has no previous sample and `window_count == 0`: `window = w`.
   Else if `w > window`: `k = min((w − window) / window_ns, 3)`; `rung = max(rung − k, 0)`;
   `window = w`; `window_count = 0`.
   If a pending aggregate exists whose window ≠ `window`, flush it (§6.2).
   `window_count += 1` (saturating). Set TOO_RAPID if `window_count > budget || global_rapid`.
10. **Cold flags.** If `cold_enabled`: if `arrival ≤ cold_valid_until_ns` then `flags |= cold_flags & COLD_MASK`, else set UNCHECKED.
11. **State update.** `last_event = max(last_event, event)` (or event if first);
    same for `last_arrival`; `last_seq = max` when seq present; `last_value = value` unless NaN;
    `has_prev = true`; `missing_reported = false`.
12. **Rung.** `target` = 0 if `count ≤ budget`, 1 if `≤ 4·budget`, 2 if `≤ 16·budget`, else 3
    (computed in u64). `rung = max(rung, target)` — escalation is immediate.
    The wanted aggregate is none/run/summary/sampled for rung 0/1/2/3. If a pending aggregate of a
    different kind exists, flush it.
13. **Emit or accumulate.**
    - Rung 0: emit kind `sample`, count 1, `first_ns = last_ns = arrival`, sum=min=max=last=value,
      action `annotate` if flags ≠ 0 else `pass`, suppressed 0, rung `pass`.
    - Rung 1 (dedup): if a pending run exists and `bits(value) ≠ bits(run.last)`, flush it.
    - Rungs 1-3: if no pending aggregate, start one with `window`, `first_ns = arrival`, `min = max = value`;
      otherwise `min = value if value < min`, `max = value if value > max` (NaN never replaces).
      Then `last_ns = arrival`, `count += 1` (saturating), `sum = sum + value`, `last = value`,
      `flags |= sample flags`, `lag_ms = max`. Summaries add the value to the sketch (§6.3).
      On rung 3, if `count ≥ sample_keep`, flush.

### 6.2 Flushing an aggregate

Emits one record: kind `run` (rung 1, action `dedup`), `summary` (rung 2, action `summarise`)
or `sample` (rung 3, action `sample`); `flags = aggregate flags | SUMMARISED`;
`suppressed = count − 1`; `confidence` from flags; `threshold_version` = current table
version; the sketch only on summaries (empty otherwise). The aggregate is cleared.
Because flags are OR-ed, summarisation never hides a hazard (ADR 6).

### 6.3 Sketch (ADR 5)

Bucket index of a finite value: with `bits = to_bits(v)`, `exp = (bits >> 52) & 0x7FF`,
`mant = (bits >> 48) & 0xF`: `0` if `exp == 0` (zero, subnormal), else `±((exp << 4) | mant)`
with the sign of `v`. NaN and ±Inf are not added. At most 16 buckets, kept sorted by index.
Insert: increment an existing bucket; else if full: if the new index would sort first,
add 1 to bucket 0; otherwise merge bucket 0 into bucket 1, shift left, and insert.
Counts saturate at 2^32−1. Relative accuracy ≈ 1/16 of an octave (~4%).

## 7. Series table and iteration order (choice)

Capacity `cap = max(2, next_pow2(2 × max_series))` slots, allocated at construction.
Slot of id: `(id × 0x9E3779B97F4A7C15 mod 2^64) >> (64 − log2(cap))`, linear probing.
A new series is admitted only while `active_series < max_series`. Series are never evicted.
`tick` and `flush` visit occupied slots in ascending slot index; this fixes output order.

## 8. `tick(now)` and `flush`

For each occupied slot in order: refresh config; if a pending aggregate exists and
`now ≥ sat(aggregate.window + window_ns)`, flush it. Then if `expected_interval_ns > 0`,
the series has a previous sample and no missing report since: `deadline = sat(last_arrival + sat(stale_mult × expected_interval_ns))`;
if `now ≥ deadline`, flush any pending aggregate and emit a `missing` record:
`first_ns = last_ns = deadline`, count 0, sum 0, min/max/last NaN, flags MISSING (plus UNCHECKED
if `cold_enabled && deadline > cold_valid_until_ns`), action `annotate`, suppressed 0,
lag 0, rung = the series' current rung. Set `missing_reported` (one report per gap).

`flush` flushes every pending aggregate in slot order.

## 9. Corpus format (ADR 4)

JSON Lines. Floats are JSON numbers or the strings `"NaN"`, `"+Inf"`, `"-Inf"`; readers MUST
round to the nearest double. Series ids are always decimal strings; other u64 values above
2^53 (e.g. `global_budget`) are strings. Input ops:

```json
{"op":"init","max_series":1024}
{"op":"table","version":1,"window_ns":1000000000,"global_budget":2000,"sample_keep":4,"stale_mult":3,"infrequent_mult":2,"cold_enabled":false,"cold_valid_until_ns":0,"default":{...},"series":[{"id":"123",...}]}
{"op":"sample","series":"123","event_ns":0,"arrival_ns":5000000,"seq":0,"value":1.5,"version":1}
{"op":"tick","now_ns":250000000}
{"op":"flush"}
```

A `table` before `init` configures the filter created by `init`; a `table` after it is
swapped in. A sample without a prior `init` creates a filter with 100 000 series.
`version` on samples is the agent/schema version, used only by the cold path.

Output record fields: `kind, series, first_ns, last_ns, count, sum, min, max, last,
confidence, action, flags, suppressed, lag_ms, format_version, rung, threshold_version,
sketch` (`[[index, count], ...]`). Records are compared field by field, floats by bit
pattern with all NaNs equal.

`corpus/MANIFEST.tsv` holds one row per scenario: name, seed, SHA-256 of the scenario
file, of `input.jsonl` and of `expected.jsonl`, and the record count. The corpus
files themselves are regenerated, not checked in.

**Deviation:** ADR 4 says `expected.jsonl` is produced by the Lean model. No Lean
toolchain is available in this build, so `expected.jsonl` is produced by the Rust
reference; the Go port is checked against it. See §12.

## 10. Simulator parameters (ADR 12 choices)

- PRNG: SplitMix64 seeds xoshiro256**; `below(n)` uses rejection sampling.
- Model system: components `api → fraud → payment` × zones `a, b, c` × metrics
  `rps` (gauge), `latency_ms` (gauge), `errors_total` (counter), plus `canary.<zone>.value`
  (constant 42). 30 series. Series id = FNV-1a 64 of the dotted name.
- Every series emits once per `interval_ms` (default 1000) with a per-series phase of
  `index × 37 ms mod interval`; arrival lag 5-25 ms. Load follows a 600 s triangle-wave
  diurnal cycle between 0.7× and 1.3× `base_rps` (300). Counters start near 10^6.
- Table: `expected_interval = interval`, `lag_limit = 2 s`, `budget = 10`, `min = 0`;
  rps `max 1e5, max_step 1e4`; latency `max 6e4, max_step 3e4`; counters unbounded;
  canary `max 1000`; `global_budget = 2000`; `max_series = 1024`.
- Ticks every `tick_ms` (250) up to the scenario duration; cold tables every 1 s when `cold = true`.
  Events at equal times are ordered samples, then ticks, then table publications.
- Injectors: `missing` drop; `zeroed` value 0; `overflowed` counter `value mod 1024`
  (gauges +Inf); `corrupted` NaN or `value × 1e6 + 1e6` at random; `out_of_order` every
  second sample's event time moved back 1.5 intervals; `too_rapid` each sample becomes
  `factor` (default 50) samples spread over the interval; `infrequent` keep 1 in `factor`
  (default 4); `delayed` arrival + `factor` s (default 5); `coordination` version 2;
  `degradation` arrival lag ramps linearly to `factor` s (default 4).
- Derived exclusions are added automatically after `delayed` (delay + grace),
  `degradation` (max drift + grace) and `out_of_order` (2 intervals + grace).
- Scoring exactly as ADR 12, grace = 3 × expected interval.

## 11. Cold path (choices; ADRs 8, 10, 14)

- Validity of published cold flags: 2.5 s of stream time; first table valid to 2.5 s.
- ZEROED: an `rps` series whose latest value is exactly 0 while a topology neighbour
  (same zone, same metric, adjacent component) is > 0. All-zero neighbourhoods are a real
  outage and are not flagged.
- COORDINATION: series whose latest agent/schema version differs from the majority
  (ties go to the lower version).
- DEGRADATION: two-sided CUSUM on lag in ms per series (baseline = mean of first 10
  samples, slack 50, threshold 2000, sums capped at 2 × threshold and halved whenever an
  observation is back inside the slack band); or a canary whose value differs from the
  known value or whose lag exceeds 2 s (held for 3 s).
- Operator dismissals clear a cold bit for a series (bounded to cold bits).
- Cross-signal CORRUPTED (hazard 4): for each configured group of redundant series
  (same quantity measured more than once), members are compared by relative deviation from
  the group median. If any member deviates by more than 0.25, the group is passed to
  `ruvector_perception::detect_boundary` (exact min cut from `ruvector-mincut`) and members
  on the broken-away side (a strict minority) that exceed 0.25 get CORRUPTED. Groups with
  fewer than 3 finite readings are not judged. `MedianDisagreement` is a dependency-free
  fallback behind the same `Disagreement` trait.
- ruVector is a git dependency of `plausibility-memory` pinned to commit
  `36563ffdc72bccdfcc7560093b5bf740e5bcc9fe` (ADR 10). The hot path does not depend on it.
  Each ADR 10 trait (`Topology`, `Coherence`, `Disagreement`, `Drift`, `Clusterer`, state
  memory, `Gate`) sits between callers and the implementation.

## 12. Control and model filters (choices; ADRs 13, 15)

Control-hazard bits: 0 not_provided, 1 unsafe, 2 too_early, 3 too_late, 4 wrong_sequence,
5 stopped_too_soon, 6 applied_too_long, 7 conflict, 8 coordination, 9 degradation; bit 10
`ESCALATE` marks the escalate policy. Gate: deny on wrong_sequence, applied_too_long, conflict,
too_late, or blast radius above limit; hold on low signal confidence (hold/fallback/escalate
policies), too_early and coordination; otherwise allow. Receipts are an FNV-1a hash chain.

Model-hazard bits: 0 mismatch, 1 missing_inputs, 2 missing_updates, 3 too_rapid,
4 infrequent, 5 delayed, 6 coordination, 7 degradation. Mismatch when the observed relative
change moves less than 25% of the declared magnitude in the declared direction by the
deadline; samples below confidence 128 are ignored. Prediction error (‰) feeds a CUSUM
(baseline 3, slack 100, threshold 1500). Infrequent after more than 5 system changes since
the last revision. Learned effects need 3 action/outcome pairs and are marked `learned`.

## 13. What is not done, and why

- **Lean model (ADR 9):** not written. No Lean toolchain is installed here, and an
  unchecked model would not be a tie-breaker. The properties ADR 9 lists are instead
  property-tested in Rust (`crates/plausibility-core/tests/hot_path.rs`): accounting,
  no hidden hazards, determinism, confidence = f(flags), reserved bits zero, suppressed = count − 1.
- **Kani:** excluded by the task. **loom:** the core has no concurrency; the table swap is a
  pointer replacement under the caller's synchronisation (`Arc` in Rust, a mutex in the Go
  processor), so there was nothing for loom to explore yet. Go runs under `-race`.
- **Collector integration:** `go/processor` uses an OTLP-shaped model of its own instead of
  `pdata`, so the module builds offline with no dependencies; an `ocb` build, Prometheus and
  Grafana validation (ADR 11) are not included.
- **`plausibility-ffi`** (C ABI) is included: `pl_filter_new/free`, `pl_observe_batch`,
  `pl_tick`, `pl_flush`, `pl_drain` (records are queued in the handle, never lost),
  `pl_overflow_series`; header in `crates/plausibility-ffi/include/plausibility.h`.
  `plausibility-otel` is not included.
- **Visualisation:** a self-contained HTML page per recorded run, not the WebSocket live server.
- **Differential scale:** the scripts default to 2 000 random streams, not 10 million.

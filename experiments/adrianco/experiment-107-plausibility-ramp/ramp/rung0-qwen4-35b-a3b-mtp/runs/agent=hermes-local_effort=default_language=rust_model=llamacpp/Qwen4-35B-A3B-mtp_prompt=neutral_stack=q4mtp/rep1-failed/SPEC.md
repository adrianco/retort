# Plausibility hot-path specification (SPEC)

Version 1 · 14 December 2026

This document is the complete, implementation-binding specification of the
Plausibility hot path. `docs/PRFAQ.md`, `docs/DESIGN.md` and the ADRs in
`docs/adr/` are the design record; where they leave a detail open, the choice
made here is recorded in §12 (Choices log) and MUST be applied identically in
every implementation (`plausibility-core` in Rust, `go/core` in Go, and the
executable model in `spec/lean/` / `plausibility-spec/`).

Anything not written down here is not part of format version 1.

---

## 1. Verdict wire format (ADR 2)

A verdict is a fixed **16-byte little-endian** record. Field order on the wire
is fixed:

| Offset | Size | Field              | Type | Meaning                                        |
|--------|------|--------------------|------|------------------------------------------------|
| 0      | 1    | confidence         | u8   | 0..255, how far the sample should be trusted   |
| 1      | 1    | action             | u8   | see §3.2                                       |
| 2      | 2    | flags              | u16  | bit field, see §3.1 (little-endian)            |
| 4      | 4    | suppressed         | u32  | samples this record stands for beyond itself   |
| 8      | 4    | lag_ms             | u32  | event-to-arrival delay in milliseconds         |
| 12     | 1    | format_version     | u8   | always `1` in this specification               |
| 13     | 1    | rung               | u8   | spike-ladder rung, see §5                      |
| 14     | 2    | threshold_version  | u16  | version of the threshold table in force        |

`format_version`, `rung` and `threshold_version` occupy DESIGN.md's 4-byte
`reserved` field (ADR 2).

### 1.1 Flag bits (fixed; identical in every implementation)

One bit per hazard plus `UNCHECKED` and `SUMMARISED`. Bits 12–15 are reserved
and MUST be zero in format version 1.

| Bit  | Name           | Hazard (DESIGN.md numbering)        |
|------|----------------|-------------------------------------|
| 0    | MISSING        | 1. missing updates                  |
| 1    | ZEROED         | 2. zeroed                           |
| 2    | OVERFLOWED     | 3. overflowed                       |
| 3    | CORRUPTED      | 4. corrupted                        |
| 4    | OUT_OF_ORDER   | 5. out of order                     |
| 5    | TOO_RAPID      | 6. updates too rapid                |
| 6    | TOO_INFREQUENT | 7. updates infrequent               |
| 7    | DELAYED        | 8. updates delayed                  |
| 8    | COORDINATION   | 9. coordination problems            |
| 9    | DEGRADATION    | 10. degradation over time           |
| 10   | UNCHECKED      | (not a hazard: cold checks absent)  |
| 11   | SUMMARISED     | (record stands for > 1 sample)      |
| 12–15| —              | reserved, MUST be zero              |

The hot path can set bits 0, 2, 3, 4, 5, 6, 7, 10, 11 directly. Bits 1, 8, 9
are set only from the cold path's published flags (via the threshold table,
§7) or, for bit 3, the hot bounds/step checks below. Bit 3 (CORRUPTED) is
partial: the hot path sets it for structural invalidity; the cold path adds
cross-signal disagreement.

### 1.2 OTLP attribute mapping (ADR 2)

In OTLP the verdict travels as data-point or log-record attributes:

- `plausibility.confidence` (int)
- `plausibility.flags` (int)
- `plausibility.action` (string: `pass`, `annotate`, `dedup`, `summarise`, `sample`)
- `plausibility.suppressed` (int)
- `plausibility.lag_ms` (int)
- `plausibility.rung` (string: `pass`, `dedup`, `summarise`, `sample`)
- `plausibility.threshold_version` (int)

---

## 2. Inputs, arithmetic and value rules (ADR 5)

### 2.1 Sample input

A sample carries:

- `series_id`: u64
- `event_time_ns`: i64 (source clock)
- `arrival_time_ns`: i64 (filter clock, monotonic non-decreasing by driver contract)
- `value`: IEEE binary64
- `seq`: optional u64 (monotonic sequence number when the source provides one)

### 2.2 Integer-only state and arithmetic

- Times, intervals, rates, windows and counts are integers: i64 nanoseconds,
  u32/u64 counts. No floating point appears in any timing or ladder decision.
- EWMA uses a power-of-two shift with **floor** division (§4.8).
- Confidence is computed by **saturating subtraction** of integer penalties.
- All division of integers is floor division (round toward −∞), including for
  negative operands. `div_euclid` by a positive power of two equals an
  arithmetic right shift.
- Window index of a time `t` for window size `w`: `floor_div_euclid(t, w)`
  (Euclidean, so it is well defined for negative times).

### 2.3 The only two value operations

Sample values remain IEEE binary64, but the hot path only **compares,
classifies and bit-compares** them, with exactly two arithmetic operations
allowed (ADR 5):

1. the subtraction `value - last_value` in the `max_step` check (§4.6);
2. the running `sum` in summaries (§5.4).

Both are single IEEE 754 operations with no fusion, hence deterministic and
bit-identical across Rust, Go and the Lean `Float` instance. Implementations
MUST NOT fuse (`x*y+z`), and MUST NOT use transcendental functions
(`log`, `exp`, `sqrt`, …) anywhere in verdict computation. The summary sketch
indexes buckets from the float's exponent and top magnitude bits (§5.5), never
a logarithm.

### 2.4 Value comparison and classification rules

All implementations MUST use these exact rules (they differ subtly between
language runtimes otherwise):

- **NaN detection**: `v != v`.
- **Finite**: not NaN and not ±Inf.
- **Comparison with NaN**: any ordered comparison (`<`, `>`, `<=`, `>=`)
  involving a NaN operand is *false*; equality with NaN is *false*. Checks
  that depend on ordering MUST skip NaN operands per the rule text below.
- **Signed zero**: `+0.0 == -0.0` is true for ordered comparison. Bit
  comparison (`to_bits`) distinguishes them; dedup uses bit comparison (§5.3),
  so `+0.0` and `-0.0` are *not* dedup-equal.
- **min/max in summaries**: NaN-skipping rule — a NaN value never becomes the
  min or the max; the accumulator keeps its previous value. (Rust's
  `f64::max` and Go's `math.Max` differ on NaN operands; the rule above is the
  spec, not either library default.)
- **Bit comparison**: the IEEE 754 binary64 bit pattern (`f64::to_bits` in
  Rust, `math.Float64bits` in Go, `Float.toBits` in Lean). Two values are
  bit-equal iff their patterns are equal (so NaN bit-equal iff same pattern).
- **abs**: by comparison only (`if v < 0 then -v else v`); `-v` is a sign flip,
  not an arithmetic operation.

---

## 3. Verdict semantics

### 3.1 Flags on a verdict

A sample verdict's flags are the OR of:

1. the hazard flags its own checks fired (§4);
2. the series' `cold_flags` from the threshold table, if the cold path is
   valid for that series at the sample's arrival time (§7.3);
3. `UNCHECKED`, iff the cold path is **not** valid for this verdict (§7.4);
4. `SUMMARISED`, iff the record stands for more than one sample (§5).

### 3.2 Action codes

| Value | Name      | Meaning                                            |
|-------|-----------|----------------------------------------------------|
| 0     | PASS      | record emitted individually, no hazard flags       |
| 1     | ANNOTATE  | record emitted individually, hazard flags present  |
| 2     | DEDUP     | sample folded into a run (rung 1)                  |
| 3     | SUMMARISE | sample folded into a window summary (rung 2)       |
| 4     | SAMPLE    | sample kept or dropped by the sampler (rung 3)     |

Rule: `action` is determined by the rung *and* the flags at the moment the
sample is processed:

- rung 0: `ANNOTATE` if any hazard bit (0–9) is set in the sample's flags,
  else `PASS`. (`UNCHECKED` and `SUMMARISED` alone do not change the action.)
- rung 1: `DEDUP`.
- rung 2: `SUMMARISE`.
- rung 3: `SAMPLE` (kept or dropped; dropped samples still receive a verdict
  from `observe`, but emit no record — see §5.6).

Missing-update records generated by `tick` (§4.1) carry `ANNOTATE` (they
always carry the MISSING hazard bit).

### 3.3 Confidence (fixed penalty table, version 1)

Confidence starts at 255 and each set flag bit subtracts its penalty with
saturating subtraction (floor at 0). Penalties (v1 choice, §12):

| Flag           | Penalty |
|----------------|---------|
| MISSING        | 80      |
| ZEROED         | 70      |
| OVERFLOWED     | 70      |
| CORRUPTED      | 90      |
| OUT_OF_ORDER   | 50      |
| TOO_RAPID      | 40      |
| TOO_INFREQUENT | 40      |
| DELAYED        | 50      |
| COORDINATION   | 60      |
| DEGRADATION    | 60      |
| UNCHECKED      | 20      |
| SUMMARISED     | 10      |

`confidence = 255 - min(255, sum of penalties of set bits)` computed with
saturating `u8` arithmetic, bits 0..=11 in ascending order. Confidence is
uncalibrated in version 1 (ADR 2); calibration changes the table, not the
format.

### 3.4 lag_ms

For a sample: `lag_ns = arrival_time_ns - event_time_ns`. If `lag_ns < 0`,
`lag_ms = 0` and the DELAYED check is skipped. Otherwise
`lag_ms = min(lag_ns, u32::MAX as i64) / 1_000_000` (floor division). For run
and summary records: the `lag_ms` of the *last* sample folded in. For missing
records: `0`.

---

## 4. The seven hot-path checks

Hazards 1, 3, 4 (bounds/step part), 5, 6, 7, 8 are decided on the hot path
from a signal's own metadata. Hazards 2, 9, 10 are cold-path (§7).

Per-series configuration comes from the threshold table (§7.1). The
**effective** configuration for a series is the table entry where present,
else the table default:

- `expected_interval_ns` (default 60_000_000_000 = 60 s)
- `min`, `max` (default −∞, +∞)
- `monotonic` (default false)
- `sign` (default 0 = any; +1 = values must be ≥ 0; −1 = values must be ≤ 0)
- `max_step` (default none = check disabled)
- `lag_budget_ns` (default `3 × expected_interval_ns`, saturating)

### 4.0 Check order (fixed; identical in every implementation)

For an arriving sample of a known series, in this exact order, each check may
set its flag; flags OR together:

1. value class (CORRUPTED), 2. bounds (OVERFLOWED), 3. sign (OVERFLOWED),
4. monotonic (OVERFLOWED), 5. max_step (CORRUPTED), 6. out-of-order
(OUT_OF_ORDER), 7. lag (DELAYED), 8. too rapid (TOO_RAPID), 9. too infrequent
(TOO_INFREQUENT).

State updates (last event/arrival/seq/value, EWMA, deadline) happen **after**
all checks, using pre-update state for the checks.

If the value is NaN or ±Inf: check 1 sets CORRUPTED and checks 2–5 are
**skipped** for this sample (ordering on non-finite values is meaningless);
checks 6–9 still run. `last_value` is updated **only** to finite values; a
non-finite sample does not overwrite `last_value`.

### 4.1 MISSING (hazard 1) — staleness deadline, fired by tick

Each series has a staleness deadline:

```
missing_period_ns = missing_factor × expected_interval_ns   (saturating; missing_factor = 3)
deadline_ns       = last_event_time_ns + missing_period_ns  (saturating i64)
```

The deadline is recomputed on every accepted sample (§4.0 state update).

`tick(now_ns)` fires staleness: for every live series with a set deadline, in
ascending internal slot order (§6.2), if `now_ns >= deadline_ns`, emit one
**missing record** for the series and re-arm: `deadline_ns += missing_period_ns`
(at most one firing per series per `tick` call, even if several periods have
elapsed). A missing record's verdict: flags = MISSING | (UNCHECKED per §7.4
evaluated at `now_ns`); action = ANNOTATE; rung = the series' current rung;
suppressed = 0; lag_ms = 0; confidence per §3.3.

A late sample that arrives before the next `tick` simply recomputes the
deadline from its event time; it does not retroactively cancel an already
fired missing record.

`tick` is a control-plane call (the simulator drives it at a fixed cadence;
the Collector processor drives it from a background ticker). Driver contract:
to bound missing-detection latency, `tick` must be called at least once per
`window_ns`.

### 4.2 Bounds (hazard 3, OVERFLOWED)

If the value is finite and (`value < min` or `value > max`) per the effective
config, set OVERFLOWED. Comparison per §2.4.

### 4.3 Sign (hazard 3, OVERFLOWED)

If the value is finite and `sign == +1` and `value < 0`, or `sign == -1` and
`value > 0`, set OVERFLOWED. Zero satisfies both signs.

### 4.4 Monotonic counter reset (hazard 3, OVERFLOWED)

If `monotonic` is set, `last_value` exists (a finite value was seen before),
and the current value is finite, and `value < last_value` (ordered comparison
per §2.4), set OVERFLOWED (counter reset / wrap).

### 4.5 (reserved)

### 4.6 max_step (hazard 4, CORRUPTED)

If `max_step` is configured and both current and `last_value` are finite,
compute `step = value - last_value` (the single allowed subtraction, §2.3) and
`|step|` by sign flip; if `|step| > max_step` (ordered comparison), set
CORRUPTED.

### 4.7 Out of order (hazard 5, OUT_OF_ORDER)

Two independent triggers, OR-ed:

1. **Sequence**: if the sample carries `seq` and the series has a seen `seq`
   and `seq <= last_seq`, set OUT_OF_ORDER. (A repeated sequence number counts
   as out of order.)
2. **Event time**: if the series has a `last_event_time_ns` and
   `event_time_ns < last_event_time_ns`, set OUT_OF_ORDER.

State update: `last_seq = max(last_seq, seq)` when a seq is present (mark
seen); `last_event_time_ns = max(last_event_time_ns, event_time_ns)`.

### 4.8 TOO_RAPID (hazard 6) — windowed counts (ADR 6)

Each series counts arrivals in fixed windows of `window_ns` (default 1 s),
indexed by the arrival time's window index (§2.2). The filter also keeps a
global window count over the same window index (any series' arrival rolls it).

On each arriving sample (after window rollover handling, §5.2):

- `window_count += 1`; if `window_count > budget`, set TOO_RAPID.
- `global_count += 1`; if `global_count > global_budget`, set TOO_RAPID.

`budget` default 100 per series per window; `global_budget` default 10_000.
(The token bucket of DESIGN.md is replaced by windowed counts per ADR 6.)

### 4.9 TOO_INFREQUENT (hazard 7) — interval vs rate estimate

Each series keeps an inter-arrival interval EWMA, `interval_ewma_ns`
(i64), initialised to the effective `expected_interval_ns` at first sight.

On an arriving sample with a previous arrival and `interval =
arrival_time_ns - last_arrival_ns >= 0`: if
`interval > infrequent_factor × interval_ewma_ns` (saturating multiply,
ordered comparison; `infrequent_factor = 3`), set TOO_INFREQUENT.

State update (always, when interval ≥ 0): EWMA with power-of-two shift, floor
division (α = 1/8, shift 3):

```
interval_ewma_ns = interval_ewma_ns + floor_div(interval - interval_ewma_ns, 8)
if interval_ewma_ns < 1 { interval_ewma_ns = 1 }   // clamp degenerate
```

`floor_div(a, 8)` is the arithmetic right shift of a two's-complement i64
(`>> 3` in both Rust and Go). If `interval < 0` (arrival went backwards), no
check fires and the EWMA is not updated; `last_arrival_ns` still takes the
max.

### 4.10 DELAYED (hazard 8) — event-to-arrival lag

Per §3.4: set DELAYED iff `lag_ns >= lag_budget_ns` (effective config;
default `3 × expected_interval_ns`). The budget is inclusive: lag exactly at
the budget is delayed. (Recorded in §12.)

---

## 5. The spike ladder (ADR 6)

### 5.1 Rungs and targets

Four rungs per series: 0 pass, 1 dedup, 2 summarise, 3 sample. Given the
series' arrival count `c` in the current window:

```
target(c) = 0  if c <= budget
          = 1  if c <= 4 × budget
          = 2  if c <= 16 × budget
          = 3  otherwise
```

(all arithmetic u64, saturating).

**Escalation is immediate within a window; de-escalation is at most one rung
per window.** On window rollover (§5.2) the rung drops by exactly one (floor
0); it never drops further until the next rollover, even if the new window's
target is lower.

### 5.2 Window rollover (on arrival)

When a sample arrives whose window index differs from the series' stored
window index (and the series is not being seen for the first time):

1. flush the open structure, if any (open run → run record; open summary →
   summary record), into the pending slot (§5.7);
2. `rung = max(rung − 1, 0)` (de-escalate one);
3. `window_index = arrival window index`; `window_count = 0`.

The global window count rolls over the same way on any series' arrival
(no flushing; just reset `global_count = 0`, `global_window_index = new`).

### 5.3 Rung 1 — dedup: runs

Identical consecutive values collapse to a run: value, count, first and last
timestamp (DESIGN.md). "Identical" means **bit-equal** (§2.4).

At rung 1 every sample enters run handling (no individual sample records are
emitted at rung 1):

- if an open run exists and its `value_bits == sample.value_bits`: extend the
  run (`count += 1`, last event/arrival timestamps, OR the sample's flags into
  `run_flags`, update `last_lag_ms`);
- else: if a run is open, flush it to the pending slot (§5.7), then open a new
  run with this sample (`count = 1`, `flags = sample flags`, first/last = this
  sample's times, `last_lag_ms` = this sample's lag_ms).

A run record: kind `run`; verdict flags = `run_flags | SUMMARISED |
(UNCHECKED per §7.4 as evaluated for each constituent sample — see §7.5)`;
action = DEDUP; `suppressed = count − 1` (saturating u32); `lag_ms` =
`last_lag_ms`; confidence per §3.3 from the OR-ed flags; payload: value,
count, first/last event and arrival times.

Run flush points: value change, window rollover, rung change (any direction,
mid-window), `tick` does **not** flush runs, explicit `flush()` (§5.8) does.

### 5.4 Rung 2 — summarise: window summaries

At rung 2 every sample is folded into the series' open window summary; no
individual sample records are emitted.

Summary accumulator: `count` (all samples, including non-finite ones), `sum`
(the allowed running addition, §2.3 — only finite values are added), `min`,
`max` (NaN-skipping per §2.4, finite values only), `last` (last **finite**
value), first/last arrival times, window boundaries (`window_start_ns =
window_index × window_ns`, `window_end_ns = window_start_ns + window_ns`),
`flags` (OR of all folded samples' flags), `last_lag_ms`, and the sketch
(§5.5).

A summary record: kind `summary`; action = SUMMARISE; `suppressed = count − 1`
(saturating); `lag_ms` = `last_lag_ms`; flags = summary flags | SUMMARISED
(plus per-sample UNCHECKED treatment, §7.5); payload as above plus the sketch.

Summary flush points: window rollover, rung change, explicit `flush()`.

### 5.5 Sketch (bit-indexed buckets, ADR 5)

A fixed array of **64 u32 counters** per open summary (512 bytes would be
excessive per series; exactness of summaries is carried by count/sum/min/max/
last, the sketch is an auxiliary coarse quantile aid — §12). Bucket of a
**finite** value `x` (bits = `x.to_bits()`):

- `sign = bits >> 63` (0 positive, 1 negative)
- `mag = bits & 0x7FFF_FFFF_FFFF_FFFF`
- `top5 = mag >> 58` (the top five bits of the 63-bit magnitude, 0..=31;
  exponent-dominated, monotone non-decreasing in |x|)
- `bucket = sign * 32 + top5` (0..=63; `+0` → 0, `-0` → 32)

NaN is not recorded in the sketch. The mapping is deliberately coarse (it is an
exponent-band histogram, not a 3%-accurate DDSketch); exactness of summaries
comes from count/sum/min/max/last, not the sketch (§12). The sketch is
serialised in corpus records as `[bucket, count]` pairs for non-zero buckets
in ascending bucket order.

### 5.6 Rung 3 — sample

A per-series counter `sample_counter` increments on every sample processed at
rung 3. A sample is **kept** iff `sample_counter % sample_keep == 0`
(`sample_keep` default 16); otherwise it is **dropped** and
`pending_suppressed += 1` (saturating u32).

- Kept samples emit a sample record whose `suppressed` = the accumulated
  `pending_suppressed`, after which `pending_suppressed = 0`. Verdict action
  = SAMPLE; flags = the sample's own flags (dropped samples' flags are *not*
  OR-ed in — suppression visibility is by count, ADR 6). The `Observed.emit`
  flag (§8) is `true` for kept samples.
- Dropped samples emit no record (`Observed.emit` is `false`). `observe` still
  returns their verdict (action SAMPLE, suppressed 0) for
  conformance/differential purposes.

Keyed sampling of related events (by trace id) is a Collector-level concern
(ADR 6) and is specified there, not here.

### 5.7 Pending slot

Each `observe` call can produce at most one deferred record (run or summary
flush), because at most one structure (run XOR summary) is open at any time
and every rung/rollover transition flushes before opening another. Deferred
records are stashed in a single pending slot; the caller drains it with
`take_pending()` after each `observe`. If the slot is ever occupied when a new
deferred record is produced (unreachable in v1; asserted in debug builds), the
old record is replaced, a `pending_overflow` counter increments, and the
replaced record is **not** lost silently — it is counted. (Recorded in §12.)

### 5.8 flush()

`flush()` drains, in ascending internal slot order (§6.2), every open summary
and run (a series can have at most one), emitting their records, and clears
them. It does not change rungs or window state. It does not fire missing
records (that is `tick`).

---

## 6. State, cardinality, determinism

### 6.1 Per-series state (fixed struct)

```
window_index: i64, window_count: u32, rung: u8,
sample_counter: u64, pending_suppressed: u32,
last_event_time_ns: i64 (i64::MIN = none), last_arrival_ns: i64 (MIN = none),
seq_seen: bool, last_seq: u64,
has_value: bool, last_value: f64,
interval_ewma_ns: i64,
deadline_ns: i64 (MIN = none),
open_run: Option<RunState>, open_summary: Option<SummaryState>,
```

`RunState { value_bits: u64, count: u32, first_event_ns, last_event_ns,
first_arrival_ns, last_arrival_ns: i64, flags: u16, last_lag_ms: u32 }`

`SummaryState { count: u32, sum: f64, min: f64, max: f64, last: f64,
first_arrival_ns, last_arrival_ns, window_start_ns, window_end_ns: i64,
flags: u16, last_lag_ms: u32, sketch: [u32; 64] }`

All fixed-size; the struct is allocated once per series in the pre-allocated
table. No per-sample allocation anywhere in `observe`.

### 6.2 Series table (bounded, deterministic)

Fixed-capacity table sized at construction (`max_series`, ADR 7):

- capacity = `max_series` (exact; no headroom in v1, §12);
- slot for a series id: `splitmix64_final(series_id) % capacity`, linear
  probing on collision;
- `splitmix64_final(x)`: with wrapping u64 arithmetic,
  `z = x + 0x9E3779B97F4A7C15; z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9;
  z = (z ^ (z >> 27)) * 0x94D049BB133111EB; z ^ (z >> 31)`;
- iteration order (tick, flush, metrics dumps) is **ascending slot index** —
  this is part of the observable contract and identical in every
  implementation;
- no eviction in v1: once `len == max_series`, every new series id is
  over-cap.

### 6.3 Over-cap series (fail open, ADR 7)

A sample whose series id is not in the table and which cannot be inserted
(table full): the sample **passes through** with a verdict of flags =
UNCHECKED (always, regardless of cold-path validity — there is no state to
judge), confidence = 255 − 20 = 235, action = PASS (no hazard bits), rung 0,
suppressed 0, lag_ms computed from the sample's own times (§3.4),
threshold_version stamped. A counter `over_cap_samples` records it. No state
is created.

### 6.4 Metrics (heartbeat, ADR 7)

The filter exposes a counters struct (copyable, no allocation to read):
`samples_observed`, `over_cap_samples`, `pending_overflow`,
`records_sample`, `records_run`, `records_summary`, `records_missing`,
`samples_dropped_by_sampler`, `global_window_count`. The Collector processor
exports these as ordinary metrics; the simulator records them for the
filter-health view.

---

## 7. Threshold table and cold-path interface (ADR 8)

### 7.1 Table contents

An immutable, versioned table published by the cold path (or constructed with
defaults at startup):

```
ThresholdTable {
  version: u16,
  window_ns: u64 = 1_000_000_000,
  budget: u32 = 100,
  global_budget: u32 = 10_000,
  sample_keep: u32 = 16,
  missing_factor: u32 = 3,
  infrequent_factor: u32 = 3,
  cold_valid: bool = false,          // cold path reachable & results fresh
  default_expected_interval_ns: u64 = 60_000_000_000,
  series: map series_id -> SeriesEntry
}
SeriesEntry {
  expected_interval_ns: Option<u64>,
  min: Option<f64>, max: Option<f64>,
  monotonic: Option<bool>,
  sign: Option<i8>,
  max_step: Option<f64>,
  lag_budget_ns: Option<u64>,
  cold_flags: u16,                   // hazards the cold path asserts
  cold_valid_until_ns: i64,          // i64::MIN = never valid
}
```

The table is swapped atomically as a whole (immutable snapshots; the hot path
reads through an atomic pointer / Arc swap, ADR 8). Verdicts stamp
`threshold_version = table.version`, which together with the input stream
makes any verdict reproducible (DESIGN.md, deterministic replay).

### 7.2 Lookup

Effective per-series config = table entry fields where `Some`, else the
table-wide defaults (§4). Lookup is by exact series id; the table is immutable
per version so lookups are lock-free.

### 7.3 Cold flags

If `table.cold_valid` is true, the sample's arrival time `t` satisfies
`t < series_entry.cold_valid_until_ns`, and the series has an entry, then the
entry's `cold_flags` are OR-ed into the sample's flags.

### 7.4 UNCHECKED (ADR 7)

A verdict carries UNCHECKED iff the cold path is **not** valid for it:
`!table.cold_valid`, or the series has no entry, or
`arrival_time_ns >= cold_valid_until_ns`. For records generated by `tick`
(missing records), validity is evaluated against the tick's `now_ns`. For
over-cap series (§6.3), UNCHECKED is always set. Consumers MUST treat
UNCHECKED as "unknown", not "fine" (ADR 7).

### 7.5 Merged records and UNCHECKED

Run/summary records OR in the per-sample flags **as computed for each
constituent sample** (including each sample's own UNCHECKED/cold treatment at
its arrival time), plus SUMMARISED. They do not re-evaluate cold validity at
flush time.

### 7.6 Downstream (hot → cold)

The hot path copies micro-batches of output records into a bounded ring; when
full, the oldest batch is dropped and counted (ADR 8). The batch exporter
sends them to the cold-path service (`plausibility-memory`), in-process for
the Rust demo, over gRPC in deployment. The ring and exporter live outside
`plausibility-core` (the core stays dependency-free); the reference
implementation is in `plausibility-memory`.

---

## 8. API contract (observe / tick / flush)

```
Filter::new(config, table) -> Filter          // allocates the series table
Filter::observe(&mut self, &Sample) -> Observed // per-sample; NEVER allocates
// Observed { verdict: Verdict, emit: bool }
//   verdict is returned for EVERY sample (conformance/differential);
//   emit is true iff an individual sample record should be emitted:
//   rung 0 (pass/annotate), or rung 3 kept. False at rung 1/2 (folded) and
//   rung 3 dropped.
Filter::take_pending(&mut self) -> Option<Record>  // deferred run/summary record
Filter::tick(&mut self, now_ns: i64) -> Vec<Record> // missing records (slot order)
Filter::flush(&mut self) -> Vec<Record>        // open runs/summaries (slot order)
Filter::metrics(&self) -> Counters             // copy
```

Driver contract for record emission (used by the corpus driver, the
simulator, the Go processor and the differential harness — identical in all
of them):

For each input event in order:

- `sample`: `o = observe(s)`; then if `take_pending()` is `Some(r)`, emit `r`
  **first**, then, if `o.emit`, emit a sample record carrying `o.verdict` and
  the sample's payload. (DEDUP/SUMMARISE verdicts and dropped samples emit no
  per-sample record; their evidence travels in the run/summary records or in
  the suppressed counts.)
- `tick(now)`: emit every returned record in order.
- `flush`: emit every returned record in order.

An input stream ends with a `flush` event. The complete record stream is the
deterministic output used for the golden corpus and differential testing.

---

## 9. Corpus format (ADR 4)

JSON Lines. Values are encoded as JSON numbers, or the strings `"NaN"`,
`"+Inf"`, `"-Inf"`; readers MUST round any number form correctly to the
nearest double (parse the number's text directly to binary64 — Rust
`f64::from_str`, Go `strconv.ParseFloat(s, 64)`, Lean `Float.ofString` —
never via an intermediate wider type). Integers above 2^53 (series ids) are
encoded as decimal **strings**. f64 comparison in verifiers is by bit pattern,
all NaNs equal.

### 9.1 Input stream (`input.jsonl`)

```
{"type":"sample","series_id":"18446744073709551615","event_time_ns":1000,"arrival_time_ns":1000,"value":1.5,"seq":7}
{"type":"sample","series_id":"5","event_time_ns":2000,"arrival_time_ns":2000,"value":"NaN"}
{"type":"tick","now_ns":3000}
{"type":"flush","now_ns":9000}
```

- `series_id`: decimal string (u64).
- `value`: JSON number or `"NaN"` / `"+Inf"` / `"-Inf"`.
- `seq`: optional non-negative integer (number, or decimal string above 2^53).
- `tick` / `flush`: `now_ns` integer (flush's `now_ns` is recorded for
  reproducibility but `flush()` itself takes no time argument).
- Field order within a line is not significant; unknown fields MUST be
  rejected by strict readers (the corpus is closed: only the fields above).

### 9.2 Expected output (`expected.jsonl`)

One line per emitted record, in emission order:

```
{"kind":"sample","series_id":"5","verdict":{"confidence":235,"action":"pass","flags":2048,"suppressed":0,"lag_ms":0,"format_version":1,"rung":0,"threshold_version":1},"value":1.5,"event_time_ns":1000,"arrival_time_ns":1000,"seq":7}
{"kind":"run","series_id":"5","verdict":{...},"value":1.5,"count":3,"first_event_ns":100,"last_event_ns":300,"first_arrival_ns":100,"last_arrival_ns":300}
{"kind":"summary","series_id":"5","verdict":{...},"count":50,"sum":123.5,"min":0.0,"max":9.0,"last":4.0,"window_start_ns":0,"window_end_ns":1000000000,"first_arrival_ns":10,"last_arrival_ns":999,"sketch":[[3,2],[7,1]]}
{"kind":"missing","series_id":"5","verdict":{...},"deadline_ns":1234}
```

- `verdict.action` is the string name (§3.2); `flags` is the integer; all
  other verdict fields as in §1.
- `value` encodings as in §9. `sum`/`min`/`max`/`last` likewise.
- `sketch`: array of `[bucket, count]`, non-zero buckets, ascending.
- A missing record's `deadline_ns` is the deadline that fired (before
  re-arm).

### 9.3 Threshold table (`table.json`)

The table in force for a corpus directory, serialised per §7.1 (f64 fields as
JSON numbers or the special strings; `null` for `None`). Every implementation
must load it identically.

### 9.4 Manifest (checked in; ADR 4)

Recorded inputs/expected outputs are too large for git, so
`corpus/manifest.json` carries one row per scenario and seed:

```
{"scenario":"scenarios/clean-run.toml","seed":1,"scenario_sha256":"...","input_sha256":"...","expected_sha256":"...","records":1234}
```

- `scripts/verify-corpus.sh` (and `plausibility-spec corpus verify`)
  regenerates every row from the scenario + seed, fails if two generations
  differ or any hash changed, then runs each implementation against it.
- `plausibility-spec corpus update` rewrites the manifest; a changed row must
  be explained by a spec, simulator or scenario change in the same commit.
- Generation determinism (ADR 12): same scenario file + seed ⇒ byte-identical
  `input.jsonl` and `expected.jsonl` on any platform.

The generator for `expected.jsonl` is the executable model (ADR 4 names the
Lean model; see §12 for the status of that substitution in this build).

---

## 10. Simulator and scoring (ADR 12)

- Crate `plausibility-sim`: discrete-event simulation over integer-nanosecond
  time with a priority queue ordered by `(time, sequence)`.
- Own PRNG: SplitMix64-seeded xoshiro256**, implemented in-crate (not the
  `rand` crate), so streams never change with a dependency upgrade. Noise
  distributions derived from it with integer-safe code paths.
- Model system: customer load, API, fraud gateway, payment service replicated
  across zones a, b, c; observability path (agent, gateway); controllers
  (autoscaler, AI SRE agent, operator) that emit actions and declare control
  contracts. Diurnal load, retries and timeouts produce correlated metrics.
- One injector per hazard, applied to a signal selector for an interval; every
  injection written to the ground-truth log with hazard, signals and interval.
- Scenarios: TOML files in `scenarios/` naming seed, duration, load and
  injections.
- Outputs: hot-path input stream (JSON Lines, §9), ground truth (JSON Lines),
  score report; OTLP-to-file rendering of the verdicted stream.
- Topology: the simulator declares the topology it generates (closed
  DESIGN.md open question 2 for v1); the cold path consumes it.

### 10.1 Scoring rules (part of the detection specification; ADR 12)

- A hazard injection counts as **detected** if a record for an affected signal
  carries the hazard's flag with record time within
  `[injection_start, injection_end + grace]`, where
  `grace = 3 × max(expected_interval_ns of the injection's series)`.
- A record accounts for `1 + suppressed` samples; a missing record counts as
  one.
- A record's time: arrival for `sample`; the first-to-last arrival span for
  `run` and `summary` (detection = span intersects the window); the deadline
  for `missing`.
- **False-positive rate**: flagged samples on series with no active injection
  (including its grace period) divided by all samples on such series, where
  each record contributes `1 + suppressed` samples. A record is "flagged" if
  any hazard bit (0–9) is set.
- Injections marked `derived` (e.g. the backlog burst following a delay) are
  scored as exclusions from the false-positive count, not as detection
  targets.
- Release targets (PRFAQ): ≥ 95% detection per hot-path hazard, ≥ 80% for
  cold-path hazards, clean-run false positives ≤ 0.1% of samples.

---

## 11. Control contract, control filter, model filter (ADRs 13, 15)

Summarised here because they share the verdict vocabulary; the normative
documents are ADR 13/15 and `schemas/control-contract.schema.json`.

### 11.1 Control-hazard flag bits (decision records; separate namespace)

The control filter returns allow/hold/deny with a flag per **control** hazard
(not the sensor hazard bits above):

| Bit | Name             | Check (DESIGN.md control table)                      |
|-----|------------------|------------------------------------------------------|
| 0   | NOT_PROVIDED     | trigger fired, no expected action within deadline    |
| 1   | UNSAFE_ACTION    | blast radius above limit, or low-confidence signals  |
| 2   | TOO_EARLY        | action before target readiness precondition          |
| 3   | TOO_LATE         | action after the useful window                       |
| 4   | WRONG_SEQUENCE   | order differs from runbook / past success            |
| 5   | STOPPED_TOO_SOON | declared effect not present when action ends         |
| 6   | APPLIED_TOO_LONG | repeat count or duration beyond cap                  |
| 7   | CONFLICTS        | two controllers, one target, opposite directions     |
| 8   | COORDINATION     | controllers from different versions/plans            |
| 9   | DEGRADATION      | runbooks/tools not exercised recently; canaries fail |

Decisions: 0 = allow (permit), 1 = hold (defer), 2 = deny. Each decision gets
a hash-chained receipt (v1 stand-in for mcp-gate's signed receipt: SHA-256
chain over the canonical decision JSON with a keyed finaliser, §12).

### 11.2 Model-hazard flag bits (model-filter records; separate namespace)

| Bit | Name             | Check (ADR 15)                                        |
|-----|------------------|-------------------------------------------------------|
| 0   | MISMATCH         | expected effect ≠ observed change                     |
| 1   | MISSING_INPUTS   | contract signal absent or low-confidence              |
| 2   | MISSING_UPDATES  | system changed, model did not                         |
| 3   | TOO_RAPID        | contract changing faster than effects are visible     |
| 4   | TOO_INFREQUENT   | many system changes since model last revised          |
| 5   | DELAYED          | controller view lags beyond its time constant         |
| 6   | COORDINATION     | controllers of one target hold different versions     |
| 7   | DEGRADATION      | prediction error trending upward (CUSUM)              |

Verdict-weighted observation: samples with confidence < 128
(`CONFIDENCE_GATE`, §12) are excluded from effect observation.

---

## 12. Choices log

Every point where the design documents leave a detail open, the value chosen
for version 1. These are applied identically in every implementation.

1. **Flag bit assignment**: §1.1 (hazard order = DESIGN.md hazard numbering).
2. **Penalty table**: §3.3.
3. **Action rule**: §3.2 (ANNOTATE iff hazard bits 0–9 set at rung 0;
   missing records are ANNOTATE).
4. **DELAYED boundary**: inclusive — `lag_ns >= lag_budget_ns` fires (§4.10).
5. **Out-of-order sequence rule**: `seq <= last_seq` fires (a repeat counts);
   event-time rule is `<` (§4.7).
6. **Defaults**: window_ns 1 s; budget 100; global_budget 10 000; sample_keep
   16; missing_factor 3; infrequent_factor 3; EWMA shift 3 (α = 1/8);
   default expected_interval_ns 60 s; default lag budget 3 × expected
   interval; rung targets 1×/4×/16× (§5.1).
7. **Sketch**: 64 u32 bit-indexed buckets (`sign*32 + top5 magnitude bits`),
   §5.5; coarse by design, exactness carried by count/sum/min/max/last.
8. **Series table**: capacity == max_series exactly, splitmix64 finaliser +
   linear probing, no eviction, ascending-slot iteration is observable
   contract (§6.2). Sharding (DESIGN.md) is a deployment concern; the v1
   reference core is single-writer.
9. **Cold/UNCHECKED semantics**: §7.3–7.5. Without a cold path every verdict
   carries UNCHECKED (PRFAQ: "those hazards are marked unchecked and
   everything else works").
10. **Pending slot**: single deferred record per observe, replacement counted
    (§5.7).
11. **Corpus generator**: ADR 4 names the Lean model as the producer of
    `expected.jsonl`. In this build the Lean toolchain is present
    (Lean 4.36) and `spec/lean/` holds the model, but the corpus pipeline is
    wired to `plausibility-spec` — an executable model written directly from
    this document, deliberately independent of `plausibility-core` — as the
    interim tie-breaker, with the Lean executable selectable once its build is
    proven in CI. Both are "the model"; ADR 9's tie-breaker role is unchanged.
    (Recorded here because ADR 4/9 name Lean specifically.)
12. **Cold-path dependency**: ADR 10 pins ruVector crates behind traits. This
    build implements those traits (`Topology`, `Coherence`, `Absence`,
    `Forecast`, `Clusterer`, `Gate`, `Drift`) with dependency-free local
    adapters in `plausibility-memory`, so the workspace builds hermetically;
    the ruVector git dependency (pinned `36563ff`) is wired behind the same
    traits when network/build conditions allow. No ruVector code is on the hot
    path (hard constraint, ADR 10).
13. **Control-filter receipts**: v1 uses a SHA-256 hash chain with a keyed
    finaliser as a stand-in for mcp-gate's Ed25519 receipts; the receipt
    format is versioned so the real signature can replace the stand-in
    (§11.1).
14. **CONFIDENCE_GATE** for model-filter effect observation: 128 (§11.2).
15. **Operator-feedback bounds**: per-series confidence offset published in
    the table, clamped to ±32 confidence points (ADR 14: "bounded limits").
16. **Canary value match**: observed canary value matches expected within
    `max(1e-6, 0.005 × |expected|)` (ADR 14).
17. **Simulator cadence**: `tick` every `window_ns` of simulated time plus at
    scenario end; scenarios ship with injection durations ≥ 5 s so grace
    periods cover detection.
18. **Log template mining (Drain) and near-duplicate clustering of log
    templates**: the hot-path dedup in v1 is exact bit-equality on metric
    values (DESIGN.md rung 2). Template fingerprinting for logs is specified
    for the Collector processor and the cold path's `Clusterer`; it is not
    part of the hot-path verdict contract in v1.
19. **`max_series` default** for `Config::default()`: 65 536; the simulator
    and tests pass smaller values.
20. **Differential scale**: ADR 4 requires ≥ 10 M streams per release; this
    build's harness runs a configurable number (default 2 000 streams × up to
    400 samples in CI) and the release script scales it up. The generator is
    the same; only the count differs.

---

## 13. Invariants (proved in the model, property-tested in code)

These are the invariants ADR 9 names. They are property-tested in
`plausibility-core` and `go/core` and modelled in `spec/lean/`:

1. **Accounting / no hidden samples**: for every series, over any complete
   run (all streams flushed), `Σ (1 + suppressed)` over emitted
   sample/run/summary records equals the number of samples observed for that
   series (missing records contribute 0; over-cap samples are counted in
   `over_cap_samples` and still emit pass-through records, so they are inside
   the sum).
2. **Fail open**: `observe` always returns a verdict; it never panics, never
   blocks, never drops a sample without counting it; over-cap ⇒ UNCHECKED.
3. **Determinism**: same input stream + same table version ⇒ byte-identical
   record stream (integer arithmetic, fixed iteration orders, no dependence
   on hash seeds or platform float behaviour beyond the two allowed value
   operations).
4. **Flag soundness**: a hazard flag is set on a record only if a check whose
   predicate held fired for one of the samples the record stands for.
5. **Flag completeness / no hidden hazards**: every hazard predicate that held
   for a sample appears in the flags of some record the sample contributed
   to (run/summary OR-in, §7.5).
6. **Summary exactness**: a summary record's `count` equals the number of
   samples folded in and its `sum` equals the IEEE sum of the folded finite
   values in arrival order.
7. **Reserved bits zero**: bits 12–15 of every emitted verdict are zero
   (format version 1).
8. **Ladder monotone de-escalation**: a series' rung decreases by at most one
   per window rollover.
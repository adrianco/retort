# Plausibility hot-path specification, format version 1

This is the prose specification. `plausibility-core` (Rust), `go/core` (Go) and
`spec/lean` (Lean) implement it; the golden corpus (`corpus/manifest.tsv`)
pins the behaviour. Where DESIGN.md leaves a value open, the choice is recorded here.
ADRs override DESIGN.md; this file records only the choices the documents left open.

## 1. Verdict (ADR 2)

16 bytes, little-endian: `confidence u8 | action u8 | flags u16 | suppressed u32 | lag_ms u32 | format_version u8 | rung u8 | threshold_version u16`.
`format_version` = 1. Bits 12 to 15 of `flags` MUST be zero.

### Flag bits (chosen)

| Bit | Name | Hazard | Decided by |
| --- | --- | --- | --- |
| 0 | MISSING | 1 | hot |
| 1 | ZEROED | 2 | cold |
| 2 | OVERFLOWED | 3 | hot |
| 3 | CORRUPTED | 4 | hot (bounds, step, non-finite) + cold |
| 4 | OUT_OF_ORDER | 5 | hot |
| 5 | TOO_RAPID | 6 | hot |
| 6 | TOO_INFREQUENT | 7 | hot |
| 7 | DELAYED | 8 | hot |
| 8 | COORDINATION | 9 | cold |
| 9 | DEGRADATION | 10 | cold |
| 10 | UNCHECKED | | |
| 11 | SUMMARISED | | |

Cold flags are 1, 3, 8, 9 (`COLD_MASK`); the cold path may only publish those bits.
The seven hot-path checks are hazards 1, 3, 4 (bounds), 5, 6, 7, 8.

### Action codes
0 pass, 1 annotate (any hazard flag set at rung 0, or an unchecked/missing record), 2 dedup, 3 summarise, 4 sample.
`rung` is the ladder rung (0 pass, 1 dedup, 2 summarise, 3 sample) in force for the record.

### Confidence (uncalibrated)
`confidence = 255 - sum(penalty[bit])` saturating at 0. Penalties by bit 0..11:
`200, 200, 160, 180, 60, 40, 60, 80, 100, 80, 64, 0`.

### `lag_ms`
`max(0, a - t) / 1_000_000` truncated, saturated to u32. For a run/summary it is the largest lag among the samples it covers; for `missing` it is 0.

## 2. Input and time
A sample is `(series u64, t i64 ns event time, a i64 ns arrival time, seq optional u64, value f64, counter bool)`.
Stream time is the arrival time `a`; `tick(now)` advances it with no sample. All time arithmetic is
saturating i64; windows are `floor(a / window_ns)` (floor division).

## 3. State and bounded memory (ADR 7)
`max_series` entries are allocated at construction (dense insertion-ordered array plus an open-addressing
index of size `nextpow2(2*max_series)`, slot `((id * 0x9E3779B97F4A7C15) mod 2^64) >> 32`, linear probing).
A new series beyond the cap yields one `sample` record with flags `UNCHECKED` (plus `TOO_RAPID` if the global
budget is exceeded), action annotate, rung 0, and increments `unchecked_series`.
Series are visited by `tick` and `flush` in insertion order.

## 4. Per-sample checks (in this order)
Let `last_*` be the state of the series before the sample.

1. **OUT_OF_ORDER** (5): there is a previous sample and (`t < last_t` or both sequences exist and `seq <= last_seq`).
   An out-of-order sample does not advance `last_t` or `last_seq`.
2. **MISSING** (1, from sequence gap): both sequences exist, `seq > last_seq + 1` (and not out of order).
3. **TOO_INFREQUENT** (7): in order, there is a previous sample and `t - last_t > max_interval_ns`.
4. **DELAYED** (8): `a - t > max_lag_ns`.
5. **CORRUPTED** (4): value is NaN or infinite; or the previous finite value exists and `|v - last_v| > max_step`
   (one IEEE subtraction). `-0.0` is a normal value.
6. **OVERFLOWED** (3): finite and `v < min_value` or `v > max_value`; or `counter` and `v < last_v` (reset or wrap).
   `last_v` is updated to every finite value.
7. **TOO_RAPID** (6): the series' arrival count in the current window (including this sample) `> budget`, or the global
   window count `> global_budget`.
8. **Cold flags** (when `cold_enabled`): if `a < cold_until` for the series, OR in its published `cold_flags & COLD_MASK`;
   otherwise set UNCHECKED (ADR 7/8: never "passed"). Without `cold_enabled` neither happens (agent mode).

Staleness (MISSING from `tick`): once `now - last_a > stale_ns` for a series that has had a sample, one `missing`
record is emitted (flag MISSING, action annotate, `a` = `last_a + stale_ns`, value/sum/min/max NaN). It is re-armed by the next sample.

## 5. Spike ladder (ADR 6)
Per series count of arrivals in the window. Target rung for count `c`: `0` if `c <= budget`, `1` if `<= 4*budget`, `2` if `<= 16*budget`, else `3`.
Escalation to the target is immediate. When a sample arrives in a later window than the series' last one:
the pending run/summary is flushed, the rung falls by one if the previous window's target was lower than the rung
(and by one more for each additional elapsed window, at most 3 more), and the count resets.
`tick` flushes run/summary accumulators whose window has ended.

Dispositions (accumulator `acc` holds count, sum, min, max, last value, first/last t, last a, OR-ed flags, max lag):
* rung 0: emit a `sample` record.
* rung 1 (dedup): if a run is open and the value is bit-identical, absorb the sample (no output). Otherwise flush any open run, emit a `sample` record, and open a run for that value.
* rung 2 (summarise): absorb into a summary; flushed on window end or rung change.
* rung 3 (sample): a per-series counter increments; every `sample_keep`-th sample is emitted as a `sample` record with `suppressed` = number dropped since the previous kept one and the dropped samples' flags OR-ed in; the others are absorbed. A leftover drop accumulator is flushed as a `summary` record (action 4).
Changing rung flushes an accumulator of a different mode first. `flush` (end of stream) emits all pending accumulators.

Run/summary/drop records: `suppressed = n - 1`, `count = n` (n absorbed samples), flags = OR of the absorbed samples' flags | SUMMARISED,
`sum`/`min`/`max` over the absorbed values (first value initialises; later values `sum + v`, `<`, `>`), `value` = run value or last value,
`t_first`/`t` first and last event time, `a` last arrival. A kept sample that stands for dropped ones also carries SUMMARISED.
A record always accounts for `1 + suppressed` samples, except `missing` (one, not a sample).
**Accounting invariant:** after `flush`, the sum over non-missing records of `1 + suppressed` equals the number of samples observed (below 2^32 per record).

## 6. Defaults (`Config::default`)
`max_series 1024, window 1 s, budget 10, global_budget 1000, sample_keep 10, max_interval 3 s, stale 3 s, max_lag 2 s, min_value 0, max_value 1e9, max_step 1e6, threshold_version 1, cold_enabled false`.

## 7. Corpus format (ADR 4)
`input.jsonl`: first line `{"config":{...}}` (omitted keys use defaults), then `{"series":"<u64>","t":..,"a":..,["seq":..,]"v":<num|"NaN"|"+Inf"|"-Inf">,"counter":bool}` and `{"tick":<ns>}` lines.
`expected.jsonl`: one object per record: `kind, series, t_first, t, a, value, count, sum, min, max, v{verdict fields}`; compared field by field, f64 by bit pattern with all NaNs equal.

## 8. Deviations and open items (honest list)
* The ADR says `expected.jsonl` comes from the Lean model. The Lean executable (`spec/lean`) covers verdict encoding, confidence and ladder rung rules only; the full state machine in Lean is **not done**, so the Rust core generates `expected.jsonl` and Go is checked against it. The differential harness (`scripts/diff.sh`) runs thousands, not 10 million, of streams.
* The summary has exact count/sum/min/max/last but no quantile sketch yet (ADR 5 sketch is open).
* Per-series threshold overrides and the lock-free table swap/ring (ADR 8) are not implemented; `set_cold` is the cold-path hook and thresholds are global. loom checks are therefore absent. Kani is deliberately not used.
* Hazards 2, 9 and 10 (and the cross-signal half of 4) are only reachable through cold flags; the simulator scores them as undetected by the hot path.

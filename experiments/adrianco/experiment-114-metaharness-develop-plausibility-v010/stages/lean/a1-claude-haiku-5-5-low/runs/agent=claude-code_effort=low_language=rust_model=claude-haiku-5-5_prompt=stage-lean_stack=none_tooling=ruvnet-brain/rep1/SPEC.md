# Plausibility hot-path specification (version 1)

Status: written for milestones 1 and 2 of TASK.md. This is the prose specification the
Rust reference (`crates/plausibility-core`) implements. ADRs 2, 5, 6, 7, 20 govern where
they apply; this document fixes every value the ADRs left open (flag bits, penalties,
threshold defaults, JSON encodings). Where this file and an ADR disagree, the ADR wins and
this file must be amended.

The Go port (ADR 3, `go/core`) reproduces the golden corpus, and the Lean model (ADR 9, `spec/lean`) reproduces it bit for bit.
`corpus/*/expected.jsonl` is produced by the Rust reference, and the Lean model is checked against it by `spec/lean/scripts/check_corpus.py`.

## 1. Verdict (16 bytes, ADR 2)

Little-endian, in this field order:

| Offset | Size | Field | Meaning |
| --- | --- | --- | --- |
| 0 | u8 | `confidence` | 255 minus the saturating sum of the penalties of the set flags (table in section 3) |
| 1 | u8 | `action` | 0 pass, 1 annotate, 2 dedup (run record), 3 summarise (summary record), 4 sample (kept sample under sampling) |
| 2 | u16 | `flags` | hazard bits, section 2 |
| 4 | u32 | `suppressed` | samples this record stands for beyond itself (saturating) |
| 8 | u32 | `lag_ms` | `max(0, arrival - event)` in whole ms, saturating at `u32::MAX`; for runs and summaries the maximum over the samples |
| 12 | u8 | `format_version` | 1 |
| 13 | u8 | `rung` | ladder rung of the series when the record is emitted (0 pass, 1 dedup, 2 summarise, 3 sample) |
| 14 | u16 | `threshold_version` | version of the threshold table in force when the record is emitted |

`action` 1 (annotate) is used for a sample that passes with a hazard flag, and for a
`MISSING` record. Action 1 is also used for a non-finite sample at any rung. Flag bits 12
to 15 are zero in format version 1.

## 2. Flags

Bit `h-1` is hazard `h` of DESIGN.md, so the flag order is the hazard order.

| Bit | Flag | Set by | Path |
| --- | --- | --- | --- |
| 0 | `MISSING` (1) | staleness deadline passed without a sample | hot |
| 1 | `ZEROED` (2) | cold-path table bit | cold |
| 2 | `OVERFLOW` (4) | range, sign or counter-reset check | hot |
| 3 | `CORRUPT` (8) | non-finite value, lower bound, or step above `max_step`; also cold-path table bit | hot + cold |
| 4 | `OUT_OF_ORDER` (16) | event time or sequence number not beyond the last accepted sample | hot |
| 5 | `TOO_RAPID` (32) | series or global window count above its budget | hot |
| 6 | `INFREQUENT` (64) | arrival gap above `infrequent_factor * expected_interval` | hot |
| 7 | `DELAYED` (128) | `lag > max_lag_ns` | hot |
| 8 | `COORDINATION` (256) | cold-path table bit | cold |
| 9 | `DEGRADATION` (512) | cold-path table bit | cold |
| 10 | `UNCHECKED` (1024) | cold results not valid at the time of the record (section 6) | - |
| 11 | `SUMMARISED` (2048) | record covers more than one sample (run or summary) | - |

Bits 12 to 15 are reserved and always zero. Hazard mask `0x03FF`, cold mask `ZEROED|CORRUPT|COORDINATION|DEGRADATION` (`0x030A`, that is 2 + 8 + 256 + 512).

## 3. Confidence penalties (version 1, fixed)

| Flag | Penalty |
| --- | --- |
| MISSING | 255 |
| ZEROED | 200 |
| OVERFLOW | 200 |
| CORRUPT | 150 |
| OUT_OF_ORDER | 60 |
| TOO_RAPID | 30 |
| INFREQUENT | 40 |
| DELAYED | 60 |
| COORDINATION | 100 |
| DEGRADATION | 80 |
| UNCHECKED | 100 |
| SUMMARISED | 0 |

`confidence = max(0, 255 - sum of penalties of the set flags)`. Calibration is a later change to this table (ADR 2 consequences).

## 4. Series configuration (per series, resolved from the threshold table)

| Field | Default | Meaning |
| --- | --- | --- |
| `expected_interval_ns` | 1 000 000 000 | must be > 0 |
| `stale_factor` | 3 | staleness deadline = last arrival + `stale_factor * expected_interval_ns` |
| `infrequent_factor` | 2 | INFREQUENT above `infrequent_factor * expected_interval_ns` |
| `min` | -inf | values below are CORRUPT |
| `max` | +inf | values above are OVERFLOW |
| `nonneg` | false | negative values are OVERFLOW (sign flip) |
| `counter` | false | a value below the last accepted finite value is OVERFLOW (reset or wrap) |
| `max_step` | +inf | `|value - last| > max_step` is CORRUPT (single IEEE subtraction, ADR 5) |
| `max_lag_ns` | 2 000 000 000 | `lag > max_lag_ns` is DELAYED (the per-hop baseline of version 1 is this configured value; the EWMA baseline is deferred) |
| `budget` | 4 | arrivals per window before TOO_RAPID and the ladder climbs |
| `sample_keep` | 10 | rung 3 keeps one sample in `sample_keep` |

Engine parameters (stream `config` record, section 7): `window_ns` (default 1 000 000 000),
`global_budget` (default 1000 per window), `max_series` (required).

## 5. The hot path, per sample

`observe(sample)`, in this order. `now` is the largest arrival seen (stream time).

1. **Advance.** `now = max(now, arrival)`. Fire staleness (section 5.1) for deadlines `<= now`.
2. **Resolve.** One probe of the threshold table gives the effective id `e` and the config and cold bits of `e` (section 6).
3. **Lazy retire.** If `e != sample.series` and the received id holds state, retire that state (section 5.4).
4. **Lookup.** Find or create the state of `e`. If the table is full (`max_series` live series), the sample is passed as a sample record with `UNCHECKED` and counted in `passthrough_overflow`; no other state changes.
5. **Checks.** Compute the flags (section 5.2).
6. **Window.** Roll the series window and the global window and update the rung (section 5.3).
7. **Route.** Emit or aggregate by rung (section 5.3).

Records carry `e` as their series id, including the echoed sample.

### 5.1 Staleness

Each live series has a `deadline` (`i64::MAX` when none). A sample with arrival later than the last
arrival sets `deadline = arrival + max_gap_ns` (`expected_interval_ns * stale_factor`, saturating) and
clears `missing`. When `deadline <= now`, a `MISSING` record is emitted with `t_first = t_last = deadline`,
`value` = the last sample value, and `suppressed = 0`. After it the series is `missing` and has no deadline
until its next sample. Missing records are emitted in order `(deadline, series id)`. Pending aggregates of the
series are flushed before its `MISSING` record.

Implementation note (not a semantic choice): due deadlines are found by a scan of the state table,
gated by a lower bound on the next deadline, so `tick` is O(1) when nothing is due. A timer wheel
(DESIGN.md "Hot path") would give the same records and is a later optimisation.

### 5.2 Checks (sample of series `e`, cfg, last = last accepted finite value)

- `OUT_OF_ORDER`: a series with a previous in-order sample, and `event < last_event` or `seq <= last_seq`.
  An out-of-order sample does not update `last_seq`, `last_event` or `last_value`.
- `CORRUPT`: value is not finite, or `value < min`.
- `OVERFLOW`: value is finite and (`value > max`, or `nonneg && value < 0`, or `counter && value < last`).
- `CORRUPT`: value is finite, a previous finite value exists, and `|value - last| > max_step`.
- `INFREQUENT`: previous arrival exists, arrival is later, and `arrival - last_arrival > infrequent_factor * expected_interval_ns`.
- `DELAYED`: `arrival - event > max_lag_ns`.
- `TOO_RAPID`: series window count after this sample `> budget`, or the global window count `> global_budget`.
- Cold bits: if the cold results are valid (section 6), `flags |= cold(e) & cold mask`; otherwise `flags |= UNCHECKED`.

All comparisons on values are IEEE comparisons, with no fusion (ADR 5). Times are integer nanoseconds.

### 5.3 Spike ladder (ADR 6)

Windows are fixed, aligned on arrival time: `index = arrival.div_euclid(window_ns)`. Each series keeps `win`, `win_count`, `rung`.

- **Roll.** When the index is later than `win`, the window rolls. If the window moved by one, the rung drops by one if the finished window's count was in a lower rung than the current one (`target(count) < rung`). If it moved by more than one, the rung drops by `min(elapsed, 3)`. The count restarts at 0.
- **Count and escalate.** `win_count += 1`, then `rung = max(rung, target(win_count))`, where `target(c) = 0` if `c <= B`, `1` if `c <= 4B`, `2` if `c <= 16B`, else `3`, with `B = budget`.
- **Route** by the rung after the update:
  - Non-finite values (NaN or infinite) always take rung 0's route, so they are never aggregated, dropped or summarised. This is action 1 (annotate) and its record's own flags.
  - Rung 0 (pass): flush the pending aggregate, then emit the sample (action 0 or 1).
  - Rung 1 (dedup): a run holds identical consecutive values (bitwise equal). A different value flushes the pending run and starts a new one.
  - Rung 2 (summarise): a summary holds one arrival window (the same `index`). A different window or kind flushes the pending aggregate and starts a new summary. The summary keeps `count`, `sum` (single IEEE additions), `min`, `max` and the last value.
  - Rung 3 (sample): flush the pending aggregate. Sample index `i` (per series, counted from 0 and never reset) is kept if `i % sample_keep == 0`; the kept record carries action 4. Other samples are dropped into the carry (section 5.5).
- **Aggregates.** An aggregate with one sample is emitted as a sample record. An aggregate with more samples is emitted as a `run` (action 2) or `summary` (action 3) record, with `SUMMARISED` set and `suppressed = count - 1 + carry`. Its flags are the OR of the flags of all its samples, its `t_first`/`t_last` are the first and last arrival, and `seq_first`/`seq_last` are the first and last sequence numbers.
- **Global window.** Counted over all processed samples (not passthrough samples), rolled by the same rule with no rung. It sets `TOO_RAPID` only on samples after the count crosses `global_budget` within the window (no record is changed retroactively).

### 5.4 Retire

Explicit retire (stream record `retire`) and lazy retire both: flush the pending aggregate, emit the carry (5.5) as a sample record, and free the state slot. Neither emits `MISSING`.

### 5.5 Accounting

Dropped samples under sampling are carried in state: `carry_count`, the OR of their flags, and the last dropped sample. The carry is absorbed by the next emitted sample, run or summary record, as `suppressed` plus its flags. A record with `count = 1 + suppressed` samples and a carry of `c` samples absorbs `c` into its `suppressed`. When a retire or the end-of-stream flush finds a carry with no record to absorb it, it emits a sample record with action 4, the last dropped sample's values, and `suppressed = carry_count - 1`.

**Invariant (ADR 4 and ADR 6 accounting, tested in `crates/plausibility-core/tests`):** for each effective series, the sum over its emitted non-missing records of `1 + suppressed` equals the number of samples it accepted (passthrough samples count as one each). Missing records are excluded from the sum.

### 5.6 Bucket sketch (ADR 5, ADR 6, DESIGN.md "Summarise")

Every run and summary keeps a bucket sketch of the samples it stands for, so its quantiles can be read without the samples. The sketch is `crates/plausibility-core/src/sketch.rs`.

- **Bucket key.** `key(v) = bits(v) >> 48` for a finite `v`: the sign, the 11 exponent bits and the top 4 mantissa bits. That is 16 buckets per octave, computed with no logarithm (ADR 5).
- **Representative.** The midpoint of the bucket's interval, `f64::from_bits(key << 48 | 1 << 47)`. For a finite normal `v` in bucket `k`, `|rep(k) - v| <= |v| / 32` (relative error at most 3.125 %). Zeros and subnormals (exponent field 0) are represented as zero.
- **Capacity.** At most `SKETCH_CAP = 8` buckets, stored inline as `(key, count)` pairs, sorted by key. No heap, no allocation per sample.
- **Collapse.** When a value needs a ninth bucket, its count is added to the existing bucket with the nearest key. Counts stay exact (`count` equals the samples the record stands for); only a collapsed count's position is approximate.
- **Non-finite values** are never inserted (SPEC 5.3: they are never aggregated).
- **Merge.** `merge(other)` adds the buckets of `other` one by one (the same rule). It is exact when neither sketch collapsed.
- **Quantile.** Nearest rank: `rank = clamp(ceil(q * count), 1, count)`, walked over the representatives in value order (negative keys sort in reverse).
- **Output.** `run` and `summary` records carry `"sketch":[[key,count],...]` (section 7). `sample` and `missing` records have no sketch.

**Invariant (tested in `crates/plausibility-core/tests/hot_path.rs`):** the sketch of a summary counts `1 + suppressed` samples; a run's sketch has one bucket.

### 5.7 Known limitation: ordering across the members of a cluster (ADR 20)

Under a cluster, the effective series' order check (5.2) compares each sample with the last accepted sample of the effective series, whichever member sent it. Members with their own sequence numbers and event times therefore look out of order against one another: `OUT_OF_ORDER` is set on samples that are in order for their member. The flood fixture (`scenarios/flood-cluster.toml`) shows this: its clean samples carry `OUT_OF_ORDER`, and the scorer counts them as false positives. ADR 20 does not say how ordering composes across members. Keeping a per-member order state needs bounded storage per member, which is a spec change, so this version keeps the ADR 20 semantics and records the cost here. It is an open question for the next revision of the specification.

## 6. Threshold table and cold results (ADR 8, ADR 20)

Installed with a `table` record. A table is validated when it is built. A table that fails validation is rejected and the previous table stays in force (fail open, ADR 7).

- `version`: u16 (`threshold_version`).
- `cold_valid_until_ns`: stream time until which the cold flags are valid. Absent (null) means the cold path has not published. For a sample or missing record at stream time `now`, cold bits are used iff `now <= cold_valid_until_ns`; otherwise `UNCHECKED` is set.
- `default`, `classes`, `series`, `clusters`, `cold_flags` as in section 7.

### 6.1 Resolution (one probe)

The table precomputes, for every key of `series`, `clusters` and `cold_flags`, an entry `(eff, cfg, cold)`:
- `rep(k)` = the smallest id in the cluster of `k` if `k` is mapped in `clusters`, otherwise `k`.
- `cfg` = the config of `eff`: the series entry of `eff` (inline config, or a class reference), otherwise `default`.
- `cold` = `cold_flags[eff]`, or 0.

An unmapped id resolves to `(itself, default, 0)`. A class is a named config reused by several series (`classes`).

### 6.2 Validation

Each config passes section 4's rules (`expected_interval_ns > 0`, factors and budgets `>= 1`, `min <= max`, no NaN in any float field, `max_step >= 0`, `max_lag_ns >= 0`). `cold_flags` may only set bits of the cold mask. Class references must be in range. A series key may appear once in `series`.

## 7. JSON Lines encodings

One JSON object per line. Numbers: integers as JSON integers, floats as JSON numbers or the strings `"NaN"`, `"+Inf"`, `"-Inf"`. Series ids are JSON integers below 2^53 and decimal strings above it. Readers accept both forms for ids and any number form for floats.

Input stream records, by `type`:

- `config` (optional, first): `{"type":"config","window_ns":1000000000,"global_budget":1000,"max_series":1024}`.
- `table`: `{"type":"table","version":1,"cold_valid_until_ns":null,"default":CFG,"classes":[CFG,...],"series":{"<id>":{"config":CFG}|{"class":<index>}},"clusters":{"<id>":<u32>},"cold_flags":{"<id>":<u16>}}`. `default`, `classes`, `series`, `clusters`, `cold_flags` are optional.
- `CFG` (all optional, defaults from section 4): `expected_interval_ns`, `stale_factor`, `infrequent_factor`, `min`, `max`, `nonneg`, `counter`, `max_step`, `max_lag_ns`, `budget`, `sample_keep`.
- `sample`: `{"type":"sample","series":<id>,"seq":<u64>,"event_ns":<i64>,"arrival_ns":<i64>,"value":<f64>}`. Unknown fields (such as the simulator's `agent_version`) are ignored.
- `tick`: `{"type":"tick","now_ns":<i64>}`.
- `retire`: `{"type":"retire","series":<id>}`.
- `flush`: `{"type":"flush"}` (end of stream: flush every series in ascending id order, section 5.5).

Output records, one per line, emitted in processing order:

`{"kind":"sample|run|summary|missing","series":<id>,"seq_first":<u64>,"seq_last":<u64>,"t_first_ns":<i64>,"t_last_ns":<i64>,"value":<f64>,"min":<f64>,"max":<f64>,"sum":<f64>,"verdict":{"confidence":<u8>,"action":<u8>,"flags":<u16>,"suppressed":<u32>,"lag_ms":<u32>,"format_version":1,"rung":<u8>,"threshold_version":<u16>},"wire":"<32 hex digits, the 16 verdict bytes>"}`

For `sample` and `missing` records `min`, `max` and `sum` equal `value`. For `missing`, `t_first_ns = t_last_ns` = the deadline.

`run` and `summary` records also carry `"sketch":[[<u16 key>,<u64 count>],...]`, the buckets of section 5.6 sorted by key. No other kind carries a `sketch` field. The 16-byte verdict is unchanged.

Telemetry: the metric samples are the hot path's only input. Logs and traces (`telemetry.jsonl`, written by the simulator) are not input to it, and the simulator's `topology` line declares the topology they describe (ADR 12).

## 8. Milestone checks

- Verdict layout: 16 bytes, field offsets as section 1 (unit tests).
- Penalties and flags as sections 2 and 3 (unit tests).
- Accounting, fail-open and capacity as section 5 (unit and property tests).
- Bucket sketch as section 5.6: exact counts, the 3.125 % representative bound, capacity, merge and quantile (unit tests in `sketch.rs`; summary and run records in `hot_path.rs`).
- Zero allocations per sample after construction (counting allocator test).
- Latency measured by `cargo run --release -p plausibility-core --example bench` (not a pass/fail gate in this milestone; the release target is under 1 µs p99 with 100 000 active series, measured per release).

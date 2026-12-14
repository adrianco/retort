//! The hot path: `observe` / `tick` / `flush` (SPEC.md §4–§8; ADR 2, 5, 6, 7).
//!
//! `observe` is a pure state machine: no I/O, no allocation, no dependencies.
//! Per-series state lives in a pre-allocated bounded table; deferred run and
//! summary records are stashed in a single pending slot the caller drains with
//! [`Filter::take_pending`].

use crate::config::{ThresholdTable, NO_TIME};
use crate::record::{Payload, Record, RecordKind};
use crate::series::{sketch_bucket, Lookup, RunState, SeriesTable, SummaryState};
use crate::verdict::*;

/// One input sample (SPEC.md §2.1).
#[derive(Debug, Clone, Copy)]
pub struct Sample {
    pub series_id: u64,
    pub event_time_ns: i64,
    pub arrival_time_ns: i64,
    pub value: f64,
    pub seq: Option<u64>,
}

/// The result of [`Filter::observe`]: a verdict for every sample, plus whether
/// an individual sample record should be emitted (SPEC.md §8).
#[derive(Debug, Clone, Copy)]
pub struct Observed {
    pub verdict: Verdict,
    pub emit: bool,
}

/// Filter heartbeat counters (SPEC.md §6.4; ADR 7). Copyable, no allocation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counters {
    pub samples_observed: u64,
    pub over_cap_samples: u64,
    pub pending_overflow: u64,
    pub records_sample: u64,
    pub records_run: u64,
    pub records_summary: u64,
    pub records_missing: u64,
    pub samples_dropped_by_sampler: u64,
    pub global_window_count: u64,
}

/// The plausibility hot-path filter.
#[derive(Debug, Clone)]
pub struct Filter {
    table: ThresholdTable,
    series: SeriesTable,
    global_window_index: i64,
    global_window_count: u64,
    pending: Option<Record>,
    metrics: Counters,
}

impl Filter {
    /// Construct a filter with the given threshold table and cardinality cap.
    pub fn new(table: ThresholdTable, max_series: usize) -> Filter {
        Filter {
            table,
            series: SeriesTable::new(max_series),
            global_window_index: NO_TIME,
            global_window_count: 0,
            pending: None,
            metrics: Counters::default(),
        }
    }

    /// Swap the threshold table (cold-path publication; SPEC.md §7.1).
    pub fn set_table(&mut self, table: ThresholdTable) {
        self.table = table;
    }

    pub fn table(&self) -> &ThresholdTable {
        &self.table
    }

    pub fn metrics(&self) -> Counters {
        self.metrics
    }

    /// Drain the deferred run/summary record produced by the last `observe`.
    pub fn take_pending(&mut self) -> Option<Record> {
        self.pending.take()
    }

    /// Store a deferred record, counting (not silently dropping) a replacement
    /// if the slot is still occupied (SPEC.md §5.7).
    fn set_pending(&mut self, record: Record) {
        if self.pending.is_some() {
            self.metrics.pending_overflow += 1;
        }
        match record.kind {
            RecordKind::Run => self.metrics.records_run += 1,
            RecordKind::Summary => self.metrics.records_summary += 1,
            _ => {}
        }
        self.pending = Some(record);
    }

    /// Process one sample. Never allocates, never panics, never blocks
    /// (invariants 2 and 3, SPEC.md §13).
    pub fn observe(&mut self, s: &Sample) -> Observed {
        self.metrics.samples_observed += 1;

        // --- resolve effective config (owned copy; drops the table borrow) ---
        let (
            version,
            window_ns,
            budget,
            global_budget,
            sample_keep,
            missing_factor,
            infrequent_factor,
            cold_valid,
        ) = {
            let t = &self.table;
            (
                t.version,
                t.window_ns,
                t.budget,
                t.global_budget,
                t.sample_keep,
                t.missing_factor,
                t.infrequent_factor,
                t.cold_valid,
            )
        };
        let eff = self.table.effective(s.series_id);

        // --- lookup / insert (bounded, SPEC.md §6.2, §6.3) ---
        let init_ewma = eff.expected_interval_ns.min(i64::MAX as u64) as i64;
        let idx = match self.series.get_or_insert(s.series_id, init_ewma) {
            Lookup::Found(i) | Lookup::Inserted(i) => i,
            Lookup::Rejected => {
                // Over-cap: pass through UNCHECKED (ADR 7). Still emits.
                self.metrics.over_cap_samples += 1;
                self.metrics.records_sample += 1;
                let (_, lag_ms) = lag_parts(s.arrival_time_ns, s.event_time_ns);
                let flags = FLAG_UNCHECKED;
                return Observed {
                    verdict: Verdict::new(
                        flags,
                        action_rung0(flags),
                        0,
                        lag_ms,
                        RUNG_PASS,
                        version,
                    ),
                    emit: true,
                };
            }
        };

        let state = &mut self.series.slots[idx].state;
        let wns = window_ns.min(i64::MAX as u64) as i64;
        let widx = s.arrival_time_ns.div_euclid(wns);

        // --- window rollover (SPEC.md §5.2) ---
        let mut deferred: Option<Record> = None;
        let first_sight = !state.initialised;
        if first_sight {
            state.initialised = true;
            state.window_index = widx;
            state.window_count = 0;
            state.rung = RUNG_PASS;
        } else if widx != state.window_index {
            // flush any open structure from the previous window
            if let Some(run) = state.open_run.take() {
                deferred = Some(build_run_record(s.series_id, &run, version));
            } else if let Some(sum) = state.open_summary.take() {
                deferred = Some(build_summary_record(s.series_id, &sum, version));
            }
            // de-escalate at most one rung per window
            state.rung = state.rung.saturating_sub(1);
            state.window_index = widx;
            state.window_count = 0;
        }

        // --- global window rollover + counts (SPEC.md §4.8) ---
        if widx != self.global_window_index {
            self.global_window_index = widx;
            self.global_window_count = 0;
        }
        state.window_count = state.window_count.saturating_add(1);
        self.global_window_count = self.global_window_count.saturating_add(1);
        self.metrics.global_window_count = self.global_window_count;
        let c = state.window_count;

        // --- rung target + immediate escalation (SPEC.md §5.1) ---
        let target = rung_target(c, budget);
        if target > state.rung {
            // flush the open structure belonging to the lower rung
            if let Some(run) = state.open_run.take() {
                deferred = Some(build_run_record(s.series_id, &run, version));
            } else if let Some(sum) = state.open_summary.take() {
                deferred = Some(build_summary_record(s.series_id, &sum, version));
            }
            state.rung = target;
        }

        // --- per-sample hazard checks (SPEC.md §4.0) ---
        let prev_arrival = state.last_arrival_ns;
        let interval = if prev_arrival == NO_TIME {
            None
        } else {
            Some(s.arrival_time_ns.wrapping_sub(prev_arrival))
        };
        let (lag_ns, lag_ms) = lag_parts(s.arrival_time_ns, s.event_time_ns);
        let value = s.value;
        let finite = value.is_finite();

        let mut flags: u16 = 0;
        // 1. value class
        if !finite {
            flags |= FLAG_CORRUPTED;
        }
        if finite {
            // 2. bounds
            if value < eff.min || value > eff.max {
                flags |= FLAG_OVERFLOWED;
            }
            // 3. sign
            if (eff.sign == 1 && value < 0.0) || (eff.sign == -1 && value > 0.0) {
                flags |= FLAG_OVERFLOWED;
            }
            // 4. monotonic counter reset
            if eff.monotonic && state.has_value && value < state.last_value {
                flags |= FLAG_OVERFLOWED;
            }
            // 5. max_step (the allowed subtraction, SPEC.md §2.3)
            if let Some(ms) = eff.max_step {
                if state.has_value {
                    let step = value - state.last_value;
                    let astep = if step < 0.0 { -step } else { step };
                    if astep > ms {
                        flags |= FLAG_CORRUPTED;
                    }
                }
            }
        }
        // 6. out of order
        if let Some(seq) = s.seq {
            if state.seq_seen && seq <= state.last_seq {
                flags |= FLAG_OUT_OF_ORDER;
            }
        }
        if state.last_event_time_ns != NO_TIME && s.event_time_ns < state.last_event_time_ns {
            flags |= FLAG_OUT_OF_ORDER;
        }
        // 7. delayed (inclusive budget, SPEC.md §4.10)
        if lag_ns >= 0 && lag_ns >= eff.lag_budget_ns.min(i64::MAX as u64) as i64 {
            flags |= FLAG_DELAYED;
        }
        // 8. too rapid (windowed counts, ADR 6)
        if c > budget {
            flags |= FLAG_TOO_RAPID;
        }
        if self.global_window_count > global_budget as u64 {
            flags |= FLAG_TOO_RAPID;
        }
        // 9. too infrequent (interval vs EWMA rate estimate)
        if let Some(iv) = interval {
            if iv >= 0 {
                let thresh = state
                    .interval_ewma_ns
                    .saturating_mul(infrequent_factor as i64);
                if iv > thresh {
                    flags |= FLAG_TOO_INFREQUENT;
                }
            }
        }

        // --- cold flags / UNCHECKED (SPEC.md §7.3, §7.4) ---
        let cold_ok = cold_valid && eff.has_entry && s.arrival_time_ns < eff.cold_valid_until_ns;
        if cold_ok {
            flags |= eff.cold_flags;
        } else {
            flags |= FLAG_UNCHECKED;
        }

        // --- verdict (SPEC.md §3) ---
        let rung = state.rung;
        let action = if rung == RUNG_PASS {
            action_rung0(flags)
        } else {
            action_rung(rung)
        };

        // --- state updates (after all checks, SPEC.md §4.0) ---
        if let Some(seq) = s.seq {
            if !state.seq_seen {
                state.seq_seen = true;
                state.last_seq = seq;
            } else if seq > state.last_seq {
                state.last_seq = seq;
            }
        }
        if state.last_event_time_ns == NO_TIME || s.event_time_ns > state.last_event_time_ns {
            state.last_event_time_ns = s.event_time_ns;
        }
        if prev_arrival == NO_TIME || s.arrival_time_ns > prev_arrival {
            state.last_arrival_ns = s.arrival_time_ns;
        }
        if finite {
            state.has_value = true;
            state.last_value = value;
        }
        // interval EWMA update (power-of-two shift, floor division, SPEC.md §4.9)
        if let Some(iv) = interval {
            if iv >= 0 {
                let delta = iv.wrapping_sub(state.interval_ewma_ns) >> 3;
                state.interval_ewma_ns = state.interval_ewma_ns.wrapping_add(delta);
                if state.interval_ewma_ns < 1 {
                    state.interval_ewma_ns = 1;
                }
            }
        }
        // staleness deadline (SPEC.md §4.1)
        let missing_period = (eff.expected_interval_ns.min(i64::MAX as u64) as i64)
            .saturating_mul(missing_factor as i64);
        state.deadline_ns = state.last_event_time_ns.saturating_add(missing_period);

        // --- rung behaviour (SPEC.md §5.3–§5.6) ---
        let emit;
        let mut suppressed = 0u32;
        match rung {
            RUNG_PASS => {
                emit = true;
                self.metrics.records_sample += 1;
            }
            RUNG_DEDUP => {
                let vbits = value.to_bits();
                if let Some(run) = state.open_run.as_mut() {
                    if run.value_bits == vbits {
                        run.count = run.count.saturating_add(1);
                        run.last_event_ns = s.event_time_ns;
                        run.last_arrival_ns = s.arrival_time_ns;
                        run.flags |= flags;
                        run.last_lag_ms = lag_ms;
                    }
                }
                if state
                    .open_run
                    .as_ref()
                    .map_or(true, |r| r.value_bits != vbits)
                {
                    // close any existing run (value changed), then open a new one
                    if let Some(old) = state.open_run.take() {
                        let rec = build_run_record(s.series_id, &old, version);
                        if deferred.is_none() {
                            deferred = Some(rec);
                        }
                    }
                    state.open_run = Some(RunState {
                        value_bits: vbits,
                        count: 1,
                        first_event_ns: s.event_time_ns,
                        last_event_ns: s.event_time_ns,
                        first_arrival_ns: s.arrival_time_ns,
                        last_arrival_ns: s.arrival_time_ns,
                        flags,
                        last_lag_ms: lag_ms,
                    });
                }
                emit = false;
            }
            RUNG_SUMMARISE => {
                if state.open_summary.is_none() {
                    let wstart = state.window_index.saturating_mul(wns);
                    let wend = wstart.saturating_add(wns);
                    state.open_summary = Some(SummaryState::new(wstart, wend));
                }
                if let Some(sum) = state.open_summary.as_mut() {
                    sum.count = sum.count.saturating_add(1);
                    if finite {
                        sum.sum += value;
                        if value < sum.min {
                            sum.min = value;
                        }
                        if value > sum.max {
                            sum.max = value;
                        }
                        sum.last = value;
                        if let Some(b) = sketch_bucket(value) {
                            sum.sketch[b] = sum.sketch[b].saturating_add(1);
                        }
                    }
                    if sum.first_arrival_ns == NO_TIME {
                        sum.first_arrival_ns = s.arrival_time_ns;
                    }
                    sum.last_arrival_ns = s.arrival_time_ns;
                    sum.flags |= flags;
                    sum.last_lag_ms = lag_ms;
                }
                emit = false;
            }
            _ => {
                // RUNG_SAMPLE
                let keep_mod = sample_keep.max(1) as u64;
                state.sample_counter = state.sample_counter.wrapping_add(1);
                let keep = state.sample_counter % keep_mod == 0;
                if keep {
                    suppressed = state.pending_suppressed;
                    state.pending_suppressed = 0;
                    emit = true;
                    self.metrics.records_sample += 1;
                } else {
                    state.pending_suppressed = state.pending_suppressed.saturating_add(1);
                    self.metrics.samples_dropped_by_sampler += 1;
                    emit = false;
                }
            }
        }

        let verdict = Verdict::new(flags, action, suppressed, lag_ms, rung, version);

        // --- publish the deferred record (at most one per observe) ---
        if let Some(rec) = deferred {
            self.set_pending(rec);
        }

        Observed { verdict, emit }
    }

    /// Fire staleness deadlines (SPEC.md §4.1). Returns missing records in
    /// ascending slot order. Allocates (control-plane, not per-sample).
    pub fn tick(&mut self, now_ns: i64) -> Vec<Record> {
        let mut out = Vec::new();
        let cold_valid = self.table.cold_valid;
        let version = self.table.version;
        let mut i = 0;
        while i < self.series.slots.len() {
            if self.series.slots[i].occupied {
                let series_id = self.series.slots[i].series_id;
                let deadline = self.series.slots[i].state.deadline_ns;
                if deadline != NO_TIME && now_ns >= deadline {
                    let eff = self.table.effective(series_id);
                    let cold_ok = cold_valid && eff.has_entry && now_ns < eff.cold_valid_until_ns;
                    let mut flags = FLAG_MISSING;
                    if !cold_ok {
                        flags |= FLAG_UNCHECKED;
                    }
                    let rung = self.series.slots[i].state.rung;
                    out.push(build_missing_record(
                        series_id, deadline, flags, rung, version,
                    ));
                    self.metrics.records_missing += 1;
                    // re-arm: at most one firing per tick call
                    let missing_period = (eff.expected_interval_ns.min(i64::MAX as u64) as i64)
                        .saturating_mul(self.table.missing_factor as i64);
                    self.series.slots[i].state.deadline_ns =
                        deadline.saturating_add(missing_period);
                }
            }
            i += 1;
        }
        out
    }

    /// Drain all open runs and summaries in ascending slot order
    /// (SPEC.md §5.8). Allocates (control-plane).
    pub fn flush(&mut self) -> Vec<Record> {
        let mut out = Vec::new();
        let version = self.table.version;
        let mut i = 0;
        while i < self.series.slots.len() {
            if self.series.slots[i].occupied {
                let series_id = self.series.slots[i].series_id;
                if let Some(sum) = self.series.slots[i].state.open_summary.take() {
                    out.push(build_summary_record(series_id, &sum, version));
                    self.metrics.records_summary += 1;
                }
                if let Some(run) = self.series.slots[i].state.open_run.take() {
                    out.push(build_run_record(series_id, &run, version));
                    self.metrics.records_run += 1;
                }
            }
            i += 1;
        }
        out
    }
}

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

/// Split arrival/event times into (lag_ns, lag_ms) per SPEC.md §3.4.
#[inline]
fn lag_parts(arrival_ns: i64, event_ns: i64) -> (i64, u32) {
    let lag_ns = arrival_ns.saturating_sub(event_ns);
    if lag_ns < 0 {
        (lag_ns, 0)
    } else {
        (lag_ns, (lag_ns.min(u32::MAX as i64) / 1_000_000) as u32)
    }
}

/// Rung target for a windowed arrival count (SPEC.md §5.1).
#[inline]
fn rung_target(count: u32, budget: u32) -> u8 {
    let c = count as u64;
    let b = budget as u64;
    if c <= b {
        RUNG_PASS
    } else if c <= b.saturating_mul(4) {
        RUNG_DEDUP
    } else if c <= b.saturating_mul(16) {
        RUNG_SUMMARISE
    } else {
        RUNG_SAMPLE
    }
}

fn build_run_record(series_id: u64, run: &RunState, threshold_version: u16) -> Record {
    let flags = run.flags | FLAG_SUMMARISED;
    let verdict = Verdict::new(
        flags,
        ACTION_DEDUP,
        run.count.saturating_sub(1),
        run.last_lag_ms,
        RUNG_DEDUP,
        threshold_version,
    );
    Record {
        kind: RecordKind::Run,
        series_id,
        verdict,
        payload: Payload::Run {
            value: f64::from_bits(run.value_bits),
            count: run.count,
            first_event_ns: run.first_event_ns,
            last_event_ns: run.last_event_ns,
            first_arrival_ns: run.first_arrival_ns,
            last_arrival_ns: run.last_arrival_ns,
        },
    }
}

fn build_summary_record(series_id: u64, sum: &SummaryState, threshold_version: u16) -> Record {
    let flags = sum.flags | FLAG_SUMMARISED;
    let verdict = Verdict::new(
        flags,
        ACTION_SUMMARISE,
        sum.count.saturating_sub(1),
        sum.last_lag_ms,
        RUNG_SUMMARISE,
        threshold_version,
    );
    Record {
        kind: RecordKind::Summary,
        series_id,
        verdict,
        payload: Payload::Summary {
            count: sum.count,
            sum: sum.sum,
            min: sum.min,
            max: sum.max,
            last: sum.last,
            window_start_ns: sum.window_start_ns,
            window_end_ns: sum.window_end_ns,
            first_arrival_ns: sum.first_arrival_ns,
            last_arrival_ns: sum.last_arrival_ns,
            sketch: sum.sketch,
        },
    }
}

fn build_missing_record(
    series_id: u64,
    deadline_ns: i64,
    flags: u16,
    rung: u8,
    threshold_version: u16,
) -> Record {
    let verdict = Verdict::new(flags, ACTION_ANNOTATE, 0, 0, rung, threshold_version);
    Record {
        kind: RecordKind::Missing,
        series_id,
        verdict,
        payload: Payload::Missing { deadline_ns },
    }
}

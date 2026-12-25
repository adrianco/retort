//! The hot-path state machine (SPEC.md sections 4 to 7).
//!
//! `Filter::observe` judges one sample. Every check runs on every sample, whatever rung
//! the ladder is on; the ladder only decides how the judgements are reported. So a flag
//! raised on any sample reaches some output record (ADR 6, ADR 9 flag soundness).

use std::sync::Arc;

use crate::config::{SeriesConfig, Table};
use crate::hash::FastMap;
use crate::record::{Record, RecordKind, Sample, Sink};
use crate::sketch::Sketch;
use crate::verdict::{action, confidence_for, flags as f, Verdict, FORMAT_VERSION};

/// Heap and index sentinel.
const NONE: u32 = u32::MAX;

/// Counters for the filter's own health (ADR 7: "counts the filter emits").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Input samples passed to `observe`.
    pub samples: u64,
    /// Output records emitted (missing records included).
    pub records: u64,
    /// Missing records emitted.
    pub missing: u64,
    /// Samples passed unchecked because the series cap was reached.
    pub over_cap: u64,
    /// Series retired (explicit, or lazily by a cluster representative).
    pub retired: u64,
}

/// Accumulator for records that stand for several samples (runs, summaries, kept samples).
#[derive(Clone, Copy, Debug)]
struct Acc {
    count: u64,
    first_seq: u64,
    last_seq: u64,
    first_event_ns: i64,
    last_event_ns: i64,
    first_arrival_ns: i64,
    last_arrival_ns: i64,
    last_value: f64,
    finite: u64,
    sum: f64,
    min: f64,
    max: f64,
    sketch: Sketch,
    track_sketch: bool,
    flags: u16,
    lag_ms: u32,
    version: u16,
}

impl Acc {
    fn start(s: &Sample, flags: u16, lag_ms: u32, version: u16, track_sketch: bool) -> Acc {
        let mut a = Acc {
            count: 1,
            first_seq: s.seq,
            last_seq: s.seq,
            first_event_ns: s.event_ns,
            last_event_ns: s.event_ns,
            first_arrival_ns: s.arrival_ns,
            last_arrival_ns: s.arrival_ns,
            last_value: s.value,
            finite: 0,
            sum: 0.0,
            min: f64::NAN,
            max: f64::NAN,
            sketch: Sketch::new(),
            track_sketch,
            flags,
            lag_ms,
            version,
        };
        a.absorb(s.value);
        a
    }

    fn add(&mut self, s: &Sample, flags: u16, lag_ms: u32) {
        self.count = self.count.saturating_add(1);
        self.last_seq = s.seq;
        self.last_event_ns = s.event_ns;
        self.last_arrival_ns = s.arrival_ns;
        self.last_value = s.value;
        self.flags |= flags;
        self.lag_ms = self.lag_ms.max(lag_ms);
        self.absorb(s.value);
    }

    #[inline]
    fn absorb(&mut self, v: f64) {
        if !v.is_finite() {
            return;
        }
        if self.finite == 0 {
            self.min = v;
            self.max = v;
        } else {
            if v < self.min {
                self.min = v;
            }
            if v > self.max {
                self.max = v;
            }
        }
        self.finite += 1;
        self.sum += v;
        if self.track_sketch {
            self.sketch.add(v, 1);
        }
    }
}

/// Accumulator for samples the sampling rung dropped and no kept record has reported yet.
#[derive(Clone, Copy, Debug)]
struct DropAcc {
    count: u64,
    first_seq: u64,
    last_seq: u64,
    first_event_ns: i64,
    last_event_ns: i64,
    first_arrival_ns: i64,
    last_arrival_ns: i64,
    flags: u16,
    lag_ms: u32,
    version: u16,
}

impl DropAcc {
    fn start(s: &Sample, flags: u16, lag_ms: u32, version: u16) -> DropAcc {
        DropAcc {
            count: 1,
            first_seq: s.seq,
            last_seq: s.seq,
            first_event_ns: s.event_ns,
            last_event_ns: s.event_ns,
            first_arrival_ns: s.arrival_ns,
            last_arrival_ns: s.arrival_ns,
            flags,
            lag_ms,
            version,
        }
    }

    fn add(&mut self, s: &Sample, flags: u16, lag_ms: u32) {
        self.count = self.count.saturating_add(1);
        self.last_seq = s.seq;
        self.last_event_ns = s.event_ns;
        self.last_arrival_ns = s.arrival_ns;
        self.flags |= flags;
        self.lag_ms = self.lag_ms.max(lag_ms);
    }
}

/// Per-series state. Fixed size apart from the sketch, which is inline (ADR 7).
#[derive(Clone, Debug)]
struct Slot {
    series: u64,
    /// In-order samples accepted so far (saturating).
    seen: u32,
    last_arrival: i64,
    last_event: i64,
    last_seq: u64,
    prev: f64,
    prev_valid: bool,
    /// Interval baseline E, ns.
    expected: i64,
    /// Lag baseline B, ns.
    lag_base: i64,
    infreq_streak: u32,
    /// Staleness deadline; `i64::MAX` when not armed.
    deadline: i64,
    /// Position in the deadline heap, or `NONE`.
    heap_pos: u32,
    /// Start of the current arrival window (`i64::MIN` before the first sample).
    window: i64,
    win_count: u32,
    rung: u8,
    /// Held run (rung 1) or summary (rung 2).
    pend: Option<Acc>,
    pend_summary: bool,
    /// Dropped samples awaiting a kept record (rung 3).
    drop: Option<DropAcc>,
    keep_seen: u64,
}

#[inline]
fn lag_ms_of(lag_ns: i64) -> u32 {
    if lag_ns <= 0 {
        0
    } else {
        (lag_ns / 1_000_000).min(i64::from(u32::MAX)) as u32
    }
}

/// Target rung for a window count (SPEC 4.4).
#[inline]
fn rung_for(count: u32, budget: u32) -> u8 {
    let c = u64::from(count);
    let b = u64::from(budget);
    if c <= b {
        0
    } else if c <= 4 * b {
        1
    } else if c <= 16 * b {
        2
    } else {
        3
    }
}

fn verdict_for(flag_bits: u16, act: u8, rung: u8, suppressed: u32, lag_ms: u32, version: u16) -> Verdict {
    let flag_bits = if suppressed > 0 {
        flag_bits | f::SUMMARISED
    } else {
        flag_bits
    };
    Verdict {
        confidence: confidence_for(flag_bits),
        action: act,
        flags: flag_bits,
        suppressed,
        lag_ms,
        format_version: FORMAT_VERSION,
        rung,
        threshold_version: version,
    }
}

fn acc_record(kind: RecordKind, series: u64, a: &Acc, act: u8, rung: u8) -> Record {
    let suppressed = a.count.saturating_sub(1).min(u64::from(u32::MAX)) as u32;
    Record {
        kind,
        series,
        first_seq: a.first_seq,
        last_seq: a.last_seq,
        first_event_ns: a.first_event_ns,
        last_event_ns: a.last_event_ns,
        first_arrival_ns: a.first_arrival_ns,
        last_arrival_ns: a.last_arrival_ns,
        value: a.last_value,
        count: a.count,
        sum: a.sum,
        min: a.min,
        max: a.max,
        sketch: if a.track_sketch { a.sketch } else { Sketch::new() },
        verdict: verdict_for(a.flags, act, rung, suppressed, a.lag_ms, a.version),
    }
}

fn drop_record(d: &DropAcc, series: u64) -> Record {
    let suppressed = d.count.min(u64::from(u32::MAX)) as u32;
    Record {
        kind: RecordKind::Dropped,
        series,
        first_seq: d.first_seq,
        last_seq: d.last_seq,
        first_event_ns: d.first_event_ns,
        last_event_ns: d.last_event_ns,
        first_arrival_ns: d.first_arrival_ns,
        last_arrival_ns: d.last_arrival_ns,
        value: f64::NAN,
        count: d.count,
        sum: 0.0,
        min: f64::NAN,
        max: f64::NAN,
        sketch: Sketch::new(),
        verdict: verdict_for(d.flags, action::SAMPLE, 3, suppressed, d.lag_ms, d.version),
    }
}

#[inline]
fn emit<S: Sink>(stats: &mut Stats, sink: &mut S, r: &Record) {
    stats.records += 1;
    sink.record(r);
}

fn flush_pending<S: Sink>(slot: &mut Slot, stats: &mut Stats, sink: &mut S) {
    if let Some(a) = slot.pend.take() {
        let r = if slot.pend_summary {
            acc_record(RecordKind::Summary, slot.series, &a, action::SUMMARISE, 2)
        } else {
            acc_record(RecordKind::Run, slot.series, &a, action::DEDUP, 1)
        };
        emit(stats, sink, &r);
    }
}

fn flush_drop<S: Sink>(slot: &mut Slot, stats: &mut Stats, sink: &mut S) {
    if let Some(d) = slot.drop.take() {
        let r = drop_record(&d, slot.series);
        emit(stats, sink, &r);
    }
}

/// The hot-path filter. One instance per pipeline. Not `Sync`: the caller serialises calls,
/// and the cold path publishes tables with [`Filter::install_table`].
pub struct Filter {
    table: Arc<Table>,
    max_series: usize,
    index: FastMap<u64, u32>,
    slots: Vec<Slot>,
    free: Vec<u32>,
    /// Min-heap of slot indices ordered by `(deadline, series)`.
    heap: Vec<u32>,
    global_window: i64,
    global_count: u64,
    stats: Stats,
}

impl Filter {
    /// `max_series` caps the state table (ADR 7). Memory is reserved up front.
    pub fn new(table: Arc<Table>, max_series: usize) -> Filter {
        let max_series = max_series.max(1);
        Filter {
            table,
            max_series,
            index: FastMap::with_capacity_and_hasher(max_series, Default::default()),
            slots: Vec::with_capacity(max_series),
            free: Vec::with_capacity(max_series),
            heap: Vec::with_capacity(max_series),
            global_window: i64::MIN,
            global_count: 0,
            stats: Stats::default(),
        }
    }

    /// Makes `table` the table in force for samples that arrive from now on (ADR 8).
    /// Existing series state and pending records are untouched.
    pub fn install_table(&mut self, table: Arc<Table>) {
        self.table = table;
    }

    pub fn table_version(&self) -> u16 {
        self.table.version()
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// Series with state (effective ids).
    pub fn active_series(&self) -> usize {
        self.index.len()
    }

    pub fn max_series(&self) -> usize {
        self.max_series
    }

    /// Judges one sample and emits its records. SPEC.md section 6 gives the order of steps.
    pub fn observe<S: Sink>(&mut self, s: &Sample, sink: &mut S) {
        self.stats.samples += 1;
        let table = Arc::clone(&self.table);
        let p = *table.params();
        let arrival = s.arrival_ns;
        let e = table.rep_of(s.series);

        // 1. Staleness for the effective series (SPEC 6, step 1).
        if let Some(&idx) = self.index.get(&e) {
            if self.slots[idx as usize].deadline < arrival {
                self.fire_missing(idx, sink);
            }
        }

        // 2. Lazy retire of a received id that a representative now stands for (ADR 20).
        if e != s.series {
            if let Some(&idx) = self.index.get(&s.series) {
                self.retire_slot(idx, sink);
            }
        }

        // 3. Slot, subject to the series cap (ADR 7).
        let idx = match self.index.get(&e) {
            Some(&i) => i,
            None => {
                if self.index.len() >= self.max_series {
                    self.stats.over_cap += 1;
                    let lag_ms = lag_ms_of(arrival.saturating_sub(s.event_ns));
                    let acc = Acc::start(s, f::UNCHECKED, lag_ms, table.version(), false);
                    let r = acc_record(RecordKind::Sample, e, &acc, action::ANNOTATE, 0);
                    emit(&mut self.stats, sink, &r);
                    return;
                }
                let expected = table.config_for(e).expected_interval_ns;
                self.create_slot(e, expected)
            }
        };

        let cfg = table.config_for(e);
        let lag_ns = arrival.saturating_sub(s.event_ns).max(0);
        let lag_ms = lag_ms_of(lag_ns);

        // Global arrival window (SPEC 4.4).
        let gw = arrival.div_euclid(p.window_ns);
        if gw != self.global_window {
            self.global_window = gw;
            self.global_count = 0;
        }
        self.global_count = self.global_count.saturating_add(1);
        let global_over = self.global_count > u64::from(p.global_budget);

        // 4. Checks and state (SPEC 4.5 to 4.8).
        let (mut fl, in_order) = self.judge(idx, s, &cfg, &p, lag_ns);
        if in_order {
            self.heap_set(idx);
        }

        // 5. Window, ladder and emission (SPEC 4.4, 5).
        let version = table.version();
        let slot = &mut self.slots[idx as usize];
        let stats = &mut self.stats;

        let w = arrival.div_euclid(p.window_ns);
        let mut decay = false;
        if w != slot.window {
            flush_pending(slot, stats, sink);
            flush_drop(slot, stats, sink);
            slot.window = w;
            slot.win_count = 0;
            decay = true;
        }
        slot.win_count = slot.win_count.saturating_add(1);
        let target = rung_for(slot.win_count, cfg.budget);
        slot.rung = if decay {
            target.max(slot.rung.saturating_sub(1))
        } else {
            slot.rung.max(target)
        };
        if slot.win_count > cfg.budget || global_over {
            fl |= f::TOO_RAPID;
        }
        if table.cold_valid_at(arrival) {
            fl |= table.cold_flags_for(e);
        } else {
            fl |= f::UNCHECKED;
        }

        match slot.rung {
            0 => {
                flush_pending(slot, stats, sink);
                flush_drop(slot, stats, sink);
                let acc = Acc::start(s, fl, lag_ms, version, false);
                let act = if fl != 0 { action::ANNOTATE } else { action::PASS };
                let r = acc_record(RecordKind::Sample, e, &acc, act, 0);
                emit(stats, sink, &r);
            }
            1 => {
                flush_drop(slot, stats, sink);
                let same = !slot.pend_summary
                    && matches!(slot.pend, Some(ref a) if a.last_value.to_bits() == s.value.to_bits());
                if same {
                    if let Some(a) = slot.pend.as_mut() {
                        a.add(s, fl, lag_ms);
                    }
                } else {
                    flush_pending(slot, stats, sink);
                    slot.pend = Some(Acc::start(s, fl, lag_ms, version, false));
                    slot.pend_summary = false;
                }
            }
            2 => {
                flush_drop(slot, stats, sink);
                if slot.pend.is_some() && slot.pend_summary {
                    if let Some(a) = slot.pend.as_mut() {
                        a.add(s, fl, lag_ms);
                    }
                } else {
                    flush_pending(slot, stats, sink);
                    slot.pend = Some(Acc::start(s, fl, lag_ms, version, true));
                    slot.pend_summary = true;
                }
            }
            _ => {
                flush_pending(slot, stats, sink);
                let keep = u64::from(p.sample_keep.max(1));
                let k = slot.keep_seen;
                slot.keep_seen = k.saturating_add(1);
                if k.is_multiple_of(keep) {
                    let mut acc = Acc::start(s, fl, lag_ms, version, false);
                    if let Some(d) = slot.drop.take() {
                        acc.count = acc.count.saturating_add(d.count);
                        acc.first_seq = d.first_seq;
                        acc.first_event_ns = d.first_event_ns;
                        acc.first_arrival_ns = d.first_arrival_ns;
                        acc.flags |= d.flags;
                        acc.lag_ms = acc.lag_ms.max(d.lag_ms);
                    }
                    let r = acc_record(RecordKind::Sample, e, &acc, action::SAMPLE, 3);
                    emit(stats, sink, &r);
                } else if slot.drop.is_none() {
                    slot.drop = Some(DropAcc::start(s, fl, lag_ms, version));
                } else if let Some(d) = slot.drop.as_mut() {
                    d.add(s, fl, lag_ms);
                }
            }
        }
    }

    /// Hazards 3, 4, 5, 7 and 8, and the state update for in-order samples.
    /// Returns the sample's flags (without the ladder's flags) and whether it was in order.
    fn judge(&mut self, idx: u32, s: &Sample, cfg: &SeriesConfig, p: &crate::config::Params, lag_ns: i64) -> (u16, bool) {
        let slot = &mut self.slots[idx as usize];
        let finite = s.value.is_finite();
        let mut fl: u16 = 0;

        // Hazard 4 (bounds) and hazard 3 (type range, counter reset). Non-finite values are
        // corrupt, not overflowed (SPEC 4.5).
        if !finite || s.value < cfg.lo || s.value > cfg.hi {
            fl |= f::CORRUPT;
        }
        if finite && (s.value < cfg.type_min || s.value > cfg.type_max) {
            fl |= f::OVERFLOW;
        }
        if finite && slot.prev_valid {
            if (s.value - slot.prev).abs() > cfg.max_step {
                fl |= f::CORRUPT;
            }
            if cfg.monotonic && s.value < slot.prev {
                fl |= f::OVERFLOW;
            }
        }

        // Hazard 5: a sample is in order when both its sequence number and its event time
        // are at or past the newest seen (SPEC 4.6).
        let in_order = slot.seen == 0 || (s.seq > slot.last_seq && s.event_ns >= slot.last_event);
        if !in_order {
            fl |= f::OUT_OF_ORDER;
            return (fl, false);
        }

        if slot.seen > 0 {
            // Hazard 7: interval against the series' own baseline (SPEC 4.7).
            let interval = s.arrival_ns.saturating_sub(slot.last_arrival);
            let e_ns = slot.expected.max(1);
            let warm = slot.seen >= p.warmup;
            let deadline_span = i64::from(p.missing_factor).saturating_mul(e_ns);
            let late = warm
                && interval > i64::from(p.infrequent_factor).saturating_mul(e_ns)
                && interval <= deadline_span;
            // A gap past the deadline was already reported as MISSING; it must not teach
            // the baseline a long interval (SPEC 4.9).
            let silent = interval > deadline_span;
            if late {
                fl |= f::INFREQUENT;
                slot.infreq_streak = slot.infreq_streak.saturating_add(1);
                if slot.infreq_streak >= p.infreq_relearn {
                    // The slowdown is persistent: accept it as the new interval.
                    slot.expected = interval.max(1);
                    slot.infreq_streak = 0;
                }
            } else {
                slot.infreq_streak = 0;
                // Intervals shorter than half the declared one are a burst (hazard 6), not a
                // cadence: they must not pull the baseline down, or every normal interval
                // would then read as silent and the baseline could never recover.
                let floor = cfg.expected_interval_ns / 2;
                if !silent && interval >= floor {
                    slot.expected = (e_ns + (interval.saturating_sub(e_ns) >> 3)).max(1);
                }
            }
        }

        // Hazard 8: lag against the series' own baseline (SPEC 4.8).
        if slot.seen >= p.warmup
            && lag_ns > i64::from(p.delayed_factor).saturating_mul(slot.lag_base)
            && lag_ns.saturating_sub(slot.lag_base) > p.lag_margin_ns
        {
            fl |= f::DELAYED;
        }
        slot.lag_base = if slot.seen == 0 {
            lag_ns
        } else {
            slot.lag_base + ((lag_ns - slot.lag_base) >> 3)
        };

        // Commit the in-order state.
        slot.seen = slot.seen.saturating_add(1);
        slot.last_arrival = s.arrival_ns;
        slot.last_event = s.event_ns;
        slot.last_seq = s.seq;
        if finite {
            slot.prev = s.value;
        }
        slot.prev_valid = finite;
        slot.deadline = s
            .arrival_ns
            .saturating_add(i64::from(p.missing_factor).saturating_mul(slot.expected.max(1)));
        (fl, true)
    }

    /// Advances stream time to `now_ns`: every series whose staleness deadline has passed
    /// gets one `MISSING` record (SPEC 4.9). Call with the arrival time of each batch.
    pub fn tick<S: Sink>(&mut self, now_ns: i64, sink: &mut S) {
        while let Some(&idx) = self.heap.first() {
            if self.slots[idx as usize].deadline < now_ns {
                self.fire_missing(idx, sink);
            } else {
                break;
            }
        }
    }

    /// Retires a series explicitly: its pending records are flushed and its state is freed.
    /// No `MISSING` is emitted (ADR 20).
    pub fn retire<S: Sink>(&mut self, series: u64, sink: &mut S) {
        if let Some(&idx) = self.index.get(&series) {
            self.retire_slot(idx, sink);
        }
    }

    /// Emits every pending run, summary and dropped tail, in ascending series order.
    /// State is kept. Call at the end of a stream.
    pub fn flush<S: Sink>(&mut self, sink: &mut S) {
        let mut ids: Vec<(u64, u32)> = self.index.iter().map(|(&s, &i)| (s, i)).collect();
        ids.sort_unstable();
        for (_, idx) in ids {
            let slot = &mut self.slots[idx as usize];
            flush_pending(slot, &mut self.stats, sink);
            flush_drop(slot, &mut self.stats, sink);
        }
    }

    fn create_slot(&mut self, series: u64, expected: i64) -> u32 {
        let slot = Slot {
            series,
            seen: 0,
            last_arrival: 0,
            last_event: 0,
            last_seq: 0,
            prev: f64::NAN,
            prev_valid: false,
            expected,
            lag_base: 0,
            infreq_streak: 0,
            deadline: i64::MAX,
            heap_pos: NONE,
            window: i64::MIN,
            win_count: 0,
            rung: 0,
            pend: None,
            pend_summary: false,
            drop: None,
            keep_seen: 0,
        };
        let idx = match self.free.pop() {
            Some(i) => {
                self.slots[i as usize] = slot;
                i
            }
            None => {
                self.slots.push(slot);
                (self.slots.len() - 1) as u32
            }
        };
        self.index.insert(series, idx);
        idx
    }

    fn fire_missing<S: Sink>(&mut self, idx: u32, sink: &mut S) {
        self.heap_remove(idx);
        let version = self.table.version();
        let slot = &mut self.slots[idx as usize];
        let stats = &mut self.stats;
        flush_pending(slot, stats, sink);
        flush_drop(slot, stats, sink);
        let deadline = slot.deadline;
        let r = Record {
            kind: RecordKind::Missing,
            series: slot.series,
            first_seq: slot.last_seq,
            last_seq: slot.last_seq,
            first_event_ns: slot.last_event,
            last_event_ns: slot.last_event,
            first_arrival_ns: deadline,
            last_arrival_ns: deadline,
            value: f64::NAN,
            count: 1,
            sum: 0.0,
            min: f64::NAN,
            max: f64::NAN,
            sketch: Sketch::new(),
            verdict: verdict_for(f::MISSING, action::ANNOTATE, slot.rung, 0, 0, version),
        };
        slot.deadline = i64::MAX;
        stats.missing += 1;
        emit(stats, sink, &r);
    }

    fn retire_slot<S: Sink>(&mut self, idx: u32, sink: &mut S) {
        self.heap_remove(idx);
        let slot = &mut self.slots[idx as usize];
        flush_pending(slot, &mut self.stats, sink);
        flush_drop(slot, &mut self.stats, sink);
        let series = slot.series;
        slot.deadline = i64::MAX;
        self.index.remove(&series);
        self.free.push(idx);
        self.stats.retired += 1;
    }

    // ---- deadline heap -------------------------------------------------------------------

    #[inline]
    fn less(&self, a: u32, b: u32) -> bool {
        let sa = &self.slots[a as usize];
        let sb = &self.slots[b as usize];
        (sa.deadline, sa.series) < (sb.deadline, sb.series)
    }

    fn swap_heap(&mut self, i: usize, j: usize) {
        self.heap.swap(i, j);
        let a = self.heap[i];
        let b = self.heap[j];
        self.slots[a as usize].heap_pos = i as u32;
        self.slots[b as usize].heap_pos = j as u32;
    }

    fn sift_up(&mut self, mut i: usize) {
        while i > 0 {
            let parent = (i - 1) / 2;
            if self.less(self.heap[i], self.heap[parent]) {
                self.swap_heap(i, parent);
                i = parent;
            } else {
                break;
            }
        }
    }

    fn sift_down(&mut self, mut i: usize) {
        let n = self.heap.len();
        loop {
            let l = 2 * i + 1;
            if l >= n {
                break;
            }
            let r = l + 1;
            let m = if r < n && self.less(self.heap[r], self.heap[l]) { r } else { l };
            if self.less(self.heap[m], self.heap[i]) {
                self.swap_heap(i, m);
                i = m;
            } else {
                break;
            }
        }
    }

    /// Inserts or re-keys `idx` after its deadline changed.
    fn heap_set(&mut self, idx: u32) {
        let pos = self.slots[idx as usize].heap_pos;
        if pos == NONE {
            self.heap.push(idx);
            let i = self.heap.len() - 1;
            self.slots[idx as usize].heap_pos = i as u32;
            self.sift_up(i);
        } else {
            self.sift_up(pos as usize);
            let p = self.slots[idx as usize].heap_pos as usize;
            self.sift_down(p);
        }
    }

    fn heap_remove(&mut self, idx: u32) {
        let pos = self.slots[idx as usize].heap_pos;
        if pos == NONE {
            return;
        }
        let pos = pos as usize;
        let last = self.heap.len() - 1;
        if pos != last {
            self.swap_heap(pos, last);
        }
        self.heap.pop();
        self.slots[idx as usize].heap_pos = NONE;
        if pos < self.heap.len() {
            let moved = self.heap[pos];
            self.sift_up(pos);
            let p = self.slots[moved as usize].heap_pos as usize;
            self.sift_down(p);
        }
    }
}

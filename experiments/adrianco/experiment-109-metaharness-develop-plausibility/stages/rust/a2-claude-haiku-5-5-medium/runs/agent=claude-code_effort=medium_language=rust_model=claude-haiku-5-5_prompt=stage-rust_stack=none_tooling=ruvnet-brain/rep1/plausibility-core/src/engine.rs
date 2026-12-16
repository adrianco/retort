//! The hot path: `observe`, `tick` and `flush` (SPEC.md sections 4 to 7).
//!
//! Every output is a [`Record`] delivered to a [`Sink`]. A record stands for
//! `count` samples: a plain sample (count 1), a run of identical values
//! (dedup), a window summary (summarise), or a kept sample that stands for the
//! samples dropped before it (sample). Nothing is dropped without being counted.

use crate::sketch::Sketch;
use crate::thresholds::{Kind, SeriesThresholds, ThresholdTable};
use crate::verdict::{action, confidence_for, flags, Verdict, FORMAT_VERSION};
use crate::wheel::Wheel;

const NIL: u32 = u32::MAX;

/// One input sample. `seq` is optional; when absent only event order is checked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub series: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub seq: Option<u64>,
    pub value: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordKind {
    /// One sample (or a kept sample at rung 3, with `count - 1` samples it stands for).
    Sample,
    /// A run of identical values collapsed at rung 1.
    Run,
    /// A window summary at rung 2.
    Summary,
    /// A missing update, emitted at its deadline.
    Missing,
}

/// One output record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record {
    pub series: u64,
    pub kind: RecordKind,
    /// Arrival of the first and last sample represented (equal for a point record,
    /// the deadline for a missing record).
    pub first_ns: i64,
    pub last_ns: i64,
    /// Number of samples represented, including this record's own sample.
    pub count: u64,
    /// Last raw value (NaN when none).
    pub value: f64,
    /// Over finite values only: sum, min and max (0.0, NaN, NaN when none).
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    /// Summary records only; empty otherwise.
    pub sketch: Sketch,
    pub verdict: Verdict,
}

/// Receives output records. Implement it for a buffer, a socket, or a counter.
pub trait Sink {
    fn emit(&mut self, record: Record);
}

impl Sink for Vec<Record> {
    fn emit(&mut self, record: Record) {
        self.push(record);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Samples passed to `observe`.
    pub samples: u64,
    /// Records emitted.
    pub records: u64,
    /// Samples passed unchecked because the series table was full.
    pub unchecked: u64,
    /// Series currently tracked.
    pub series: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineConfig {
    /// Window length in ns for arrival counts, runs and summaries.
    pub window_ns: i64,
    /// Arrivals allowed across all series per window (0 disables the global check).
    pub global_budget: u32,
    /// Maximum number of series tracked. Further series pass unchecked.
    pub max_series: usize,
}

impl Default for EngineConfig {
    fn default() -> Self {
        EngineConfig { window_ns: 1_000_000_000, global_budget: 0, max_series: 100_000 }
    }
}

#[derive(Clone, Copy, Debug)]
struct Aggregate {
    summary: bool,
    rung: u8,
    count: u64,
    finite: u64,
    sum: f64,
    min: f64,
    max: f64,
    last_value: f64,
    first_ns: i64,
    last_ns: i64,
    flags: u16,
    lag_ms: u32,
    sketch: Sketch,
}

#[derive(Clone, Copy, Debug)]
struct Series {
    id: u64,
    has_arrival: bool,
    last_arrival: i64,
    has_event: bool,
    max_event: i64,
    has_seq: bool,
    max_seq: u64,
    has_value: bool,
    last_value: f64,
    missing_reported: bool,
    win_init: bool,
    win_idx: i64,
    win_count: u64,
    rung: u8,
    phase: u32,
    agg: Option<Aggregate>,
    pend_n: u64,
    pend_flags: u16,
    pend_lag_ms: u32,
    pend_last_ns: i64,
    pend_value: f64,
}

impl Series {
    fn new(id: u64) -> Self {
        Series {
            id,
            has_arrival: false,
            last_arrival: 0,
            has_event: false,
            max_event: 0,
            has_seq: false,
            max_seq: 0,
            has_value: false,
            last_value: f64::NAN,
            missing_reported: false,
            win_init: false,
            win_idx: 0,
            win_count: 0,
            rung: 0,
            phase: 0,
            agg: None,
            pend_n: 0,
            pend_flags: 0,
            pend_lag_ms: 0,
            pend_last_ns: 0,
            pend_value: f64::NAN,
        }
    }
}

/// Rung target for a window count (SPEC.md section 6). Budget 0 means no ladder.
fn target(count: u64, budget: u32) -> u8 {
    if budget == 0 {
        return 0;
    }
    let b = budget as u64;
    if count <= b {
        0
    } else if count <= 4 * b {
        1
    } else if count <= 16 * b {
        2
    } else {
        3
    }
}

fn finite_fields(value: f64) -> (f64, f64, f64) {
    if value.is_finite() {
        (value, value, value)
    } else {
        (0.0, f64::NAN, f64::NAN)
    }
}

fn lag_to_ms(lag_ns: i64) -> u32 {
    if lag_ns <= 0 {
        0
    } else {
        (lag_ns / 1_000_000).min(u32::MAX as i64) as u32
    }
}

fn suppressed_of(count: u64) -> u32 {
    (count.saturating_sub(1)).min(u32::MAX as u64) as u32
}

fn verdict_for(flags: u16, act: u8, count: u64, lag_ms: u32, rung: u8, version: u16) -> Verdict {
    Verdict {
        confidence: confidence_for(flags),
        action: act,
        flags,
        suppressed: suppressed_of(count),
        lag_ms,
        format_version: FORMAT_VERSION,
        rung,
        threshold_version: version,
    }
}

fn point_record(series: u64, arrival: i64, value: f64, v: Verdict) -> Record {
    let (sum, min, max) = finite_fields(value);
    Record {
        series,
        kind: RecordKind::Sample,
        first_ns: arrival,
        last_ns: arrival,
        count: 1 + v.suppressed as u64,
        value,
        sum,
        min,
        max,
        sketch: Sketch::new(),
        verdict: v,
    }
}

fn agg_record(series: u64, a: &Aggregate, version: u16) -> Record {
    let count = a.count;
    let kind = if a.summary {
        RecordKind::Summary
    } else if count >= 2 {
        RecordKind::Run
    } else {
        RecordKind::Sample
    };
    let mut fl = a.flags;
    if a.summary || count >= 2 {
        fl |= flags::SUMMARISED;
    }
    let act = if a.summary {
        action::SUMMARISE
    } else if count >= 2 {
        action::DEDUP
    } else if fl != 0 {
        action::ANNOTATE
    } else {
        action::PASS
    };
    let (sum, min, max) = if a.finite == 0 { (0.0, f64::NAN, f64::NAN) } else { (a.sum, a.min, a.max) };
    Record {
        series,
        kind,
        first_ns: a.first_ns,
        last_ns: a.last_ns,
        count,
        value: a.last_value,
        sum,
        min,
        max,
        sketch: if a.summary { a.sketch } else { Sketch::new() },
        verdict: verdict_for(fl, act, count, a.lag_ms, a.rung, version),
    }
}

/// Evaluate the per-sample checks that need only the series state
/// (hazards 3, 4, 5, 7, 8). Returns the flags and the lag in ms.
fn evaluate(ser: &mut Series, th: &SeriesThresholds, s: &Sample) -> (u16, u32) {
    let mut f = 0u16;
    let v = s.value;
    // Hazards 3 and 4: type, range and step (SPEC section 4.3, 4.4).
    if !v.is_finite() {
        f |= flags::CORRUPT;
    } else if v < th.min || v > th.max {
        f |= flags::OVERFLOW;
    } else {
        if ser.has_value {
            let last = ser.last_value;
            let decreased = v < last;
            if th.kind == Kind::Counter && decreased {
                f |= flags::OVERFLOW;
            }
            if th.max_step > 0.0 && !(th.kind == Kind::Counter && decreased) && (v - last).abs() > th.max_step {
                f |= flags::CORRUPT;
            }
        }
        ser.last_value = v;
        ser.has_value = true;
    }
    // Hazard 5: sequence and event order (SPEC section 4.5).
    if let Some(q) = s.seq {
        if ser.has_seq && q <= ser.max_seq {
            f |= flags::OUT_OF_ORDER;
        }
        if !ser.has_seq || q > ser.max_seq {
            ser.max_seq = q;
        }
        ser.has_seq = true;
    }
    if ser.has_event && s.event_ns < ser.max_event {
        f |= flags::OUT_OF_ORDER;
    }
    if !ser.has_event || s.event_ns > ser.max_event {
        ser.max_event = s.event_ns;
    }
    ser.has_event = true;
    // Hazard 8: lag (SPEC section 4.8).
    let lag = s.arrival_ns.saturating_sub(s.event_ns);
    if th.lag_limit_ns > 0 && lag > th.lag_limit_ns {
        f |= flags::DELAYED;
    }
    // Hazard 7: gap between arrivals (SPEC section 4.7).
    if th.expected_interval_ns > 0 && ser.has_arrival {
        let gap = s.arrival_ns.saturating_sub(ser.last_arrival);
        let limit = th.expected_interval_ns.saturating_mul(th.infrequent_factor as i64);
        if gap > limit {
            f |= flags::INFREQUENT;
        }
    }
    if !ser.has_arrival || s.arrival_ns > ser.last_arrival {
        ser.last_arrival = s.arrival_ns;
    }
    ser.has_arrival = true;
    (f, lag_to_ms(lag))
}

pub struct Engine {
    config: EngineConfig,
    table: ThresholdTable,
    keys: Vec<u64>,
    slots: Vec<u32>,
    series: Vec<Series>,
    stale: Wheel,
    window: Wheel,
    global_init: bool,
    global_win: i64,
    global_count: u64,
    stats: Stats,
}

impl Engine {
    /// Build an engine. All state is allocated here; `observe` never allocates.
    pub fn new(config: EngineConfig, table: ThresholdTable) -> Result<Self, &'static str> {
        if config.window_ns <= 0 {
            return Err("window_ns must be positive");
        }
        if config.max_series == 0 {
            return Err("max_series must be at least 1");
        }
        table.validate()?;
        let cap = (config.max_series * 2).next_power_of_two().max(2);
        Ok(Engine {
            config,
            table,
            keys: vec![0; cap],
            slots: vec![NIL; cap],
            series: Vec::with_capacity(config.max_series),
            stale: Wheel::new(config.max_series),
            window: Wheel::new(config.max_series),
            global_init: false,
            global_win: 0,
            global_count: 0,
            stats: Stats::default(),
        })
    }

    pub fn stats(&self) -> Stats {
        Stats { series: self.series.len(), ..self.stats }
    }

    pub fn config(&self) -> EngineConfig {
        self.config
    }

    /// Replace the threshold table. Takes effect for samples observed after the call.
    pub fn set_table(&mut self, table: ThresholdTable) -> Result<(), &'static str> {
        table.validate()?;
        self.table = table;
        Ok(())
    }

    fn lookup_or_insert(&mut self, id: u64) -> Option<usize> {
        let mask = self.keys.len() - 1;
        let mut i = (mix(id) as usize) & mask;
        loop {
            let v = self.slots[i];
            if v == NIL {
                if self.series.len() >= self.config.max_series {
                    return None;
                }
                let idx = self.series.len();
                self.series.push(Series::new(id));
                self.keys[i] = id;
                self.slots[i] = idx as u32;
                return Some(idx);
            }
            if self.keys[i] == id {
                return Some(v as usize);
            }
            i = (i + 1) & mask;
        }
    }

    /// Judge one sample. Timers are advanced to the sample's arrival time first,
    /// so output depends only on the input sequence.
    pub fn observe<S: Sink>(&mut self, s: Sample, out: &mut S) {
        self.stats.samples += 1;
        self.advance(s.arrival_ns, out);
        let version = self.table.version();
        let idx = match self.lookup_or_insert(s.series) {
            Some(i) => i,
            None => {
                self.stats.unchecked += 1;
                let v = verdict_for(flags::UNCHECKED, action::ANNOTATE, 1, 0, 0, version);
                emit(&mut self.stats, out, point_record(s.series, s.arrival_ns, s.value, v));
                return;
            }
        };
        let th = *self.table.lookup(s.series);
        let arrival = s.arrival_ns;
        let window_ns = self.config.window_ns;

        // Global arrival budget (hazard 6, across series).
        let gw = arrival.div_euclid(window_ns);
        if !self.global_init || gw > self.global_win {
            self.global_init = true;
            self.global_win = gw;
            self.global_count = 0;
        }
        self.global_count = self.global_count.saturating_add(1);
        let mut f = 0u16;
        if self.config.global_budget > 0 && self.global_count > self.config.global_budget as u64 {
            f |= flags::TOO_RAPID;
        }

        let (sf, lag_ms) = evaluate(&mut self.series[idx], &th, &s);
        f |= sf;

        // Staleness timer re-armed from this arrival (hazard 1).
        {
            let ser = &mut self.series[idx];
            ser.missing_reported = false;
        }
        self.stale.remove(idx as u32);
        if th.stale_ns > 0 {
            self.stale.insert(idx as u32, arrival.saturating_add(th.stale_ns));
        }

        // Window roll and rung selection (hazard 6 per series, SPEC section 6).
        let (before, new_rung, win_idx) = {
            let ser = &mut self.series[idx];
            let before = ser.rung;
            let w = arrival.div_euclid(window_ns);
            if !ser.win_init {
                ser.win_init = true;
                ser.win_idx = w;
                ser.win_count = 0;
            } else if w > ser.win_idx {
                let elapsed = w - ser.win_idx;
                let base = if elapsed == 1 { target(ser.win_count, th.budget) } else { 0 };
                let dec = elapsed.min(255) as u8;
                ser.rung = base.max(ser.rung.saturating_sub(dec));
                ser.win_idx = w;
                ser.win_count = 0;
            }
            ser.win_count = ser.win_count.saturating_add(1);
            if th.budget > 0 && ser.win_count > th.budget as u64 {
                f |= flags::TOO_RAPID;
            }
            let rung = ser.rung.max(target(ser.win_count, th.budget));
            (before, rung, ser.win_idx)
        };
        if new_rung != before {
            if before == 3 {
                self.flush_pending(idx, out);
            }
            self.close_agg(idx, out);
        }
        self.series[idx].rung = new_rung;

        match new_rung {
            0 => {
                let act = if f != 0 { action::ANNOTATE } else { action::PASS };
                let v = verdict_for(f, act, 1, lag_ms, 0, version);
                emit(&mut self.stats, out, point_record(s.series, arrival, s.value, v));
            }
            1 | 2 => {
                let summary = new_rung == 2;
                // a run only absorbs identical values: a different value closes it
                let differs = new_rung == 1
                    && self.series[idx]
                        .agg
                        .as_ref()
                        .is_some_and(|a| a.last_value.to_bits() != s.value.to_bits());
                if differs {
                    self.close_agg(idx, out);
                }
                let window_end = win_idx.saturating_add(1).saturating_mul(window_ns);
                let ser = &mut self.series[idx];
                match ser.agg.as_mut() {
                    Some(agg) => absorb(agg, arrival, s.value, f, lag_ms),
                    None => {
                        let mut agg = Aggregate {
                            summary,
                            rung: new_rung,
                            count: 0,
                            finite: 0,
                            sum: 0.0,
                            min: f64::NAN,
                            max: f64::NAN,
                            last_value: f64::NAN,
                            first_ns: arrival,
                            last_ns: arrival,
                            flags: 0,
                            lag_ms: 0,
                            sketch: Sketch::new(),
                        };
                        absorb(&mut agg, arrival, s.value, f, lag_ms);
                        ser.agg = Some(agg);
                        self.window.insert(idx as u32, window_end);
                    }
                }
            }
            _ => {
                let ser = &mut self.series[idx];
                if ser.phase == 0 {
                    let dropped = ser.pend_n;
                    let mut fl = f | ser.pend_flags;
                    if dropped > 0 {
                        fl |= flags::SUMMARISED;
                    }
                    let lag = lag_ms.max(ser.pend_lag_ms);
                    let act = action::SAMPLE;
                    let v = verdict_for(fl, act, dropped + 1, lag, 3, version);
                    ser.pend_n = 0;
                    ser.pend_flags = 0;
                    ser.pend_lag_ms = 0;
                    emit(&mut self.stats, out, point_record(s.series, arrival, s.value, v));
                } else {
                    ser.pend_n += 1;
                    ser.pend_flags |= f;
                    ser.pend_lag_ms = ser.pend_lag_ms.max(lag_ms);
                    ser.pend_last_ns = arrival;
                    ser.pend_value = s.value;
                }
                let keep = th.sample_keep.max(1);
                ser.phase = (ser.phase + 1) % keep;
            }
        }
    }

    /// Advance timers to `now_ns`: emits MISSING records whose deadline has passed
    /// and closes runs and summaries whose window has ended.
    pub fn tick<S: Sink>(&mut self, now_ns: i64, out: &mut S) {
        self.advance(now_ns, out);
    }

    /// End of stream: close every open run, summary and sampling group.
    pub fn flush<S: Sink>(&mut self, out: &mut S) {
        let version = self.table.version();
        for idx in 0..self.series.len() {
            self.window.remove(idx as u32);
            let ser = &mut self.series[idx];
            if let Some(agg) = ser.agg.take() {
                emit(&mut self.stats, out, agg_record(ser.id, &agg, version));
            }
            if let Some(r) = pending_record(ser, version) {
                emit(&mut self.stats, out, r);
            }
        }
    }

    fn advance<S: Sink>(&mut self, now_ns: i64, out: &mut S) {
        let version = self.table.version();
        let Engine { stale, window, series, stats, .. } = self;
        stale.advance(now_ns, |idx, due| {
            let ser = &mut series[idx as usize];
            if !ser.missing_reported {
                ser.missing_reported = true;
                let v = verdict_for(flags::MISSING, action::ANNOTATE, 1, 0, ser.rung, version);
                let value = if ser.has_value { ser.last_value } else { f64::NAN };
                let mut rec = point_record(ser.id, due, value, v);
                rec.kind = RecordKind::Missing;
                emit(stats, out, rec);
            }
        });
        window.advance(now_ns, |idx, _due| {
            let ser = &mut series[idx as usize];
            if let Some(agg) = ser.agg.take() {
                emit(stats, out, agg_record(ser.id, &agg, version));
            }
        });
    }

    fn close_agg<S: Sink>(&mut self, idx: usize, out: &mut S) {
        self.window.remove(idx as u32);
        let version = self.table.version();
        let ser = &mut self.series[idx];
        if let Some(agg) = ser.agg.take() {
            emit(&mut self.stats, out, agg_record(ser.id, &agg, version));
        }
    }

    fn flush_pending<S: Sink>(&mut self, idx: usize, out: &mut S) {
        let version = self.table.version();
        let ser = &mut self.series[idx];
        if let Some(r) = pending_record(ser, version) {
            emit(&mut self.stats, out, r);
        }
    }
}

fn emit<S: Sink>(stats: &mut Stats, out: &mut S, record: Record) {
    stats.records += 1;
    out.emit(record);
}

fn absorb(agg: &mut Aggregate, arrival: i64, value: f64, f: u16, lag_ms: u32) {
    if agg.count == 0 {
        agg.first_ns = arrival;
    }
    agg.count = agg.count.saturating_add(1);
    agg.last_ns = arrival;
    agg.last_value = value;
    agg.flags |= f;
    agg.lag_ms = agg.lag_ms.max(lag_ms);
    if value.is_finite() {
        if agg.finite == 0 {
            agg.sum = value;
            agg.min = value;
            agg.max = value;
        } else {
            agg.sum += value;
            if value < agg.min {
                agg.min = value;
            }
            if value > agg.max {
                agg.max = value;
            }
        }
        agg.finite += 1;
        if agg.summary {
            agg.sketch.insert(value);
        }
    }
}

/// The dropped-sample group of a series at rung 3 that has not been reported.
/// It is reported with its last dropped sample as the representative.
fn pending_record(ser: &mut Series, version: u16) -> Option<Record> {
    if ser.pend_n == 0 {
        return None;
    }
    let n = ser.pend_n;
    let mut fl = ser.pend_flags;
    if n > 1 {
        fl |= flags::SUMMARISED;
    }
    let v = verdict_for(fl, action::SAMPLE, n, ser.pend_lag_ms, 3, version);
    let rec = point_record(ser.id, ser.pend_last_ns, ser.pend_value, v);
    ser.pend_n = 0;
    ser.pend_flags = 0;
    ser.pend_lag_ms = 0;
    Some(rec)
}

/// SplitMix64 finaliser: a fixed, portable hash for the series index.
fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

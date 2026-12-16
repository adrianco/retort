//! The hot path: `Core::observe` / `Core::tick` / `Core::flush` (SPEC.md).
//!
//! No I/O, no clocks, no allocation after construction. All time arithmetic is
//! integer; floats are only compared, bit-compared, subtracted (max_step) and
//! summed (summary sum), per ADR 5.

use crate::sketch::{self, Sketch, BUCKETS};
use crate::table::{Kind, SeriesCfg, SeriesPatch, Table, TablePatch};
use crate::verdict::{confidence_for, flags as F, Action, Verdict, FORMAT_VERSION};

/// Construction-time capacity parameters (not part of the threshold table).
#[derive(Clone, Copy, Debug)]
pub struct Params {
    /// Hard cap on tracked series (ADR 7).
    pub max_series: usize,
    /// Number of quantile sketches available to series on the summarise rung.
    pub sketch_pool: usize,
}

impl Default for Params {
    fn default() -> Self {
        Params { max_series: 100_000, sketch_pool: 256 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub series: u64,
    pub seq: Option<u64>,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub value: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecKind {
    Sample,
    Run,
    Summary,
    Missing,
}

impl RecKind {
    pub fn name(self) -> &'static str {
        match self {
            RecKind::Sample => "sample",
            RecKind::Run => "run",
            RecKind::Summary => "summary",
            RecKind::Missing => "missing",
        }
    }
}

/// One emitted output record. `first_ns`/`last_ns` are ARRIVAL times (the
/// deadline for `missing`); `event_ns` is the event time of the last sample.
#[derive(Clone, Copy, Debug)]
pub struct Record {
    pub kind: RecKind,
    pub series: u64,
    pub first_ns: i64,
    pub last_ns: i64,
    pub event_ns: i64,
    /// Samples represented: 1 + verdict.suppressed (1 for `missing`).
    pub count: u32,
    pub value: f64,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub p50: f64,
    pub p99: f64,
    pub verdict: Verdict,
}

#[inline]
fn feq(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
}

impl Record {
    /// Field-by-field equality with f64 compared by bit pattern, all NaNs equal (ADR 4).
    pub fn same(&self, o: &Record) -> bool {
        self.kind == o.kind
            && self.series == o.series
            && self.first_ns == o.first_ns
            && self.last_ns == o.last_ns
            && self.event_ns == o.event_ns
            && self.count == o.count
            && feq(self.value, o.value)
            && feq(self.sum, o.sum)
            && feq(self.min, o.min)
            && feq(self.max, o.max)
            && feq(self.p50, o.p50)
            && feq(self.p99, o.p99)
            && self.verdict == o.verdict
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PKind {
    None,
    Run,
    Summary,
    Drops,
}

#[derive(Clone, Copy)]
struct Pend {
    kind: PKind,
    count: u32,
    first_ns: i64,
    last_ns: i64,
    event_ns: i64,
    value: f64,
    sum: f64,
    min: f64,
    max: f64,
    flags: u16,
    lag_max_ns: i64,
    rung: u8,
    /// End of the window the pending record belongs to.
    end_ns: i64,
    sketch: u32,
    sketch_n: u64,
}

const NO_SKETCH: u32 = u32::MAX;

impl Pend {
    const EMPTY: Pend = Pend {
        kind: PKind::None,
        count: 0,
        first_ns: 0,
        last_ns: 0,
        event_ns: 0,
        value: 0.0,
        sum: 0.0,
        min: f64::INFINITY,
        max: f64::NEG_INFINITY,
        flags: 0,
        lag_max_ns: 0,
        rung: 0,
        end_ns: i64::MAX,
        sketch: NO_SKETCH,
        sketch_n: 0,
    };
}

struct Slot {
    id: u64,
    cfg: SeriesCfg,
    has_seq: bool,
    last_seq: u64,
    has_event: bool,
    last_event_ns: i64,
    has_arrival: bool,
    last_arrival_ns: i64,
    has_prev: bool,
    prev: f64,
    win_init: bool,
    win: i64,
    win_count: u32,
    rung: u8,
    armed: bool,
    stale_deadline: i64,
    keep_ctr: u32,
    pend: Pend,
}

struct Pool {
    bufs: Vec<Sketch>,
    free: Vec<u32>,
}

impl Pool {
    fn new(n: usize) -> Pool {
        let mut free = Vec::with_capacity(n);
        for i in (0..n as u32).rev() {
            free.push(i);
        }
        Pool { bufs: vec![[0u32; BUCKETS]; n], free }
    }
    #[inline]
    fn take(&mut self) -> u32 {
        self.free.pop().unwrap_or(NO_SKETCH)
    }
    #[inline]
    fn give(&mut self, i: u32) {
        if i != NO_SKETCH {
            self.bufs[i as usize] = [0u32; BUCKETS];
            self.free.push(i);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub series: u64,
    /// Samples that passed `UNCHECKED` because the series cap was reached.
    pub untracked: u64,
    pub samples: u64,
    pub records: u64,
}

pub struct Core {
    table: Table,
    slots: Vec<Slot>,
    due: Vec<i64>,
    index: Vec<u32>,
    shift: u32,
    max_series: usize,
    pool: Pool,
    now: i64,
    gwin: i64,
    gwin_init: bool,
    gcount: u32,
    stats: Stats,
}

#[inline]
fn target(count: u32, budget: u32) -> u8 {
    let c = count as u64;
    let b = budget as u64;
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

#[inline]
fn lag_ms_of(lag_ns: i64) -> u32 {
    let ms = lag_ns / 1_000_000;
    if ms > u32::MAX as i64 {
        u32::MAX
    } else {
        ms as u32
    }
}

fn emit_pend<S: FnMut(&Record)>(
    slot_id: u64,
    p: &mut Pend,
    pool: &mut Pool,
    version: u16,
    sink: &mut S,
) {
    if p.kind == PKind::None {
        return;
    }
    let mut fl = p.flags;
    if p.count > 1 {
        fl |= F::SUMMARISED;
    }
    let kind = if p.kind == PKind::Run { RecKind::Run } else { RecKind::Summary };
    let (action, sum, min, max, p50, p99) = match p.kind {
        PKind::Run => (Action::Dedup, 0.0, 0.0, 0.0, 0.0, 0.0),
        PKind::Summary => {
            let (a, b) = if p.sketch != NO_SKETCH {
                let s = &pool.bufs[p.sketch as usize];
                (sketch::quantile(s, p.sketch_n, 50), sketch::quantile(s, p.sketch_n, 99))
            } else {
                (0.0, 0.0)
            };
            (Action::Summarise, p.sum, p.min, p.max, a, b)
        }
        _ => (Action::Sample, p.sum, p.min, p.max, 0.0, 0.0),
    };
    let rec = Record {
        kind,
        series: slot_id,
        first_ns: p.first_ns,
        last_ns: p.last_ns,
        event_ns: p.event_ns,
        count: p.count,
        value: p.value,
        sum,
        min,
        max,
        p50,
        p99,
        verdict: Verdict {
            confidence: confidence_for(fl),
            action,
            flags: fl,
            suppressed: p.count - 1,
            lag_ms: lag_ms_of(p.lag_max_ns),
            format_version: FORMAT_VERSION,
            rung: p.rung,
            threshold_version: version,
        },
    };
    sink(&rec);
    pool.give(p.sketch);
    *p = Pend::EMPTY;
}

impl Core {
    pub fn new(params: Params) -> Core {
        let max_series = params.max_series.max(1);
        let cap = (max_series * 2).next_power_of_two().max(16);
        let shift = 64 - cap.trailing_zeros();
        Core {
            table: Table::default(),
            slots: Vec::with_capacity(max_series),
            due: Vec::with_capacity(max_series),
            index: vec![0u32; cap],
            shift,
            max_series,
            pool: Pool::new(params.sketch_pool),
            now: i64::MIN,
            gwin: 0,
            gwin_init: false,
            gcount: 0,
            stats: Stats::default(),
        }
    }

    pub fn table(&self) -> &Table {
        &self.table
    }

    pub fn stats(&self) -> Stats {
        let mut s = self.stats;
        s.series = self.slots.len() as u64;
        s
    }

    /// Apply a `table` record (new series defaults, version, global params).
    pub fn set_table(&mut self, p: &TablePatch) {
        self.table.apply(p);
    }

    #[inline]
    fn find(&self, id: u64) -> Option<usize> {
        let mask = self.index.len() - 1;
        let mut i = (id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> self.shift) as usize;
        loop {
            let e = self.index[i];
            if e == 0 {
                return None;
            }
            let si = (e - 1) as usize;
            if self.slots[si].id == id {
                return Some(si);
            }
            i = (i + 1) & mask;
        }
    }

    fn insert(&mut self, id: u64) -> Option<usize> {
        if self.slots.len() >= self.max_series {
            return None;
        }
        let mask = self.index.len() - 1;
        let mut i = (id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> self.shift) as usize;
        while self.index[i] != 0 {
            i = (i + 1) & mask;
        }
        let si = self.slots.len();
        self.slots.push(Slot {
            id,
            cfg: self.table.defaults,
            has_seq: false,
            last_seq: 0,
            has_event: false,
            last_event_ns: 0,
            has_arrival: false,
            last_arrival_ns: 0,
            has_prev: false,
            prev: 0.0,
            win_init: false,
            win: 0,
            win_count: 0,
            rung: 0,
            armed: false,
            stale_deadline: i64::MAX,
            keep_ctr: 0,
            pend: Pend::EMPTY,
        });
        self.due.push(i64::MAX);
        self.index[i] = (si + 1) as u32;
        Some(si)
    }

    /// Apply a `series` record. Returns false if the series cap rejected it.
    pub fn configure_series(&mut self, id: u64, p: &SeriesPatch) -> bool {
        let si = match self.find(id) {
            Some(s) => s,
            None => match self.insert(id) {
                Some(s) => s,
                None => return false,
            },
        };
        self.slots[si].cfg.apply(p);
        true
    }

    pub fn series_cfg(&self, id: u64) -> Option<SeriesCfg> {
        self.find(id).map(|i| self.slots[i].cfg)
    }

    #[inline]
    fn set_due(&mut self, si: usize) {
        let s = &self.slots[si];
        let a = if s.armed { s.stale_deadline } else { i64::MAX };
        let b = if s.pend.kind != PKind::None { s.pend.end_ns } else { i64::MAX };
        self.due[si] = if a < b { a } else { b };
    }

    /// Judge one sample. Returns the verdict for this sample; zero or more
    /// output records (including flushed earlier runs/summaries) go to `sink`.
    pub fn observe<S: FnMut(&Record)>(&mut self, s: &Sample, sink: &mut S) -> Verdict {
        self.stats.samples += 1;
        if s.arrival_ns > self.now {
            self.now = s.arrival_ns;
        }
        let version = self.table.version;
        let window_ns = self.table.window_ns;
        let w_arr = s.arrival_ns.div_euclid(window_ns);

        // Global window count (counts every sample, tracked or not).
        if !self.gwin_init {
            self.gwin_init = true;
            self.gwin = w_arr;
        } else if w_arr > self.gwin {
            self.gwin = w_arr;
            self.gcount = 0;
        }
        self.gcount = self.gcount.saturating_add(1);
        let global_rapid = self.gcount > self.table.global_budget;

        let lag_ns = {
            let l = s.arrival_ns.saturating_sub(s.event_ns);
            if l < 0 {
                0
            } else {
                l
            }
        };

        let si = match self.find(s.series) {
            Some(i) => i,
            None => match self.insert(s.series) {
                Some(i) => i,
                None => {
                    // Cap reached: pass unchecked, counted (ADR 7).
                    self.stats.untracked += 1;
                    let mut fl = F::UNCHECKED;
                    if global_rapid {
                        fl |= F::TOO_RAPID;
                    }
                    let v = Verdict {
                        confidence: confidence_for(fl),
                        action: Action::Annotate,
                        flags: fl,
                        suppressed: 0,
                        lag_ms: lag_ms_of(lag_ns),
                        format_version: FORMAT_VERSION,
                        rung: 0,
                        threshold_version: version,
                    };
                    self.stats.records += 1;
                    sink(&Record {
                        kind: RecKind::Sample,
                        series: s.series,
                        first_ns: s.arrival_ns,
                        last_ns: s.arrival_ns,
                        event_ns: s.event_ns,
                        count: 1,
                        value: s.value,
                        sum: 0.0,
                        min: 0.0,
                        max: 0.0,
                        p50: 0.0,
                        p99: 0.0,
                        verdict: v,
                    });
                    return v;
                }
            },
        };

        let cold_enabled = self.table.cold_enabled;
        let cold_ok = self.now <= self.table.cold_valid_until_ns;
        let sample_keep = if self.table.sample_keep == 0 { 1 } else { self.table.sample_keep };
        let pool = &mut self.pool;
        let mut recs = 0u64;
        let mut counting = |r: &Record| {
            recs += 1;
            sink(r)
        };
        let slot = &mut self.slots[si];
        let cfg = slot.cfg;

        // --- ladder: window roll (ADR 6) ---
        let mut w = w_arr;
        if !slot.win_init {
            slot.win_init = true;
            slot.win = w;
        } else if w > slot.win {
            emit_pend(slot.id, &mut slot.pend, pool, version, &mut counting);
            let t = target(slot.win_count, cfg.budget);
            let down = slot.rung.saturating_sub(1);
            let mut r = if t > down { t } else { down };
            let skipped = (w - slot.win - 1).min(3) as u8;
            r = r.saturating_sub(skipped);
            slot.rung = r;
            slot.win_count = 0;
            slot.win = w;
        } else {
            w = slot.win;
        }
        slot.win_count = slot.win_count.saturating_add(1);
        let t = target(slot.win_count, cfg.budget);
        if t > slot.rung {
            slot.rung = t;
        }
        let rung = slot.rung;

        // --- the seven hot-path checks ---
        let mut f: u16 = 0;
        if slot.win_count > cfg.budget || global_rapid {
            f |= F::TOO_RAPID;
        }
        if lag_ns > cfg.lag_limit_ns {
            f |= F::DELAYED;
        }
        if slot.has_arrival && s.arrival_ns.saturating_sub(slot.last_arrival_ns) > cfg.max_interval_ns {
            f |= F::INFREQUENT;
        }
        let ooo = match (s.seq, slot.has_seq) {
            (Some(q), true) => q <= slot.last_seq,
            _ => slot.has_event && s.event_ns < slot.last_event_ns,
        };
        if ooo {
            f |= F::OUT_OF_ORDER;
        }
        let in_order = !ooo;
        let v = s.value;
        let mut accept = false;
        if !v.is_finite() {
            f |= F::CORRUPTED;
        } else {
            let mut over = false;
            let mut reset = false;
            if v > cfg.overflow_at || (cfg.min >= 0.0 && v < 0.0) {
                over = true;
            }
            if in_order && cfg.kind == Kind::Counter && slot.has_prev && v < slot.prev {
                over = true;
                reset = true;
            }
            if over {
                f |= F::OVERFLOWED;
                accept = reset;
            } else if v < cfg.min || v > cfg.max {
                f |= F::CORRUPTED;
            } else if in_order && slot.has_prev && (v - slot.prev).abs() > cfg.max_step {
                f |= F::CORRUPTED;
            } else {
                accept = true;
            }
        }
        if cold_enabled {
            if cold_ok {
                f |= cfg.cold_flags & F::COLD_MASK;
            } else {
                f |= F::UNCHECKED;
            }
        }

        // --- state update ---
        if in_order {
            if let Some(q) = s.seq {
                slot.has_seq = true;
                slot.last_seq = q;
            }
            slot.has_event = true;
            slot.last_event_ns = s.event_ns;
            if accept {
                slot.has_prev = true;
                slot.prev = v;
            }
        }
        if !slot.has_arrival || s.arrival_ns > slot.last_arrival_ns {
            slot.last_arrival_ns = s.arrival_ns;
        }
        slot.has_arrival = true;
        slot.armed = true;
        slot.stale_deadline = slot.last_arrival_ns.saturating_add(cfg.stale_ns);

        // --- verdict for this sample ---
        let action = match rung {
            0 => {
                if f != 0 {
                    Action::Annotate
                } else {
                    Action::Pass
                }
            }
            1 => Action::Dedup,
            2 => Action::Summarise,
            _ => Action::Sample,
        };
        let verdict = Verdict {
            confidence: confidence_for(f),
            action,
            flags: f,
            suppressed: 0,
            lag_ms: lag_ms_of(lag_ns),
            format_version: FORMAT_VERSION,
            rung,
            threshold_version: version,
        };

        // --- emission by rung ---
        let end_ns = (w.saturating_add(1)).saturating_mul(window_ns);
        match rung {
            0 => {
                emit_pend(slot.id, &mut slot.pend, pool, version, &mut counting);
                counting(&Record {
                    kind: RecKind::Sample,
                    series: slot.id,
                    first_ns: s.arrival_ns,
                    last_ns: s.arrival_ns,
                    event_ns: s.event_ns,
                    count: 1,
                    value: v,
                    sum: 0.0,
                    min: 0.0,
                    max: 0.0,
                    p50: 0.0,
                    p99: 0.0,
                    verdict,
                });
            }
            1 => {
                if slot.pend.kind == PKind::Run && slot.pend.value.to_bits() == v.to_bits() {
                    let p = &mut slot.pend;
                    p.count = p.count.saturating_add(1);
                    p.last_ns = s.arrival_ns;
                    p.event_ns = s.event_ns;
                    p.flags |= f;
                    if lag_ns > p.lag_max_ns {
                        p.lag_max_ns = lag_ns;
                    }
                } else {
                    emit_pend(slot.id, &mut slot.pend, pool, version, &mut counting);
                    slot.pend = Pend {
                        kind: PKind::Run,
                        count: 1,
                        first_ns: s.arrival_ns,
                        last_ns: s.arrival_ns,
                        event_ns: s.event_ns,
                        value: v,
                        flags: f,
                        lag_max_ns: lag_ns,
                        rung,
                        end_ns,
                        ..Pend::EMPTY
                    };
                }
            }
            2 => {
                if slot.pend.kind != PKind::Summary {
                    emit_pend(slot.id, &mut slot.pend, pool, version, &mut counting);
                    slot.pend = Pend {
                        kind: PKind::Summary,
                        first_ns: s.arrival_ns,
                        rung,
                        end_ns,
                        sketch: pool.take(),
                        ..Pend::EMPTY
                    };
                }
                accumulate(&mut slot.pend, pool, s, v, f, lag_ns);
            }
            _ => {
                let ctr = slot.keep_ctr;
                slot.keep_ctr = slot.keep_ctr.wrapping_add(1);
                if slot.pend.kind != PKind::Drops {
                    emit_pend(slot.id, &mut slot.pend, pool, version, &mut counting);
                }
                if ctr % sample_keep == 0 {
                    let (dropped, dflags, dlag) = if slot.pend.kind == PKind::Drops {
                        (slot.pend.count, slot.pend.flags, slot.pend.lag_max_ns)
                    } else {
                        (0, 0, 0)
                    };
                    slot.pend = Pend::EMPTY;
                    let mut fl = f | dflags;
                    if dropped > 0 {
                        fl |= F::SUMMARISED;
                    }
                    let lmax = if dlag > lag_ns { dlag } else { lag_ns };
                    counting(&Record {
                        kind: RecKind::Sample,
                        series: slot.id,
                        first_ns: s.arrival_ns,
                        last_ns: s.arrival_ns,
                        event_ns: s.event_ns,
                        count: dropped.saturating_add(1),
                        value: v,
                        sum: 0.0,
                        min: 0.0,
                        max: 0.0,
                        p50: 0.0,
                        p99: 0.0,
                        verdict: Verdict {
                            confidence: confidence_for(fl),
                            action: Action::Sample,
                            flags: fl,
                            suppressed: dropped,
                            lag_ms: lag_ms_of(lmax),
                            format_version: FORMAT_VERSION,
                            rung,
                            threshold_version: version,
                        },
                    });
                } else {
                    if slot.pend.kind != PKind::Drops {
                        slot.pend = Pend {
                            kind: PKind::Drops,
                            first_ns: s.arrival_ns,
                            rung,
                            end_ns,
                            sketch: NO_SKETCH,
                            ..Pend::EMPTY
                        };
                    }
                    accumulate(&mut slot.pend, pool, s, v, f, lag_ns);
                }
            }
        }
        self.stats.records += recs;
        self.set_due(si);
        verdict
    }

    /// Advance stream time: flush runs/summaries whose window has ended and
    /// emit `missing` records for series past their staleness deadline.
    /// Series are visited in table-slot order (order of first appearance).
    pub fn tick<S: FnMut(&Record)>(&mut self, now_ns: i64, sink: &mut S) {
        if now_ns > self.now {
            self.now = now_ns;
        }
        let now = self.now;
        let version = self.table.version;
        let mut recs = 0u64;
        for si in 0..self.slots.len() {
            if self.due[si] > now {
                continue;
            }
            let slot = &mut self.slots[si];
            if slot.pend.kind != PKind::None && slot.pend.end_ns <= now {
                recs += 1;
                emit_pend(slot.id, &mut slot.pend, &mut self.pool, version, sink);
            }
            if slot.armed && slot.stale_deadline <= now {
                slot.armed = false;
                let fl = F::MISSING;
                recs += 1;
                sink(&Record {
                    kind: RecKind::Missing,
                    series: slot.id,
                    first_ns: slot.stale_deadline,
                    last_ns: slot.stale_deadline,
                    event_ns: slot.stale_deadline,
                    count: 1,
                    value: 0.0,
                    sum: 0.0,
                    min: 0.0,
                    max: 0.0,
                    p50: 0.0,
                    p99: 0.0,
                    verdict: Verdict {
                        confidence: confidence_for(fl),
                        action: Action::Annotate,
                        flags: fl,
                        suppressed: 0,
                        lag_ms: 0,
                        format_version: FORMAT_VERSION,
                        rung: slot.rung,
                        threshold_version: version,
                    },
                });
            }
            self.set_due(si);
        }
        self.stats.records += recs;
    }

    /// Emit every pending run/summary regardless of window (end of input).
    pub fn flush<S: FnMut(&Record)>(&mut self, sink: &mut S) {
        let version = self.table.version;
        let mut recs = 0u64;
        for si in 0..self.slots.len() {
            let slot = &mut self.slots[si];
            if slot.pend.kind != PKind::None {
                recs += 1;
                emit_pend(slot.id, &mut slot.pend, &mut self.pool, version, sink);
                self.set_due(si);
            }
        }
        self.stats.records += recs;
    }
}

#[inline]
fn accumulate(p: &mut Pend, pool: &mut Pool, s: &Sample, v: f64, f: u16, lag_ns: i64) {
    p.count = p.count.saturating_add(1);
    p.last_ns = s.arrival_ns;
    p.event_ns = s.event_ns;
    p.value = v;
    p.sum += v;
    if v < p.min {
        p.min = v;
    }
    if v > p.max {
        p.max = v;
    }
    p.flags |= f;
    if lag_ns > p.lag_max_ns {
        p.lag_max_ns = lag_ns;
    }
    if p.sketch != NO_SKETCH && v.is_finite() {
        let b = sketch::bucket_of(v);
        let c = &mut pool.bufs[p.sketch as usize][b];
        *c = c.saturating_add(1);
        p.sketch_n += 1;
    }
}

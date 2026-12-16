//! The hot path state machine. See SPEC.md for the normative rules.

use crate::sketch::{self, BUCKETS};
use crate::table::{SeriesConfig, SeriesKind, ThresholdTable};
use crate::verdict::{action, flags, Verdict, FORMAT_VERSION};

/// One input sample. `arrival_ns` must be non-decreasing across calls.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub series: u64,
    pub has_seq: bool,
    pub seq: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub value: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sample,
    Run,
    Summary,
    Missing,
}

/// An output record. It stands for `1 + verdict.suppressed` input samples
/// (a `Missing` record stands for none).
#[derive(Clone, Copy, Debug)]
pub struct Record {
    pub kind: Kind,
    pub series: u64,
    /// Arrival time of the first covered sample (the deadline for `Missing`).
    pub first_ns: i64,
    /// Arrival time of the last covered sample (the deadline for `Missing`).
    pub last_ns: i64,
    /// Sample value; for run the repeated value; for summary the last value; NaN for missing.
    pub value: f64,
    /// Summary only (NaN otherwise): exact sum of finite values, min, max, sketch quantiles.
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub p50: f64,
    pub p99: f64,
    pub verdict: Verdict,
}

pub trait Sink {
    fn emit(&mut self, r: &Record);
}
impl<F: FnMut(&Record)> Sink for F {
    fn emit(&mut self, r: &Record) {
        self(r)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FilterStats {
    pub samples_in: u64,
    pub records_out: u64,
    pub series: u32,
    /// Samples of series refused by the cardinality cap (passed UNCHECKED).
    pub over_cap: u64,
}

const NONE: u8 = 0;
const RUN: u8 = 1;
const SUMMARY: u8 = 2;
const DROP: u8 = 3;

#[derive(Clone)]
struct Slot {
    id: u64,
    // stream state
    has_event: bool,
    last_event_ns: i64,
    has_seq: bool,
    last_seq: u64,
    last_arrival_ns: i64,
    missing_reported: bool,
    has_value: bool,
    prev_value: f64,
    step_rejects: u32,
    have_last_bits: bool,
    last_bits: u64,
    // ladder
    win: i64,
    win_count: u32,
    cur_target: u8,
    rung: u8,
    keep_ctr: u32,
    // pending accumulator (run / summary / drop)
    pend: u8,
    p_rung: u8,
    p_count: u32,
    p_first: i64,
    p_last: i64,
    p_flags: u16,
    p_lag_ms: u32,
    p_sum: f64,
    p_min: f64,
    p_max: f64,
    p_value: f64,
    p_sketch: bool,
    p_cfg_version: u16,
}

impl Slot {
    fn new(id: u64) -> Self {
        Slot {
            id,
            has_event: false,
            last_event_ns: 0,
            has_seq: false,
            last_seq: 0,
            last_arrival_ns: 0,
            missing_reported: false,
            has_value: false,
            prev_value: 0.0,
            step_rejects: 0,
            have_last_bits: false,
            last_bits: 0,
            win: 0,
            win_count: 0,
            cur_target: 0,
            rung: 0,
            keep_ctr: 0,
            pend: NONE,
            p_rung: 0,
            p_count: 0,
            p_first: 0,
            p_last: 0,
            p_flags: 0,
            p_lag_ms: 0,
            p_sum: 0.0,
            p_min: f64::INFINITY,
            p_max: f64::NEG_INFINITY,
            p_value: f64::NAN,
            p_sketch: false,
            p_cfg_version: 0,
        }
    }
}

pub struct Filter {
    table: ThresholdTable,
    max_series: usize,
    slots: Vec<Slot>,
    /// Open-addressing index: slot position + 1, 0 = empty.
    index: Vec<u32>,
    mask: usize,
    sketches: Vec<u32>,
    gwin: i64,
    gcount: u32,
    started: bool,
    stats: FilterStats,
}

fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn target_for(n: u32, budget: u32) -> u8 {
    let n = n as u64;
    let b = budget as u64;
    if n <= b {
        0
    } else if n <= 4 * b {
        1
    } else if n <= 16 * b {
        2
    } else {
        3
    }
}

fn lag_ms_of(lag_ns: i64) -> u32 {
    (lag_ns.max(0) / 1_000_000).min(u32::MAX as i64) as u32
}

impl Filter {
    /// All memory is reserved here; `observe`, `tick` and `flush` never allocate.
    pub fn new(max_series: usize, table: ThresholdTable) -> Self {
        let cap = (max_series.max(1) * 2).next_power_of_two();
        Filter {
            table,
            max_series,
            slots: Vec::with_capacity(max_series),
            index: vec![0; cap],
            mask: cap - 1,
            sketches: vec![0; max_series * BUCKETS],
            gwin: 0,
            gcount: 0,
            started: false,
            stats: FilterStats::default(),
        }
    }

    pub fn table(&self) -> &ThresholdTable {
        &self.table
    }

    /// Replace the threshold table, returning the old one. Series state is kept.
    pub fn swap_table(&mut self, t: ThresholdTable) -> ThresholdTable {
        std::mem::replace(&mut self.table, t)
    }

    pub fn stats(&self) -> FilterStats {
        FilterStats { series: self.slots.len() as u32, ..self.stats }
    }

    fn find(&self, id: u64) -> Option<usize> {
        let mut h = (mix(id) as usize) & self.mask;
        loop {
            let e = self.index[h];
            if e == 0 {
                return None;
            }
            if self.slots[(e - 1) as usize].id == id {
                return Some((e - 1) as usize);
            }
            h = (h + 1) & self.mask;
        }
    }

    fn insert(&mut self, id: u64) -> usize {
        let pos = self.slots.len();
        self.slots.push(Slot::new(id));
        let mut h = (mix(id) as usize) & self.mask;
        while self.index[h] != 0 {
            h = (h + 1) & self.mask;
        }
        self.index[h] = (pos + 1) as u32;
        pos
    }

    fn emit<S: Sink>(&mut self, sink: &mut S, r: Record) {
        self.stats.records_out += 1;
        sink.emit(&r);
    }

    /// Judge one sample.
    pub fn observe<S: Sink>(&mut self, s: &Sample, sink: &mut S) {
        self.stats.samples_in += 1;
        let cfg: SeriesConfig = *self.table.get(s.series);
        let tver = self.table.version;
        let window = self.table.window_ns.max(1);
        let lag_ns = s.arrival_ns.saturating_sub(s.event_ns);
        let lag_ms = lag_ms_of(lag_ns);

        // global window
        let gw = s.arrival_ns.div_euclid(window).max(self.gwin);
        if !self.started || gw != self.gwin {
            self.started = true;
            self.gwin = gw;
            self.gcount = 0;
        }
        self.gcount = self.gcount.saturating_add(1);
        let gcount = self.gcount;

        let idx = match self.find(s.series) {
            Some(i) => i,
            None => {
                if self.slots.len() >= self.max_series {
                    // ADR 7: beyond the cap, pass unchecked and count.
                    self.stats.over_cap += 1;
                    let f = flags::UNCHECKED;
                    let r = Record {
                        kind: Kind::Sample,
                        series: s.series,
                        first_ns: s.arrival_ns,
                        last_ns: s.arrival_ns,
                        value: s.value,
                        sum: f64::NAN,
                        min: f64::NAN,
                        max: f64::NAN,
                        p50: f64::NAN,
                        p99: f64::NAN,
                        verdict: Verdict {
                            confidence: Verdict::confidence_for(f),
                            action: action::ANNOTATE,
                            flags: f,
                            suppressed: 0,
                            lag_ms,
                            format_version: FORMAT_VERSION,
                            rung: 0,
                            threshold_version: tver,
                        },
                    };
                    self.emit(sink, r);
                    return;
                }
                let i = self.insert(s.series);
                self.slots[i].win = s.arrival_ns.div_euclid(window);
                i
            }
        };

        // Lazy staleness: a gap that crossed the deadline is reported before this sample.
        {
            let st = &self.slots[idx];
            if st.has_event && !st.missing_reported {
                let deadline = st.last_arrival_ns.saturating_add(cfg.stale_ns);
                if s.arrival_ns >= deadline {
                    self.emit_missing(idx, deadline, tver, sink);
                }
            }
        }
        let gap_missing = self.slots[idx].missing_reported;

        // Series window and ladder.
        let w = s.arrival_ns.div_euclid(window).max(self.slots[idx].win);
        if w != self.slots[idx].win {
            self.close_pending(idx, sink);
            self.roll(idx, w);
        }
        let n = {
            let st = &mut self.slots[idx];
            st.win_count = st.win_count.saturating_add(1);
            st.win_count
        };
        let target = target_for(n, cfg.budget);
        if target > self.slots[idx].cur_target {
            self.slots[idx].cur_target = target;
        }
        if target > self.slots[idx].rung {
            self.close_pending(idx, sink);
            self.slots[idx].rung = target;
        }

        // The checks.
        let mut f: u16 = 0;
        let st = &mut self.slots[idx];

        let mut ooo = false;
        if st.has_event {
            if s.has_seq && st.has_seq && s.seq <= st.last_seq {
                ooo = true;
            }
            if s.event_ns < st.last_event_ns {
                ooo = true;
            }
        }
        if ooo {
            f |= flags::OUT_OF_ORDER;
        } else {
            if st.has_event && !gap_missing && s.event_ns.saturating_sub(st.last_event_ns) > cfg.infrequent_ns {
                f |= flags::INFREQUENT;
            }
            st.has_event = true;
            st.last_event_ns = s.event_ns;
            if s.has_seq {
                st.has_seq = true;
                st.last_seq = s.seq;
            }
        }
        if lag_ns > cfg.max_lag_ns {
            f |= flags::DELAYED;
        }
        let v = s.value;
        if v.is_nan() {
            f |= flags::CORRUPTED;
        } else if v.is_infinite() || v > cfg.max || v < cfg.min {
            f |= flags::OVERFLOWED;
        } else if !ooo {
            if !st.has_value {
                st.has_value = true;
                st.prev_value = v;
                st.step_rejects = 0;
            } else if cfg.kind == SeriesKind::Counter && v < st.prev_value {
                f |= flags::OVERFLOWED; // counter reset or wrap
                st.prev_value = v;
                st.step_rejects = 0;
            } else if (v - st.prev_value).abs() > cfg.max_step {
                f |= flags::CORRUPTED;
                st.step_rejects += 1;
                if st.step_rejects >= cfg.resync_after {
                    st.prev_value = v;
                    st.step_rejects = 0;
                }
            } else {
                st.prev_value = v;
                st.step_rejects = 0;
            }
        }
        if n > cfg.budget || gcount > self.table.global_budget {
            f |= flags::TOO_RAPID;
        }
        if self.table.cold_enabled {
            if s.arrival_ns <= self.table.cold_valid_until_ns {
                f |= cfg.cold_flags
                    & (flags::ZEROED | flags::CORRUPTED | flags::COORDINATION | flags::DEGRADED);
            } else {
                f |= flags::UNCHECKED;
            }
        }
        st.last_arrival_ns = st.last_arrival_ns.max(s.arrival_ns);
        if !st.have_last_bits {
            st.last_arrival_ns = s.arrival_ns;
        }
        st.missing_reported = false;
        let same = st.have_last_bits && st.last_bits == v.to_bits();
        st.have_last_bits = true;
        st.last_bits = v.to_bits();
        let rung = st.rung;
        let keep = self.table.sample_keep.max(1);

        match rung {
            0 => {
                self.close_pending(idx, sink);
                self.emit_sample(idx, s, f, lag_ms, 0, 0, tver, sink);
            }
            1 => {
                if same {
                    self.pend_add(idx, RUN, s, f, lag_ms, 1, false, tver, sink);
                } else {
                    self.close_pending(idx, sink);
                    self.emit_sample(idx, s, f, lag_ms, 0, 1, tver, sink);
                }
            }
            2 => {
                self.pend_add(idx, SUMMARY, s, f, lag_ms, 2, true, tver, sink);
            }
            _ => {
                let kept = {
                    let st = &mut self.slots[idx];
                    let k = st.keep_ctr % keep == 0;
                    st.keep_ctr = st.keep_ctr.wrapping_add(1);
                    k
                };
                if kept {
                    let (supp, pf, pl) = {
                        let st = &mut self.slots[idx];
                        if st.pend == DROP {
                            let r = (st.p_count, st.p_flags, st.p_lag_ms);
                            self.release_sketch(idx);
                            self.slots[idx].pend = NONE;
                            r
                        } else {
                            (0, 0, 0)
                        }
                    };
                    // any other pending kind was closed on escalation
                    self.emit_sample(idx, s, f | pf, lag_ms.max(pl), supp, 3, tver, sink);
                } else {
                    self.pend_add(idx, DROP, s, f, lag_ms, 3, true, tver, sink);
                }
            }
        }
    }

    /// Advance stream time: closes pending runs/summaries whose window ended and
    /// reports series whose staleness deadline passed. Cost O(series), not per sample.
    pub fn tick<S: Sink>(&mut self, now_ns: i64, sink: &mut S) {
        let window = self.table.window_ns.max(1);
        let tver = self.table.version;
        let nw = now_ns.div_euclid(window);
        for idx in 0..self.slots.len() {
            if self.slots[idx].pend != NONE && nw > self.slots[idx].win {
                self.close_pending(idx, sink);
            }
            let st = &self.slots[idx];
            if st.has_event && !st.missing_reported {
                let cfg = self.table.get(st.id);
                let deadline = st.last_arrival_ns.saturating_add(cfg.stale_ns);
                if now_ns >= deadline {
                    self.emit_missing(idx, deadline, tver, sink);
                }
            }
        }
    }

    /// End of stream: emit every open run, summary and drop count.
    pub fn flush<S: Sink>(&mut self, sink: &mut S) {
        for idx in 0..self.slots.len() {
            self.close_pending(idx, sink);
        }
    }

    fn roll(&mut self, idx: usize, w: i64) {
        let st = &mut self.slots[idx];
        let steps = w - st.win;
        if st.cur_target < st.rung {
            st.rung -= 1;
        }
        if steps > 1 {
            let extra = (steps - 1).min(3) as u8;
            st.rung = st.rung.saturating_sub(extra);
        }
        st.win = w;
        st.win_count = 0;
        st.cur_target = 0;
    }

    fn emit_missing<S: Sink>(&mut self, idx: usize, deadline: i64, tver: u16, sink: &mut S) {
        let st = &mut self.slots[idx];
        st.missing_reported = true;
        let f = flags::MISSING;
        let r = Record {
            kind: Kind::Missing,
            series: st.id,
            first_ns: deadline,
            last_ns: deadline,
            value: f64::NAN,
            sum: f64::NAN,
            min: f64::NAN,
            max: f64::NAN,
            p50: f64::NAN,
            p99: f64::NAN,
            verdict: Verdict {
                confidence: Verdict::confidence_for(f),
                action: action::ANNOTATE,
                flags: f,
                suppressed: 0,
                lag_ms: 0,
                format_version: FORMAT_VERSION,
                rung: st.rung,
                threshold_version: tver,
            },
        };
        self.emit(sink, r);
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_sample<S: Sink>(
        &mut self,
        idx: usize,
        s: &Sample,
        f: u16,
        lag_ms: u32,
        suppressed: u32,
        rung: u8,
        tver: u16,
        sink: &mut S,
    ) {
        let mut fl = f;
        if suppressed > 0 {
            fl |= flags::SUMMARISED;
        }
        let act = if rung == 3 {
            action::SAMPLE
        } else if f != 0 {
            action::ANNOTATE
        } else {
            action::PASS
        };
        let r = Record {
            kind: Kind::Sample,
            series: s.series,
            first_ns: s.arrival_ns,
            last_ns: s.arrival_ns,
            value: s.value,
            sum: f64::NAN,
            min: f64::NAN,
            max: f64::NAN,
            p50: f64::NAN,
            p99: f64::NAN,
            verdict: Verdict {
                confidence: Verdict::confidence_for(fl),
                action: act,
                flags: fl,
                suppressed,
                lag_ms,
                format_version: FORMAT_VERSION,
                rung,
                threshold_version: tver,
            },
        };
        let _ = idx;
        self.emit(sink, r);
    }

    #[allow(clippy::too_many_arguments)]
    fn pend_add<S: Sink>(
        &mut self,
        idx: usize,
        kind: u8,
        s: &Sample,
        f: u16,
        lag_ms: u32,
        rung: u8,
        sketch: bool,
        tver: u16,
        sink: &mut S,
    ) {
        if self.slots[idx].pend != kind || self.slots[idx].p_count == u32::MAX {
            self.close_pending(idx, sink);
            let st = &mut self.slots[idx];
            st.pend = kind;
            st.p_rung = rung;
            st.p_count = 0;
            st.p_first = s.arrival_ns;
            st.p_flags = 0;
            st.p_lag_ms = 0;
            st.p_sum = 0.0;
            st.p_min = f64::INFINITY;
            st.p_max = f64::NEG_INFINITY;
            st.p_sketch = sketch;
            st.p_cfg_version = tver;
        }
        let v = s.value;
        let st = &mut self.slots[idx];
        st.p_count += 1;
        st.p_last = s.arrival_ns;
        st.p_flags |= f;
        st.p_lag_ms = st.p_lag_ms.max(lag_ms);
        st.p_value = v;
        if v.is_finite() {
            st.p_sum += v;
        }
        if v < st.p_min {
            st.p_min = v;
        }
        if v > st.p_max {
            st.p_max = v;
        }
        if sketch {
            self.sketches[idx * BUCKETS + sketch::bucket_index(v)] += 1;
        }
    }

    fn release_sketch(&mut self, idx: usize) {
        if self.slots[idx].p_sketch {
            self.sketches[idx * BUCKETS..(idx + 1) * BUCKETS].fill(0);
            self.slots[idx].p_sketch = false;
        }
    }

    fn close_pending<S: Sink>(&mut self, idx: usize, sink: &mut S) {
        let kind = self.slots[idx].pend;
        if kind == NONE {
            return;
        }
        let (p50, p99) = if self.slots[idx].p_sketch {
            let c = &self.sketches[idx * BUCKETS..(idx + 1) * BUCKETS];
            let t = self.slots[idx].p_count as u64;
            (sketch::quantile(c, t, 1, 2), sketch::quantile(c, t, 99, 100))
        } else {
            (f64::NAN, f64::NAN)
        };
        self.release_sketch(idx);
        let st = &mut self.slots[idx];
        st.pend = NONE;
        let supp = st.p_count - 1;
        let (k, act, fl) = match kind {
            RUN => (
                Kind::Run,
                action::DEDUP,
                st.p_flags | if supp > 0 { flags::SUMMARISED } else { 0 },
            ),
            _ => (Kind::Summary, action::SUMMARISE, st.p_flags | flags::SUMMARISED),
        };
        let is_sum = k == Kind::Summary;
        let r = Record {
            kind: k,
            series: st.id,
            first_ns: st.p_first,
            last_ns: st.p_last,
            value: st.p_value,
            sum: if is_sum { st.p_sum } else { f64::NAN },
            min: if is_sum { st.p_min } else { f64::NAN },
            max: if is_sum { st.p_max } else { f64::NAN },
            p50: if is_sum { p50 } else { f64::NAN },
            p99: if is_sum { p99 } else { f64::NAN },
            verdict: Verdict {
                confidence: Verdict::confidence_for(fl),
                action: act,
                flags: fl,
                suppressed: supp,
                lag_ms: st.p_lag_ms,
                format_version: FORMAT_VERSION,
                rung: st.p_rung,
                threshold_version: st.p_cfg_version,
            },
        };
        self.emit(sink, r);
    }
}

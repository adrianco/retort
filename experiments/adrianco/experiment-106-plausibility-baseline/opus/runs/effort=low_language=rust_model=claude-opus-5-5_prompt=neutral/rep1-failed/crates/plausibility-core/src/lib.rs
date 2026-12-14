//! `plausibility-core`: the reference hot path (SPEC.md, ADRs 2, 5, 6, 7).
//!
//! No dependencies, no I/O, no allocation per sample. All state lives in a
//! fixed-capacity table allocated at construction. Times are `i64`
//! nanoseconds; values are `f64` and are only compared, classified and
//! bit-compared, except for the `max_step` subtraction and the summary sum.

#![forbid(unsafe_code)]

use std::sync::Arc;

pub mod verdict;
pub use verdict::*;

/// Maximum number of buckets in a summary sketch (SPEC.md §6.3).
pub const SKETCH_CAP: usize = 16;
/// Magnitude at or above which a value is treated as overflowed (2^63).
pub const OVERFLOW_LIMIT: f64 = 9_223_372_036_854_775_808.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeriesKind {
    Gauge,
    Counter,
}

/// Per-series thresholds (SPEC.md §4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeriesConfig {
    pub expected_interval_ns: i64,
    pub kind: SeriesKind,
    pub min: f64,
    pub max: f64,
    pub max_step: f64,
    pub lag_limit_ns: i64,
    pub budget: u32,
    pub cold_flags: u16,
}

impl Default for SeriesConfig {
    fn default() -> Self {
        SeriesConfig {
            expected_interval_ns: 0,
            kind: SeriesKind::Gauge,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            max_step: f64::INFINITY,
            lag_limit_ns: 0,
            budget: 100,
            cold_flags: 0,
        }
    }
}

/// Immutable threshold table published by the cold path (ADR 8).
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub version: u16,
    pub window_ns: i64,
    pub global_budget: u64,
    pub sample_keep: u32,
    pub stale_mult: i64,
    pub infrequent_mult: i64,
    pub cold_enabled: bool,
    pub cold_valid_until_ns: i64,
    pub default: SeriesConfig,
    /// Per-series overrides, sorted by id (call [`Table::normalise`]).
    pub series: Vec<(u64, SeriesConfig)>,
}

impl Default for Table {
    fn default() -> Self {
        Table {
            version: 1,
            window_ns: 1_000_000_000,
            global_budget: u64::MAX,
            sample_keep: 4,
            stale_mult: 3,
            infrequent_mult: 2,
            cold_enabled: false,
            cold_valid_until_ns: 0,
            default: SeriesConfig::default(),
            series: Vec::new(),
        }
    }
}

impl Table {
    /// Sort overrides by id; later duplicates win. Clamps invalid values.
    pub fn normalise(mut self) -> Self {
        // stable sort keeps input order among equal ids; keep the last one
        self.series.sort_by_key(|(id, _)| *id);
        let mut out: Vec<(u64, SeriesConfig)> = Vec::with_capacity(self.series.len());
        for e in self.series.drain(..) {
            match out.last_mut() {
                Some(l) if l.0 == e.0 => *l = e,
                _ => out.push(e),
            }
        }
        self.series = out;
        if self.window_ns <= 0 {
            self.window_ns = 1_000_000_000;
        }
        if self.sample_keep == 0 {
            self.sample_keep = 1;
        }
        if self.stale_mult <= 0 {
            self.stale_mult = 3;
        }
        if self.infrequent_mult <= 0 {
            self.infrequent_mult = 2;
        }
        self
    }

    pub fn lookup(&self, id: u64) -> SeriesConfig {
        match self.series.binary_search_by_key(&id, |(i, _)| *i) {
            Ok(i) => self.series[i].1,
            Err(_) => self.default,
        }
    }
}

/// One input sample.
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
    Sample,
    Run,
    Summary,
    Missing,
}

impl RecordKind {
    pub fn as_str(self) -> &'static str {
        match self {
            RecordKind::Sample => "sample",
            RecordKind::Run => "run",
            RecordKind::Summary => "summary",
            RecordKind::Missing => "missing",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "sample" => RecordKind::Sample,
            "run" => RecordKind::Run,
            "summary" => RecordKind::Summary,
            "missing" => RecordKind::Missing,
            _ => return None,
        })
    }
}

/// Fixed-capacity sketch: bucket index from exponent and top 4 mantissa bits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sketch {
    pub len: u8,
    pub buckets: [(i32, u32); SKETCH_CAP],
}

impl Default for Sketch {
    fn default() -> Self {
        Sketch { len: 0, buckets: [(0, 0); SKETCH_CAP] }
    }
}

/// Sketch bucket index of a value, or `None` for NaN and infinities.
pub fn sketch_index(v: f64) -> Option<i32> {
    if !v.is_finite() {
        return None;
    }
    let bits = v.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32;
    if exp == 0 {
        return Some(0); // zero and subnormals
    }
    let mant = ((bits >> 48) & 0xf) as i32;
    let idx = (exp << 4) | mant;
    Some(if bits >> 63 == 1 { -idx } else { idx })
}

impl Sketch {
    pub fn as_slice(&self) -> &[(i32, u32)] {
        &self.buckets[..self.len as usize]
    }

    pub fn add(&mut self, v: f64) {
        let Some(idx) = sketch_index(v) else { return };
        let n = self.len as usize;
        let mut pos = n;
        for i in 0..n {
            if self.buckets[i].0 == idx {
                self.buckets[i].1 = self.buckets[i].1.saturating_add(1);
                return;
            }
            if self.buckets[i].0 > idx {
                pos = i;
                break;
            }
        }
        if n == SKETCH_CAP {
            if pos == 0 {
                self.buckets[0].1 = self.buckets[0].1.saturating_add(1);
                return;
            }
            // collapse the two lowest buckets
            self.buckets[1].1 = self.buckets[1].1.saturating_add(self.buckets[0].1);
            for i in 0..n - 1 {
                self.buckets[i] = self.buckets[i + 1];
            }
            self.len -= 1;
            pos -= 1;
        }
        let n = self.len as usize;
        let mut i = n;
        while i > pos {
            self.buckets[i] = self.buckets[i - 1];
            i -= 1;
        }
        self.buckets[pos] = (idx, 1);
        self.len += 1;
    }
}

/// An output record: one sample, a run, a summary, or a missing-update report.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record {
    pub kind: RecordKind,
    pub series: u64,
    pub first_ns: i64,
    pub last_ns: i64,
    pub count: u32,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub last: f64,
    pub verdict: Verdict,
    pub sketch: Sketch,
}

impl Record {
    /// Number of samples this record accounts for in scoring (ADR 12).
    pub fn accounts_for(&self) -> u64 {
        if self.kind == RecordKind::Missing {
            1
        } else {
            self.count as u64
        }
    }
}

/// Integer confidence from flags (SPEC.md §5).
pub fn confidence(flags: u16) -> u8 {
    let mut c: u32 = 255;
    for (bit, pen) in PENALTIES.iter().enumerate() {
        if flags & (1 << bit) != 0 {
            c = c.saturating_sub(*pen as u32);
        }
    }
    c as u8
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AggKind {
    None,
    Run,
    Summary,
    Sampled,
}

#[derive(Clone, Copy, Debug)]
struct Agg {
    kind: AggKind,
    window: i64,
    first_ns: i64,
    last_ns: i64,
    count: u32,
    sum: f64,
    min: f64,
    max: f64,
    last: f64,
    flags: u16,
    lag_ms: u32,
    sketch: Sketch,
}

impl Agg {
    const EMPTY: Agg = Agg {
        kind: AggKind::None,
        window: 0,
        first_ns: 0,
        last_ns: 0,
        count: 0,
        sum: 0.0,
        min: 0.0,
        max: 0.0,
        last: 0.0,
        flags: 0,
        lag_ms: 0,
        sketch: Sketch { len: 0, buckets: [(0, 0); SKETCH_CAP] },
    };
}

#[derive(Clone, Copy, Debug)]
struct SeriesState {
    occupied: bool,
    id: u64,
    cfg: SeriesConfig,
    cfg_version: u16,
    has_prev: bool,
    last_event_ns: i64,
    last_arrival_ns: i64,
    has_seq: bool,
    last_seq: u64,
    has_value: bool,
    last_value: f64,
    missing_reported: bool,
    window: i64,
    window_count: u32,
    rung: u8,
    agg: Agg,
}

impl SeriesState {
    const EMPTY: SeriesState = SeriesState {
        occupied: false,
        id: 0,
        cfg: SeriesConfig {
            expected_interval_ns: 0,
            kind: SeriesKind::Gauge,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            max_step: f64::INFINITY,
            lag_limit_ns: 0,
            budget: 100,
            cold_flags: 0,
        },
        cfg_version: 0,
        has_prev: false,
        last_event_ns: 0,
        last_arrival_ns: 0,
        has_seq: false,
        last_seq: 0,
        has_value: false,
        last_value: 0.0,
        missing_reported: false,
        window: 0,
        window_count: 0,
        rung: 0,
        agg: Agg::EMPTY,
    };
}

/// Filter counters (self-monitoring, ADR 7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub samples_in: u64,
    pub records_out: u64,
    pub active_series: u64,
    pub overflow_series: u64,
    pub suppressed: u64,
}

/// The hot-path filter.
pub struct Filter {
    table: Arc<Table>,
    slots: Vec<SeriesState>,
    shift: u32,
    max_series: usize,
    global_window: i64,
    global_count: u64,
    global_started: bool,
    stats: Stats,
}

/// Floor of `t` to a multiple of `w` (w > 0).
fn window_of(t: i64, w: i64) -> i64 {
    t - t.rem_euclid(w)
}

fn lag_ms(lag_ns: i64) -> u32 {
    if lag_ns <= 0 {
        0
    } else {
        let ms = lag_ns / 1_000_000;
        if ms > u32::MAX as i64 {
            u32::MAX
        } else {
            ms as u32
        }
    }
}

fn target_rung(count: u32, budget: u32) -> u8 {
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

impl Filter {
    pub fn new(max_series: usize, table: Table) -> Self {
        let max_series = max_series.max(1);
        let cap = (2 * max_series).next_power_of_two().max(2);
        Filter {
            table: Arc::new(table.normalise()),
            slots: vec![SeriesState::EMPTY; cap],
            shift: 64 - cap.trailing_zeros(),
            max_series,
            global_window: 0,
            global_count: 0,
            global_started: false,
            stats: Stats::default(),
        }
    }

    pub fn table(&self) -> &Arc<Table> {
        &self.table
    }

    /// Swap in a new threshold table; series re-read their config lazily.
    pub fn set_table(&mut self, table: Arc<Table>) {
        self.table = table;
    }

    pub fn set_table_owned(&mut self, table: Table) {
        self.table = Arc::new(table.normalise());
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    fn find_slot(&mut self, id: u64) -> Option<usize> {
        let mask = self.slots.len() - 1;
        let mut i = (id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> self.shift) as usize;
        loop {
            let s = &self.slots[i];
            if !s.occupied {
                if self.stats.active_series as usize >= self.max_series {
                    return None;
                }
                let cfg = self.table.lookup(id);
                let ver = self.table.version;
                let s = &mut self.slots[i];
                *s = SeriesState::EMPTY;
                s.occupied = true;
                s.id = id;
                s.cfg = cfg;
                s.cfg_version = ver;
                self.stats.active_series += 1;
                return Some(i);
            }
            if s.id == id {
                return Some(i);
            }
            i = (i + 1) & mask;
        }
    }

    fn emit<F: FnMut(&Record)>(stats: &mut Stats, sink: &mut F, r: &Record) {
        stats.records_out += 1;
        if r.kind != RecordKind::Missing {
            stats.suppressed += r.verdict.suppressed as u64;
        }
        sink(r);
    }

    fn flush_agg<F: FnMut(&Record)>(
        s: &mut SeriesState,
        version: u16,
        stats: &mut Stats,
        sink: &mut F,
    ) {
        let a = s.agg;
        let (kind, action, rung) = match a.kind {
            AggKind::None => return,
            AggKind::Run => (RecordKind::Run, Action::Dedup, Rung::Dedup),
            AggKind::Summary => (RecordKind::Summary, Action::Summarise, Rung::Summarise),
            AggKind::Sampled => (RecordKind::Sample, Action::Sample, Rung::Sample),
        };
        s.agg = Agg::EMPTY;
        let flags = a.flags | SUMMARISED;
        let r = Record {
            kind,
            series: s.id,
            first_ns: a.first_ns,
            last_ns: a.last_ns,
            count: a.count,
            sum: a.sum,
            min: a.min,
            max: a.max,
            last: a.last,
            verdict: Verdict {
                confidence: confidence(flags),
                action,
                flags,
                suppressed: a.count.saturating_sub(1),
                lag_ms: a.lag_ms,
                format_version: FORMAT_VERSION,
                rung,
                threshold_version: version,
            },
            sketch: if kind == RecordKind::Summary { a.sketch } else { Sketch::default() },
        };
        Self::emit(stats, sink, &r);
    }

    /// Judge one sample. Emits zero, one or two records through `sink`.
    pub fn observe<F: FnMut(&Record)>(&mut self, x: &Sample, sink: &mut F) {
        self.stats.samples_in += 1;
        let table = Arc::clone(&self.table);
        let t = &*table;
        let v = x.value;

        // global budget window
        let gw = window_of(x.arrival_ns, t.window_ns);
        if !self.global_started || gw > self.global_window {
            self.global_started = true;
            self.global_window = gw;
            self.global_count = 0;
        }
        self.global_count = self.global_count.saturating_add(1);
        let global_rapid = self.global_count > t.global_budget;

        let Some(idx) = self.find_slot(x.series) else {
            self.stats.overflow_series += 1;
            let flags = UNCHECKED;
            let r = Record {
                kind: RecordKind::Sample,
                series: x.series,
                first_ns: x.arrival_ns,
                last_ns: x.arrival_ns,
                count: 1,
                sum: v,
                min: v,
                max: v,
                last: v,
                verdict: Verdict {
                    confidence: confidence(flags),
                    action: Action::Annotate,
                    flags,
                    suppressed: 0,
                    lag_ms: lag_ms(x.arrival_ns.saturating_sub(x.event_ns)),
                    format_version: FORMAT_VERSION,
                    rung: Rung::Pass,
                    threshold_version: t.version,
                },
                sketch: Sketch::default(),
            };
            Self::emit(&mut self.stats, sink, &r);
            return;
        };
        let stats = &mut self.stats;
        let s = &mut self.slots[idx];
        if s.cfg_version != t.version {
            s.cfg = t.lookup(s.id);
            s.cfg_version = t.version;
        }
        let cfg = s.cfg;
        let mut flags: u16 = 0;

        // DELAYED
        let lag = x.arrival_ns.saturating_sub(x.event_ns);
        let lms = lag_ms(lag);
        if cfg.lag_limit_ns > 0 && lag > cfg.lag_limit_ns {
            flags |= DELAYED;
        }

        // OUT_OF_ORDER and INFREQUENT
        if s.has_prev {
            let seq_back = matches!(x.seq, Some(q) if s.has_seq && q <= s.last_seq);
            if seq_back || x.event_ns < s.last_event_ns {
                flags |= OUT_OF_ORDER;
            } else if cfg.expected_interval_ns > 0 {
                let gap = x.event_ns.saturating_sub(s.last_event_ns);
                if gap > t.infrequent_mult.saturating_mul(cfg.expected_interval_ns) {
                    flags |= INFREQUENT;
                }
            }
        }

        // OVERFLOWED and CORRUPTED
        let mut overflow = v.is_infinite() || v >= OVERFLOW_LIMIT || v <= -OVERFLOW_LIMIT;
        if cfg.kind == SeriesKind::Counter {
            if v < 0.0 {
                overflow = true;
            }
            if s.has_value && v < s.last_value {
                overflow = true;
            }
        }
        if overflow {
            flags |= OVERFLOWED;
        }
        let mut corrupt = v.is_nan();
        if !overflow && (v < cfg.min || v > cfg.max) {
            corrupt = true;
        }
        if s.has_value && v.is_finite() && s.last_value.is_finite() {
            let d = v - s.last_value;
            if d > cfg.max_step || -d > cfg.max_step {
                corrupt = true;
            }
        }
        if corrupt {
            flags |= CORRUPTED;
        }

        // window and ladder bookkeeping
        let w = window_of(x.arrival_ns, t.window_ns);
        if s.window_count == 0 && !s.has_prev {
            s.window = w;
        } else if w > s.window {
            let k = (w - s.window) / t.window_ns;
            let k = if k > 3 { 3 } else { k as u8 };
            s.rung = s.rung.saturating_sub(k);
            s.window = w;
            s.window_count = 0;
        }
        if s.agg.kind != AggKind::None && s.agg.window != s.window {
            Self::flush_agg(s, t.version, stats, sink);
        }
        s.window_count = s.window_count.saturating_add(1);
        if s.window_count > cfg.budget || global_rapid {
            flags |= TOO_RAPID;
        }

        // cold-path flags
        if t.cold_enabled {
            if x.arrival_ns <= t.cold_valid_until_ns {
                flags |= cfg.cold_flags & COLD_MASK;
            } else {
                flags |= UNCHECKED;
            }
        }

        // state update
        if !s.has_prev || x.event_ns > s.last_event_ns {
            s.last_event_ns = x.event_ns;
        }
        if !s.has_prev || x.arrival_ns > s.last_arrival_ns {
            s.last_arrival_ns = x.arrival_ns;
        }
        if let Some(q) = x.seq {
            if !s.has_seq || q > s.last_seq {
                s.last_seq = q;
                s.has_seq = true;
            }
        }
        if !v.is_nan() {
            s.last_value = v;
            s.has_value = true;
        }
        s.has_prev = true;
        s.missing_reported = false;

        // ladder
        let target = target_rung(s.window_count, cfg.budget);
        if target > s.rung {
            s.rung = target;
        }
        let want = match s.rung {
            0 => AggKind::None,
            1 => AggKind::Run,
            2 => AggKind::Summary,
            _ => AggKind::Sampled,
        };
        if s.agg.kind != AggKind::None && s.agg.kind != want {
            Self::flush_agg(s, t.version, stats, sink);
        }
        if want == AggKind::None {
            let r = Record {
                kind: RecordKind::Sample,
                series: s.id,
                first_ns: x.arrival_ns,
                last_ns: x.arrival_ns,
                count: 1,
                sum: v,
                min: v,
                max: v,
                last: v,
                verdict: Verdict {
                    confidence: confidence(flags),
                    action: if flags != 0 { Action::Annotate } else { Action::Pass },
                    flags,
                    suppressed: 0,
                    lag_ms: lms,
                    format_version: FORMAT_VERSION,
                    rung: Rung::Pass,
                    threshold_version: t.version,
                },
                sketch: Sketch::default(),
            };
            Self::emit(stats, sink, &r);
            return;
        }
        if want == AggKind::Run && s.agg.kind == AggKind::Run && s.agg.last.to_bits() != v.to_bits()
        {
            Self::flush_agg(s, t.version, stats, sink);
        }
        let a = &mut s.agg;
        if a.kind == AggKind::None {
            *a = Agg::EMPTY;
            a.kind = want;
            a.window = s.window;
            a.first_ns = x.arrival_ns;
            a.min = v;
            a.max = v;
        } else {
            if v < a.min {
                a.min = v;
            }
            if v > a.max {
                a.max = v;
            }
        }
        a.last_ns = x.arrival_ns;
        a.count = a.count.saturating_add(1);
        a.sum += v;
        a.last = v;
        a.flags |= flags;
        if lms > a.lag_ms {
            a.lag_ms = lms;
        }
        if want == AggKind::Summary {
            a.sketch.add(v);
        }
        if want == AggKind::Sampled && a.count >= t.sample_keep {
            Self::flush_agg(s, t.version, stats, sink);
        }
    }

    /// Advance stream time: close finished windows and report missing updates.
    pub fn tick<F: FnMut(&Record)>(&mut self, now_ns: i64, sink: &mut F) {
        let table = Arc::clone(&self.table);
        let t = &*table;
        let stats = &mut self.stats;
        for s in self.slots.iter_mut() {
            if !s.occupied {
                continue;
            }
            if s.cfg_version != t.version {
                s.cfg = t.lookup(s.id);
                s.cfg_version = t.version;
            }
            if s.agg.kind != AggKind::None && now_ns >= s.agg.window.saturating_add(t.window_ns) {
                Self::flush_agg(s, t.version, stats, sink);
            }
            let e = s.cfg.expected_interval_ns;
            if e > 0 && s.has_prev && !s.missing_reported {
                let deadline = s
                    .last_arrival_ns
                    .saturating_add(t.stale_mult.saturating_mul(e));
                if now_ns >= deadline {
                    Self::flush_agg(s, t.version, stats, sink);
                    let mut flags = MISSING;
                    if t.cold_enabled && deadline > t.cold_valid_until_ns {
                        flags |= UNCHECKED;
                    }
                    s.missing_reported = true;
                    let r = Record {
                        kind: RecordKind::Missing,
                        series: s.id,
                        first_ns: deadline,
                        last_ns: deadline,
                        count: 0,
                        sum: 0.0,
                        min: f64::NAN,
                        max: f64::NAN,
                        last: f64::NAN,
                        verdict: Verdict {
                            confidence: confidence(flags),
                            action: Action::Annotate,
                            flags,
                            suppressed: 0,
                            lag_ms: 0,
                            format_version: FORMAT_VERSION,
                            rung: Rung::from_u8(s.rung),
                            threshold_version: t.version,
                        },
                        sketch: Sketch::default(),
                    };
                    Self::emit(stats, sink, &r);
                }
            }
        }
    }

    /// Emit every pending aggregate (end of stream or shutdown).
    pub fn flush<F: FnMut(&Record)>(&mut self, sink: &mut F) {
        let version = self.table.version;
        let stats = &mut self.stats;
        for s in self.slots.iter_mut() {
            if s.occupied {
                Self::flush_agg(s, version, stats, sink);
            }
        }
    }
}

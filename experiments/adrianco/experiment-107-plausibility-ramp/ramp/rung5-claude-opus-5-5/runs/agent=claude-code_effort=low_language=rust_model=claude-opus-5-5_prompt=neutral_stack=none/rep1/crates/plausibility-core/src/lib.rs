//! Plausibility hot path (reference implementation). See SPEC.md.
//!
//! No dependencies, no I/O, no allocation per sample: all state is allocated
//! when the [`Filter`] is constructed, and output records are passed to a
//! caller-supplied sink.
#![forbid(unsafe_code)]

pub mod flags {
    pub const MISSING: u16 = 1 << 0;
    pub const ZEROED: u16 = 1 << 1;
    pub const OVERFLOW: u16 = 1 << 2;
    pub const CORRUPTED: u16 = 1 << 3;
    pub const OUT_OF_ORDER: u16 = 1 << 4;
    pub const TOO_RAPID: u16 = 1 << 5;
    pub const INFREQUENT: u16 = 1 << 6;
    pub const DELAYED: u16 = 1 << 7;
    pub const COORDINATION: u16 = 1 << 8;
    pub const DEGRADATION: u16 = 1 << 9;
    pub const UNCHECKED: u16 = 1 << 10;
    pub const SUMMARISED: u16 = 1 << 11;
    pub const COLD_MASK: u16 = ZEROED | CORRUPTED | COORDINATION | DEGRADATION;
    pub const ALL: u16 = 0x0FFF;
    /// Penalty per bit, index = bit number.
    pub const PENALTY: [u16; 12] = [255, 160, 160, 200, 80, 40, 60, 60, 100, 60, 100, 0];
    pub const NAMES: [&str; 12] = [
        "missing", "zeroed", "overflow", "corrupted", "out_of_order", "too_rapid",
        "infrequent", "delayed", "coordination", "degradation", "unchecked", "summarised",
    ];
}

/// Confidence from flags: 255 minus the saturating sum of penalties.
pub fn confidence(f: u16) -> u8 {
    let mut total: u32 = 0;
    let mut i = 0;
    while i < 12 {
        if f & (1 << i) != 0 {
            total += flags::PENALTY[i] as u32;
        }
        i += 1;
    }
    255u32.saturating_sub(total) as u8
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Action { Pass = 0, Annotate = 1, Dedup = 2, Summarise = 3, Sample = 4 }

impl Action {
    pub fn name(self) -> &'static str {
        ["pass", "annotate", "dedup", "summarise", "sample"][self as usize]
    }
    pub fn from_name(s: &str) -> Option<Action> {
        Some(match s {
            "pass" => Action::Pass, "annotate" => Action::Annotate, "dedup" => Action::Dedup,
            "summarise" => Action::Summarise, "sample" => Action::Sample, _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Rung { Pass = 0, Dedup = 1, Summarise = 2, Sample = 3 }

impl Rung {
    pub fn name(self) -> &'static str { ["pass", "dedup", "summarise", "sample"][self as usize] }
    pub fn from_u8(v: u8) -> Rung {
        match v { 0 => Rung::Pass, 1 => Rung::Dedup, 2 => Rung::Summarise, _ => Rung::Sample }
    }
    pub fn from_name(s: &str) -> Option<Rung> {
        Some(match s {
            "pass" => Rung::Pass, "dedup" => Rung::Dedup, "summarise" => Rung::Summarise,
            "sample" => Rung::Sample, _ => return None,
        })
    }
}

/// Ladder target rung for a window count `c` against budget `b`.
pub fn ladder_target(c: u32, b: u32) -> Rung {
    let (c, b) = (c as u64, b as u64);
    if c <= b { Rung::Pass } else if c <= 4 * b { Rung::Dedup } else if c <= 16 * b { Rung::Summarise } else { Rung::Sample }
}

/// The 16-byte verdict (ADR 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub confidence: u8,
    pub action: Action,
    pub flags: u16,
    pub suppressed: u32,
    pub lag_ms: u32,
    pub format_version: u8,
    pub rung: Rung,
    pub threshold_version: u16,
}

pub const FORMAT_VERSION: u8 = 1;

impl Verdict {
    pub fn to_bytes(&self) -> [u8; 16] {
        let mut b = [0u8; 16];
        b[0] = self.confidence;
        b[1] = self.action as u8;
        b[2..4].copy_from_slice(&self.flags.to_le_bytes());
        b[4..8].copy_from_slice(&self.suppressed.to_le_bytes());
        b[8..12].copy_from_slice(&self.lag_ms.to_le_bytes());
        b[12] = self.format_version;
        b[13] = self.rung as u8;
        b[14..16].copy_from_slice(&self.threshold_version.to_le_bytes());
        b
    }
    /// Parse; rejects unknown versions, actions, rungs and reserved flag bits.
    pub fn from_bytes(b: &[u8; 16]) -> Option<Verdict> {
        let flags = u16::from_le_bytes([b[2], b[3]]);
        if b[12] != FORMAT_VERSION || flags & !flags::ALL != 0 || b[13] > 3 { return None; }
        let action = match b[1] { 0 => Action::Pass, 1 => Action::Annotate, 2 => Action::Dedup, 3 => Action::Summarise, 4 => Action::Sample, _ => return None };
        Some(Verdict {
            confidence: b[0], action, flags,
            suppressed: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            lag_ms: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            format_version: b[12], rung: Rung::from_u8(b[13]),
            threshold_version: u16::from_le_bytes([b[14], b[15]]),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Sample, Run, Summary, Dropped, Missing }

impl Kind {
    pub fn name(self) -> &'static str {
        match self { Kind::Sample => "sample", Kind::Run => "run", Kind::Summary => "summary", Kind::Dropped => "dropped", Kind::Missing => "missing" }
    }
    pub fn from_name(s: &str) -> Option<Kind> {
        Some(match s { "sample" => Kind::Sample, "run" => Kind::Run, "summary" => Kind::Summary, "dropped" => Kind::Dropped, "missing" => Kind::Missing, _ => return None })
    }
}

/// One output record: a verdict plus the values it stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Output {
    pub series: u64,
    pub kind: Kind,
    pub time_ns: i64,
    pub first_ns: i64,
    pub last_ns: i64,
    pub value: f64,
    pub count: u32,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub verdict: Verdict,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeriesConfig {
    pub interval_ns: i64,
    pub max_lag_ns: i64,
    pub min: f64,
    pub max: f64,
    pub max_step: f64,
    pub counter: bool,
    pub budget: u32,
}

impl Default for SeriesConfig {
    fn default() -> Self {
        SeriesConfig { interval_ns: 1_000_000_000, max_lag_ns: 2_000_000_000, min: -1e300, max: 1e300, max_step: 0.0, counter: false, budget: 10 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    pub window_ns: i64,
    pub global_budget: u32,
    pub max_series: u32,
    pub sample_keep: u32,
    pub stale_factor: u32,
    pub infrequent_factor: u32,
    pub cold_enabled: bool,
    pub default_config: SeriesConfig,
}

impl Default for Params {
    fn default() -> Self {
        Params { window_ns: 1_000_000_000, global_budget: 100_000, max_series: 4096, sample_keep: 4, stale_factor: 3, infrequent_factor: 2, cold_enabled: false, default_config: SeriesConfig::default() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub series: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub seq: u64,
    pub value: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AggKind { None, Run, Summary, Dropped }

#[derive(Clone, Copy, Debug)]
struct Agg {
    kind: AggKind,
    first_ns: i64,
    last_ns: i64,
    count: u32,
    sum: f64,
    min: f64,
    max: f64,
    last: f64,
    flags: u16,
    lag_ms: u32,
    rung: Rung,
    window: i64,
}

const EMPTY_AGG: Agg = Agg { kind: AggKind::None, first_ns: 0, last_ns: 0, count: 0, sum: 0.0, min: 0.0, max: 0.0, last: 0.0, flags: 0, lag_ms: 0, rung: Rung::Pass, window: 0 };

#[derive(Clone, Copy, Debug)]
struct Series {
    id: u64,
    cfg: SeriesConfig,
    has_last: bool,
    last_event_ns: i64,
    last_arrival_ns: i64,
    last_seq: u64,
    last_value: f64,
    missing_reported: bool,
    window_idx: i64,
    window_count: u32,
    rung: Rung,
    sample_ctr: u32,
    agg: Agg,
    cold_flags: u16,
    cold_valid_until_ns: i64,
    cold_set: bool,
}

impl Series {
    fn new(id: u64, cfg: SeriesConfig) -> Series {
        Series { id, cfg, has_last: false, last_event_ns: 0, last_arrival_ns: 0, last_seq: 0, last_value: f64::NAN, missing_reported: false, window_idx: 0, window_count: 0, rung: Rung::Pass, sample_ctr: 0, agg: EMPTY_AGG, cold_flags: 0, cold_valid_until_ns: 0, cold_set: false }
    }
}

/// Lag in milliseconds, clamped to [0, u32::MAX].
pub fn lag_ms(lag_ns: i64) -> u32 {
    if lag_ns <= 0 { 0 } else { let m = lag_ns / 1_000_000; if m > u32::MAX as i64 { u32::MAX } else { m as u32 } }
}

fn mix(id: u64) -> u64 {
    // SplitMix64 finaliser.
    let mut z = id.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The hot-path filter.
pub struct Filter {
    params: Params,
    series: Vec<Series>,     // dense, insertion order; capacity fixed
    index: Vec<u32>,         // open addressing, u32::MAX = empty
    global_window_idx: i64,
    global_count: u32,
    global_started: bool,
    threshold_version: u16,
    overflow_series: u64,
}

impl Filter {
    pub fn new(params: Params) -> Filter {
        let cap = params.max_series as usize;
        let slots = (cap * 2).next_power_of_two().max(2);
        Filter { params, series: Vec::with_capacity(cap), index: vec![u32::MAX; slots], global_window_idx: 0, global_count: 0, global_started: false, threshold_version: 0, overflow_series: 0 }
    }

    pub fn params(&self) -> &Params { &self.params }
    pub fn series_count(&self) -> usize { self.series.len() }
    pub fn overflow_series(&self) -> u64 { self.overflow_series }
    pub fn threshold_version(&self) -> u16 { self.threshold_version }

    /// Rung of a series, if tracked.
    pub fn rung_of(&self, id: u64) -> Option<Rung> { self.find(id).map(|i| self.series[i].rung) }

    fn find(&self, id: u64) -> Option<usize> {
        let mask = self.index.len() - 1;
        let mut s = (mix(id) as usize) & mask;
        loop {
            let v = self.index[s];
            if v == u32::MAX { return None; }
            if self.series[v as usize].id == id { return Some(v as usize); }
            s = (s + 1) & mask;
        }
    }

    fn find_or_insert(&mut self, id: u64) -> Option<usize> {
        let mask = self.index.len() - 1;
        let mut s = (mix(id) as usize) & mask;
        loop {
            let v = self.index[s];
            if v == u32::MAX {
                if self.series.len() >= self.params.max_series as usize { return None; }
                let n = self.series.len();
                self.series.push(Series::new(id, self.params.default_config));
                self.index[s] = n as u32;
                return Some(n);
            }
            if self.series[v as usize].id == id { return Some(v as usize); }
            s = (s + 1) & mask;
        }
    }

    pub fn configure(&mut self, id: u64, cfg: SeriesConfig) -> bool {
        match self.find_or_insert(id) { Some(i) => { self.series[i].cfg = cfg; true } None => false }
    }

    pub fn set_cold(&mut self, id: u64, f: u16, valid_until_ns: i64, version: u16) -> bool {
        self.threshold_version = version;
        match self.find_or_insert(id) {
            Some(i) => { let s = &mut self.series[i]; s.cold_flags = f & flags::COLD_MASK; s.cold_valid_until_ns = valid_until_ns; s.cold_set = true; true }
            None => false,
        }
    }

    fn verdict(&self, f: u16, action: Action, suppressed: u32, lag: u32, rung: Rung) -> Verdict {
        Verdict { confidence: confidence(f), action, flags: f, suppressed, lag_ms: lag, format_version: FORMAT_VERSION, rung, threshold_version: self.threshold_version }
    }

    fn close_agg<F: FnMut(&Output)>(&mut self, i: usize, sink: &mut F) {
        let s = &self.series[i];
        let a = s.agg;
        let (kind, action) = match a.kind {
            AggKind::None => return,
            AggKind::Run => (Kind::Run, Action::Dedup),
            AggKind::Summary => (Kind::Summary, Action::Summarise),
            AggKind::Dropped => (Kind::Dropped, Action::Sample),
        };
        let f = a.flags | flags::SUMMARISED;
        let out = Output { series: s.id, kind, time_ns: a.last_ns, first_ns: a.first_ns, last_ns: a.last_ns, value: a.last, count: a.count, sum: a.sum, min: a.min, max: a.max, verdict: self.verdict(f, action, a.count.saturating_sub(1), a.lag_ms, a.rung) };
        self.series[i].agg = EMPTY_AGG;
        sink(&out);
    }

    fn open_agg(s: &mut Series, kind: AggKind, a: i64, v: f64, f: u16, lag: u32) {
        s.agg = Agg { kind, first_ns: a, last_ns: a, count: 1, sum: v, min: v, max: v, last: v, flags: f, lag_ms: lag, rung: s.rung, window: s.window_idx };
    }

    fn absorb(s: &mut Series, a: i64, v: f64, f: u16, lag: u32) {
        let g = &mut s.agg;
        g.count = g.count.saturating_add(1);
        g.sum += v;
        if v < g.min || g.min.is_nan() { g.min = v; }
        if v > g.max || g.max.is_nan() { g.max = v; }
        g.last = v;
        g.last_ns = a;
        g.flags |= f;
        if lag > g.lag_ms { g.lag_ms = lag; }
    }

    /// Judge one sample. Output records are passed to `sink`.
    pub fn observe<F: FnMut(&Output)>(&mut self, smp: &Sample, sink: &mut F) {
        let (e, a, q, v) = (smp.event_ns, smp.arrival_ns, smp.seq, smp.value);
        let lag_ns = a.saturating_sub(e);
        let lag = lag_ms(lag_ns);
        let i = match self.find_or_insert(smp.series) {
            Some(i) => i,
            None => {
                self.overflow_series = self.overflow_series.saturating_add(1);
                let mut f = flags::UNCHECKED;
                if lag_ns > self.params.default_config.max_lag_ns { f |= flags::DELAYED; }
                let out = Output { series: smp.series, kind: Kind::Sample, time_ns: a, first_ns: a, last_ns: a, value: v, count: 1, sum: v, min: v, max: v, verdict: self.verdict(f, Action::Annotate, 0, lag, Rung::Pass) };
                sink(&out);
                return;
            }
        };
        let p = self.params;
        let mut f: u16 = 0;
        {
            let s = &self.series[i];
            let c = &s.cfg;
            if lag_ns > c.max_lag_ns { f |= flags::DELAYED; }
            let mut ooo = false;
            if s.has_last && (e < s.last_event_ns || (q != 0 && s.last_seq != 0 && q <= s.last_seq)) {
                ooo = true;
                f |= flags::OUT_OF_ORDER;
            }
            if s.has_last && !ooo {
                let gap = e.saturating_sub(s.last_event_ns);
                if gap > c.interval_ns.saturating_mul(p.infrequent_factor as i64) { f |= flags::INFREQUENT; }
            }
            if v.is_nan() {
                f |= flags::CORRUPTED;
            } else if v.is_infinite() {
                f |= flags::OVERFLOW;
            } else {
                if v < c.min || v > c.max { f |= flags::CORRUPTED; }
                let lv_ok = s.has_last && s.last_value.is_finite();
                if c.counter && lv_ok && v < s.last_value { f |= flags::OVERFLOW; }
                if c.max_step > 0.0 && lv_ok && !ooo && (v - s.last_value).abs() > c.max_step { f |= flags::CORRUPTED; }
            }
        }
        // Window and ladder.
        let w = a.div_euclid(p.window_ns);
        if !self.series[i].has_last {
            let s = &mut self.series[i];
            s.window_idx = w; s.rung = Rung::Pass; s.window_count = 0;
        } else if w > self.series[i].window_idx {
            self.close_agg(i, sink);
            let s = &mut self.series[i];
            let elapsed = w.saturating_sub(s.window_idx);
            let r = s.rung as i64;
            s.rung = Rung::from_u8((r - elapsed.min(r)) as u8);
            s.window_count = 0;
            s.window_idx = w;
        }
        self.series[i].window_count = self.series[i].window_count.saturating_add(1);
        if !self.global_started || w > self.global_window_idx {
            self.global_started = true; self.global_window_idx = w; self.global_count = 0;
        }
        self.global_count = self.global_count.saturating_add(1);
        let (wc, budget) = (self.series[i].window_count, self.series[i].cfg.budget);
        if wc > budget || self.global_count > p.global_budget { f |= flags::TOO_RAPID; }
        let target = ladder_target(wc, budget);
        if target > self.series[i].rung {
            self.close_agg(i, sink);
            let s = &mut self.series[i];
            s.rung = target;
            if target == Rung::Sample { s.sample_ctr = 0; }
        }
        {
            let s = &mut self.series[i];
            if p.cold_enabled {
                if s.cold_set && a <= s.cold_valid_until_ns { f |= s.cold_flags & flags::COLD_MASK; } else { f |= flags::UNCHECKED; }
            }
            let ooo = f & flags::OUT_OF_ORDER != 0;
            s.missing_reported = false;
            if q > s.last_seq { s.last_seq = q; }
            if !s.has_last || e > s.last_event_ns { s.last_event_ns = e; }
            if !s.has_last || a > s.last_arrival_ns { s.last_arrival_ns = a; }
            if !ooo && v.is_finite() { s.last_value = v; }
            s.has_last = true;
        }
        let rung = self.series[i].rung;
        let sid = self.series[i].id;
        match rung {
            Rung::Pass => {
                let act = if f != 0 { Action::Annotate } else { Action::Pass };
                let out = Output { series: sid, kind: Kind::Sample, time_ns: a, first_ns: a, last_ns: a, value: v, count: 1, sum: v, min: v, max: v, verdict: self.verdict(f, act, 0, lag, rung) };
                sink(&out);
            }
            Rung::Dedup => {
                let g = self.series[i].agg;
                if g.kind == AggKind::Run && g.last.to_bits() == v.to_bits() {
                    Self::absorb(&mut self.series[i], a, v, f, lag);
                } else {
                    self.close_agg(i, sink);
                    Self::open_agg(&mut self.series[i], AggKind::Run, a, v, f, lag);
                }
            }
            Rung::Summarise => {
                if self.series[i].agg.kind == AggKind::Summary {
                    Self::absorb(&mut self.series[i], a, v, f, lag);
                } else {
                    self.close_agg(i, sink);
                    Self::open_agg(&mut self.series[i], AggKind::Summary, a, v, f, lag);
                }
            }
            Rung::Sample => {
                let k = self.series[i].sample_ctr;
                self.series[i].sample_ctr = k.wrapping_add(1);
                let keep = p.sample_keep.max(1);
                if k % keep == 0 {
                    let mut ff = f;
                    let mut supp = 0u32;
                    let g = self.series[i].agg;
                    if g.kind == AggKind::Dropped {
                        ff |= g.flags | flags::SUMMARISED;
                        supp = g.count;
                        self.series[i].agg = EMPTY_AGG;
                    } else {
                        self.close_agg(i, sink);
                    }
                    let out = Output { series: sid, kind: Kind::Sample, time_ns: a, first_ns: a, last_ns: a, value: v, count: 1, sum: v, min: v, max: v, verdict: self.verdict(ff, Action::Sample, supp, lag, rung) };
                    sink(&out);
                } else if self.series[i].agg.kind == AggKind::Dropped {
                    Self::absorb(&mut self.series[i], a, v, f, lag);
                } else {
                    self.close_agg(i, sink);
                    Self::open_agg(&mut self.series[i], AggKind::Dropped, a, v, f, lag);
                }
            }
        }
    }

    /// Advance stream time: close expired aggregates and report missing series.
    pub fn tick<F: FnMut(&Output)>(&mut self, now: i64, sink: &mut F) {
        let p = self.params;
        for i in 0..self.series.len() {
            let s = &self.series[i];
            if s.agg.kind != AggKind::None && now >= s.agg.window.saturating_add(1).saturating_mul(p.window_ns) {
                self.close_agg(i, sink);
            }
            let s = &self.series[i];
            if s.has_last && !s.missing_reported {
                let deadline = s.last_arrival_ns.saturating_add(s.cfg.interval_ns.saturating_mul(p.stale_factor as i64));
                if now > deadline {
                    let f = flags::MISSING;
                    let out = Output { series: s.id, kind: Kind::Missing, time_ns: deadline, first_ns: deadline, last_ns: deadline, value: f64::NAN, count: 0, sum: f64::NAN, min: f64::NAN, max: f64::NAN, verdict: self.verdict(f, Action::Annotate, 0, 0, s.rung) };
                    self.series[i].missing_reported = true;
                    sink(&out);
                }
            }
        }
    }

    /// Close every open aggregate.
    pub fn flush<F: FnMut(&Output)>(&mut self, _now: i64, sink: &mut F) {
        for i in 0..self.series.len() { self.close_agg(i, sink); }
    }
}

/// Bit-based log-bucket index for a quantile sketch (ADR 5): exponent and the
/// top `MANTISSA_BITS` mantissa bits, about 3 % relative accuracy. Negative
/// values map to negative indices; zero, NaN and infinities to None.
pub mod sketch {
    pub const MANTISSA_BITS: u32 = 4;
    pub fn bucket(v: f64) -> Option<i32> {
        if !v.is_finite() || v == 0.0 { return None; }
        let bits = v.abs().to_bits();
        let key = (bits >> (52 - MANTISSA_BITS)) as i32; // exponent+top mantissa
        Some(if v < 0.0 { -key } else { key })
    }
    /// Lower bound of a bucket's magnitude.
    pub fn lower(b: i32) -> f64 {
        let key = b.unsigned_abs() as u64;
        let m = f64::from_bits(key << (52 - MANTISSA_BITS));
        if b < 0 { -m } else { m }
    }
    /// Fixed-size mergeable sketch over positive buckets in a window.
    #[derive(Clone)]
    pub struct Sketch { pub counts: [u32; 128], pub base: i32, pub under: u32, pub over: u32 }
    impl Sketch {
        pub fn new(base: i32) -> Sketch { Sketch { counts: [0; 128], base, under: 0, over: 0 } }
        pub fn add(&mut self, v: f64) {
            match bucket(v) {
                Some(b) if b >= self.base && b < self.base + 128 => self.counts[(b - self.base) as usize] += 1,
                Some(b) if b >= self.base + 128 => self.over += 1,
                _ => self.under += 1,
            }
        }
        pub fn merge(&mut self, o: &Sketch) {
            assert_eq!(self.base, o.base);
            for i in 0..128 { self.counts[i] += o.counts[i]; }
            self.under += o.under; self.over += o.over;
        }
        pub fn total(&self) -> u64 { self.counts.iter().map(|&c| c as u64).sum::<u64>() + self.under as u64 + self.over as u64 }
        /// Lower bound of the bucket holding quantile q (0..=1) among in-range values.
        pub fn quantile(&self, q: f64) -> Option<f64> {
            let n: u64 = self.counts.iter().map(|&c| c as u64).sum();
            if n == 0 { return None; }
            let rank = ((q * (n - 1) as f64) as u64).min(n - 1);
            let mut acc = 0u64;
            for i in 0..128 { acc += self.counts[i] as u64; if acc > rank { return Some(lower(self.base + i as i32)); } }
            None
        }
    }
}

#[cfg(test)]
mod tests;

//! Plausibility hot path (reference implementation). No dependencies, no
//! allocation per sample. See SPEC.md; this file and `go/core` must agree
//! bit for bit.

pub mod flags {
    pub const MISSING: u16 = 1 << 0;
    pub const ZEROED: u16 = 1 << 1;
    pub const OVERFLOWED: u16 = 1 << 2;
    pub const CORRUPTED: u16 = 1 << 3;
    pub const OUT_OF_ORDER: u16 = 1 << 4;
    pub const TOO_RAPID: u16 = 1 << 5;
    pub const TOO_INFREQUENT: u16 = 1 << 6;
    pub const DELAYED: u16 = 1 << 7;
    pub const COORDINATION: u16 = 1 << 8;
    pub const DEGRADATION: u16 = 1 << 9;
    pub const UNCHECKED: u16 = 1 << 10;
    pub const SUMMARISED: u16 = 1 << 11;
    pub const HAZARD_MASK: u16 = 0x03FF;
    /// Hazards decided by the cold path (2, 4, 9, 10).
    pub const COLD_MASK: u16 = ZEROED | CORRUPTED | COORDINATION | DEGRADATION;
    pub const RESERVED_MASK: u16 = 0xF000;
}

pub const FORMAT_VERSION: u8 = 1;

pub const ACTION_PASS: u8 = 0;
pub const ACTION_ANNOTATE: u8 = 1;
pub const ACTION_DEDUP: u8 = 2;
pub const ACTION_SUMMARISE: u8 = 3;
pub const ACTION_SAMPLE: u8 = 4;

/// Confidence penalty for each flag bit 0..=11 (SPEC.md).
pub const PENALTY: [u32; 12] = [200, 200, 160, 180, 60, 40, 60, 80, 100, 80, 64, 0];

pub fn confidence(flags: u16) -> u8 {
    let mut p = 0u32;
    for (i, pen) in PENALTY.iter().enumerate() {
        if flags & (1 << i) != 0 {
            p += pen;
        }
    }
    255u32.saturating_sub(p) as u8
}

/// The 16-byte verdict (ADR 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Verdict {
    pub confidence: u8,
    pub action: u8,
    pub flags: u16,
    pub suppressed: u32,
    pub lag_ms: u32,
    pub format_version: u8,
    pub rung: u8,
    pub threshold_version: u16,
}

impl Verdict {
    pub fn to_bytes(&self) -> [u8; 16] {
        let mut b = [0u8; 16];
        b[0] = self.confidence;
        b[1] = self.action;
        b[2..4].copy_from_slice(&self.flags.to_le_bytes());
        b[4..8].copy_from_slice(&self.suppressed.to_le_bytes());
        b[8..12].copy_from_slice(&self.lag_ms.to_le_bytes());
        b[12] = self.format_version;
        b[13] = self.rung;
        b[14..16].copy_from_slice(&self.threshold_version.to_le_bytes());
        b
    }
    pub fn from_bytes(b: &[u8; 16]) -> Verdict {
        Verdict {
            confidence: b[0],
            action: b[1],
            flags: u16::from_le_bytes([b[2], b[3]]),
            suppressed: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            lag_ms: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            format_version: b[12],
            rung: b[13],
            threshold_version: u16::from_le_bytes([b[14], b[15]]),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sample,
    Run,
    Summary,
    Missing,
}
impl Kind {
    pub fn name(&self) -> &'static str {
        match self {
            Kind::Sample => "sample",
            Kind::Run => "run",
            Kind::Summary => "summary",
            Kind::Missing => "missing",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub series: u64,
    /// Event time, ns.
    pub t: i64,
    /// Arrival time, ns.
    pub a: i64,
    pub seq: Option<u64>,
    pub value: f64,
    pub counter: bool,
}

/// One output record.
#[derive(Clone, Copy, Debug)]
pub struct Record {
    pub kind: Kind,
    pub series: u64,
    pub t_first: i64,
    pub t: i64,
    /// Arrival time of the last sample (deadline for `missing`).
    pub a: i64,
    pub value: f64,
    /// Samples summarised in `sum`/`min`/`max` (1 for a sample).
    pub count: u64,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub verdict: Verdict,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub max_series: usize,
    pub window_ns: i64,
    pub budget: u32,
    pub global_budget: u32,
    pub sample_keep: u32,
    pub max_interval_ns: i64,
    pub stale_ns: i64,
    pub max_lag_ns: i64,
    pub min_value: f64,
    pub max_value: f64,
    pub max_step: f64,
    pub threshold_version: u16,
    pub cold_enabled: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            max_series: 1024,
            window_ns: 1_000_000_000,
            budget: 10,
            global_budget: 1000,
            sample_keep: 10,
            max_interval_ns: 3_000_000_000,
            stale_ns: 3_000_000_000,
            max_lag_ns: 2_000_000_000,
            min_value: 0.0,
            max_value: 1e9,
            max_step: 1e6,
            threshold_version: 1,
            cold_enabled: false,
        }
    }
}

const M_NONE: u8 = 0;
const M_RUN: u8 = 1;
const M_SUM: u8 = 2;
const M_DROP: u8 = 3;

#[derive(Clone, Copy)]
struct Acc {
    mode: u8,
    n: u64,
    value: f64,
    sum: f64,
    min: f64,
    max: f64,
    first_t: i64,
    last_t: i64,
    last_a: i64,
    flags: u16,
    max_lag: i64,
}
const ACC0: Acc = Acc {
    mode: M_NONE,
    n: 0,
    value: 0.0,
    sum: 0.0,
    min: 0.0,
    max: 0.0,
    first_t: 0,
    last_t: 0,
    last_a: 0,
    flags: 0,
    max_lag: 0,
};

#[derive(Clone, Copy)]
struct Series {
    id: u64,
    has_last: bool,
    last_t: i64,
    last_a: i64,
    has_seq: bool,
    last_seq: u64,
    has_v: bool,
    last_v: f64,
    has_win: bool,
    win: i64,
    count: u32,
    rung: u8,
    keep_ctr: u32,
    missing_reported: bool,
    cold_flags: u16,
    cold_until: i64,
    acc: Acc,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Counters {
    pub samples_in: u64,
    pub records_out: u64,
    pub unchecked_series: u64,
}

pub struct Core {
    cfg: Config,
    series: Vec<Series>,
    index: Vec<u32>,
    mask: usize,
    gwin: i64,
    gcount: u32,
    has_gwin: bool,
    pub counters: Counters,
}

fn rung_for(count: u32, budget: u32) -> u8 {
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

fn action_for_rung(r: u8) -> u8 {
    match r {
        0 => ACTION_PASS,
        1 => ACTION_DEDUP,
        2 => ACTION_SUMMARISE,
        _ => ACTION_SAMPLE,
    }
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

fn sat_u32(n: u64) -> u32 {
    if n > u32::MAX as u64 {
        u32::MAX
    } else {
        n as u32
    }
}

impl Core {
    pub fn new(cfg: Config) -> Core {
        let cap = (cfg.max_series.max(1) * 2).next_power_of_two().max(2);
        Core {
            series: Vec::with_capacity(cfg.max_series),
            index: vec![0; cap],
            mask: cap - 1,
            gwin: 0,
            gcount: 0,
            has_gwin: false,
            counters: Counters::default(),
            cfg,
        }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }
    pub fn series_count(&self) -> usize {
        self.series.len()
    }

    fn find(&mut self, id: u64, insert: bool) -> Option<usize> {
        let mut slot = ((id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as usize) & self.mask;
        loop {
            let e = self.index[slot];
            if e == 0 {
                if !insert || self.series.len() >= self.cfg.max_series {
                    return None;
                }
                self.series.push(Series {
                    id,
                    has_last: false,
                    last_t: 0,
                    last_a: 0,
                    has_seq: false,
                    last_seq: 0,
                    has_v: false,
                    last_v: 0.0,
                    has_win: false,
                    win: 0,
                    count: 0,
                    rung: 0,
                    keep_ctr: 0,
                    missing_reported: false,
                    cold_flags: 0,
                    cold_until: 0,
                    acc: ACC0,
                });
                let i = self.series.len() - 1;
                self.index[slot] = (i + 1) as u32;
                return Some(i);
            }
            let i = (e - 1) as usize;
            if self.series[i].id == id {
                return Some(i);
            }
            slot = (slot + 1) & self.mask;
        }
    }

    /// Cold-path publication: cold flags valid until `valid_until_ns` (stream time).
    pub fn set_cold(&mut self, series: u64, cold_flags: u16, valid_until_ns: i64) -> bool {
        match self.find(series, true) {
            Some(i) => {
                self.series[i].cold_flags = cold_flags & flags::COLD_MASK;
                self.series[i].cold_until = valid_until_ns;
                true
            }
            None => false,
        }
    }
    pub fn set_threshold_version(&mut self, v: u16) {
        self.cfg.threshold_version = v;
    }

    fn verdict(&self, fl: u16, action: u8, suppressed: u32, lag: i64, rung: u8) -> Verdict {
        Verdict {
            confidence: confidence(fl),
            action,
            flags: fl,
            suppressed,
            lag_ms: lag_ms(lag),
            format_version: FORMAT_VERSION,
            rung,
            threshold_version: self.cfg.threshold_version,
        }
    }

    fn emit_acc<F: FnMut(&Record)>(&mut self, i: usize, out: &mut F) {
        let acc = self.series[i].acc;
        let rung = self.series[i].rung;
        self.series[i].acc = ACC0;
        if acc.n == 0 {
            return;
        }
        let (kind, action) = match acc.mode {
            M_RUN => (Kind::Run, ACTION_DEDUP),
            M_SUM => (Kind::Summary, ACTION_SUMMARISE),
            _ => (Kind::Summary, ACTION_SAMPLE),
        };
        let fl = acc.flags | flags::SUMMARISED;
        let rec = Record {
            kind,
            series: self.series[i].id,
            t_first: acc.first_t,
            t: acc.last_t,
            a: acc.last_a,
            value: acc.value,
            count: acc.n,
            sum: acc.sum,
            min: acc.min,
            max: acc.max,
            verdict: self.verdict(fl, action, sat_u32(acc.n - 1), acc.max_lag, rung),
        };
        self.counters.records_out += 1;
        out(&rec);
    }

    /// Observe one sample; zero or more records are passed to `out`.
    pub fn observe<F: FnMut(&Record)>(&mut self, s: &Sample, mut out: F) {
        self.counters.samples_in += 1;
        let cfg_budget = self.cfg.budget;
        let w = s.a.div_euclid(self.cfg.window_ns);
        // global window
        if !self.has_gwin || self.gwin != w {
            self.has_gwin = true;
            self.gwin = w;
            self.gcount = 0;
        }
        self.gcount = self.gcount.saturating_add(1);
        let global_rapid = self.gcount > self.cfg.global_budget;
        let lag = s.a.saturating_sub(s.t);

        let i = match self.find(s.series, true) {
            Some(i) => i,
            None => {
                self.counters.unchecked_series += 1;
                let mut fl = flags::UNCHECKED;
                if global_rapid {
                    fl |= flags::TOO_RAPID;
                }
                let rec = Record {
                    kind: Kind::Sample,
                    series: s.series,
                    t_first: s.t,
                    t: s.t,
                    a: s.a,
                    value: s.value,
                    count: 1,
                    sum: s.value,
                    min: s.value,
                    max: s.value,
                    verdict: self.verdict(fl, ACTION_ANNOTATE, 0, lag, 0),
                };
                self.counters.records_out += 1;
                out(&rec);
                return;
            }
        };

        // window roll: flush run/summary, decay ladder
        if self.series[i].has_win && self.series[i].win != w {
            let m = self.series[i].acc.mode;
            if m == M_RUN || m == M_SUM {
                self.emit_acc(i, &mut out);
            }
            let st = &mut self.series[i];
            let steps = w.saturating_sub(st.win).clamp(1, 4);
            let target = rung_for(st.count, cfg_budget);
            if target < st.rung {
                st.rung -= 1;
            }
            for _ in 1..steps {
                st.rung = st.rung.saturating_sub(1);
            }
            st.count = 0;
        }
        {
            let st = &mut self.series[i];
            st.has_win = true;
            st.win = w;
            st.count = st.count.saturating_add(1);
            let target = rung_for(st.count, cfg_budget);
            if target > st.rung {
                st.rung = target;
            }
        }

        // checks
        let mut fl: u16 = 0;
        {
            let cfg = &self.cfg;
            let st = &mut self.series[i];
            let mut ooo = false;
            if st.has_last {
                if s.t < st.last_t {
                    ooo = true;
                }
                if let Some(q) = s.seq {
                    if st.has_seq {
                        if q <= st.last_seq {
                            ooo = true;
                        } else if q > st.last_seq.saturating_add(1) {
                            fl |= flags::MISSING;
                        }
                    }
                }
            }
            if ooo {
                fl |= flags::OUT_OF_ORDER;
            } else {
                if st.has_last && s.t.saturating_sub(st.last_t) > cfg.max_interval_ns {
                    fl |= flags::TOO_INFREQUENT;
                }
                st.last_t = s.t;
                st.has_last = true;
                if let Some(q) = s.seq {
                    st.last_seq = q;
                    st.has_seq = true;
                }
            }
            st.last_a = s.a;
            st.missing_reported = false;
            if lag > cfg.max_lag_ns {
                fl |= flags::DELAYED;
            }
            let v = s.value;
            let finite = !(v.is_nan() || v == f64::INFINITY || v == f64::NEG_INFINITY);
            if !finite {
                fl |= flags::CORRUPTED;
            } else {
                if v < cfg.min_value || v > cfg.max_value {
                    fl |= flags::OVERFLOWED;
                }
                if st.has_v {
                    if s.counter && v < st.last_v {
                        fl |= flags::OVERFLOWED;
                    }
                    let d = v - st.last_v;
                    let ad = if d < 0.0 { -d } else { d };
                    if ad > cfg.max_step {
                        fl |= flags::CORRUPTED;
                    }
                }
                st.last_v = v;
                st.has_v = true;
            }
        }
        if global_rapid || self.series[i].count > cfg_budget {
            fl |= flags::TOO_RAPID;
        }
        if self.cfg.cold_enabled {
            let st = &self.series[i];
            if s.a < st.cold_until {
                fl |= st.cold_flags;
            } else {
                fl |= flags::UNCHECKED;
            }
        }

        // disposition by rung
        let rung = self.series[i].rung;
        let need = match rung {
            0 => M_NONE,
            1 => M_RUN,
            2 => M_SUM,
            _ => M_DROP,
        };
        if self.series[i].acc.mode != need && self.series[i].acc.mode != M_NONE {
            self.emit_acc(i, &mut out);
        }
        match rung {
            0 => self.emit_sample(i, s, fl, 0, lag, &mut out),
            1 => {
                let acc = self.series[i].acc;
                if acc.mode == M_RUN && acc.value.to_bits() == s.value.to_bits() {
                    self.series[i].acc.absorb(s, fl, lag);
                } else {
                    if acc.mode == M_RUN {
                        self.emit_acc(i, &mut out);
                    }
                    self.emit_sample(i, s, fl, 0, lag, &mut out);
                    let a = &mut self.series[i].acc;
                    *a = ACC0;
                    a.mode = M_RUN;
                    a.value = s.value;
                }
            }
            2 => {
                let a = &mut self.series[i].acc;
                a.mode = M_SUM;
                a.absorb(s, fl, lag);
            }
            _ => {
                let keep = self.cfg.sample_keep.max(1);
                let st = &mut self.series[i];
                st.keep_ctr = st.keep_ctr.wrapping_add(1);
                if st.keep_ctr % keep == 0 {
                    let acc = st.acc;
                    st.acc = ACC0;
                    let fl2 = fl | acc.flags;
                    self.emit_sample(i, s, fl2, acc.n, lag, &mut out);
                } else {
                    st.acc.mode = M_DROP;
                    st.acc.absorb(s, fl, lag);
                }
            }
        }
    }

    fn emit_sample<F: FnMut(&Record)>(&mut self, i: usize, s: &Sample, fl: u16, dropped: u64, lag: i64, out: &mut F) {
        let rung = self.series[i].rung;
        let mut fl = fl;
        if dropped > 0 {
            fl |= flags::SUMMARISED;
        }
        let action = if rung == 0 {
            if fl & flags::HAZARD_MASK != 0 {
                ACTION_ANNOTATE
            } else {
                ACTION_PASS
            }
        } else {
            action_for_rung(rung)
        };
        let rec = Record {
            kind: Kind::Sample,
            series: s.series,
            t_first: s.t,
            t: s.t,
            a: s.a,
            value: s.value,
            count: 1,
            sum: s.value,
            min: s.value,
            max: s.value,
            verdict: self.verdict(fl, action, sat_u32(dropped), lag, rung),
        };
        self.counters.records_out += 1;
        out(&rec);
    }

    /// Advance stream time: flush ended windows and report missing updates.
    pub fn tick<F: FnMut(&Record)>(&mut self, now: i64, mut out: F) {
        let w = now.div_euclid(self.cfg.window_ns);
        for i in 0..self.series.len() {
            let m = self.series[i].acc.mode;
            if (m == M_RUN || m == M_SUM) && self.series[i].has_win && self.series[i].win != w {
                self.emit_acc(i, &mut out);
            }
            let st = &mut self.series[i];
            if st.has_last && !st.missing_reported && now.saturating_sub(st.last_a) > self.cfg.stale_ns {
                st.missing_reported = true;
                let (id, lt, la, rung) = (st.id, st.last_t, st.last_a, st.rung);
                let fl = flags::MISSING;
                let rec = Record {
                    kind: Kind::Missing,
                    series: id,
                    t_first: lt,
                    t: lt,
                    a: la.saturating_add(self.cfg.stale_ns),
                    value: f64::NAN,
                    count: 1,
                    sum: f64::NAN,
                    min: f64::NAN,
                    max: f64::NAN,
                    verdict: self.verdict(fl, ACTION_ANNOTATE, 0, 0, rung),
                };
                self.counters.records_out += 1;
                out(&rec);
            }
        }
    }

    /// Emit everything pending (end of stream).
    pub fn flush<F: FnMut(&Record)>(&mut self, mut out: F) {
        for i in 0..self.series.len() {
            if self.series[i].acc.mode != M_NONE {
                self.emit_acc(i, &mut out);
            }
        }
    }
}

impl Acc {
    fn absorb(&mut self, s: &Sample, fl: u16, lag: i64) {
        let v = s.value;
        if self.n == 0 {
            self.first_t = s.t;
            self.sum = v;
            self.min = v;
            self.max = v;
        } else {
            self.sum = self.sum + v;
            if v < self.min {
                self.min = v;
            }
            if v > self.max {
                self.max = v;
            }
        }
        if self.mode != M_RUN {
            self.value = v; // last value
        }
        self.n += 1;
        self.last_t = s.t;
        self.last_a = s.a;
        self.flags |= fl;
        if lag > self.max_lag {
            self.max_lag = lag;
        }
    }
}

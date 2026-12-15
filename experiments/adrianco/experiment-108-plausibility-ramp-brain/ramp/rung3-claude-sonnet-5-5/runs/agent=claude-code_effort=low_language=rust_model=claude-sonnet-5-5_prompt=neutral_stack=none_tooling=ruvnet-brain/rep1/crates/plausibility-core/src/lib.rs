//! Reference hot path. No dependencies, no allocation per sample, integer
//! arithmetic only (ADR 5). Behaviour is defined by SPEC.md.

pub const FORMAT_VERSION: u8 = 1;

pub const F_MISSING: u16 = 1 << 0;
pub const F_ZEROED: u16 = 1 << 1;
pub const F_OVERFLOWED: u16 = 1 << 2;
pub const F_CORRUPTED: u16 = 1 << 3;
pub const F_OUT_OF_ORDER: u16 = 1 << 4;
pub const F_TOO_RAPID: u16 = 1 << 5;
pub const F_INFREQUENT: u16 = 1 << 6;
pub const F_DELAYED: u16 = 1 << 7;
pub const F_COORDINATION: u16 = 1 << 8;
pub const F_DEGRADATION: u16 = 1 << 9;
pub const F_UNCHECKED: u16 = 1 << 10;
pub const F_SUMMARISED: u16 = 1 << 11;
/// Bits 0..=9: the ten hazards.
pub const HAZARD_MASK: u16 = 0x03ff;

pub const A_PASS: u8 = 0;
pub const A_ANNOTATE: u8 = 1;
pub const A_DEDUP: u8 = 2;
pub const A_SUMMARISE: u8 = 3;
pub const A_SAMPLE: u8 = 4;

/// Confidence penalty per flag bit 0..=10 (SPEC.md section 5).
pub const PENALTY: [u8; 11] = [255, 100, 200, 200, 100, 40, 60, 80, 100, 100, 128];

pub fn confidence(flags: u16) -> u8 {
    let mut c: u8 = 255;
    let mut i = 0;
    while i < 11 {
        if flags & (1 << i) != 0 {
            c = c.saturating_sub(PENALTY[i]);
        }
        i += 1;
    }
    c
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sample,
    Run,
    Summary,
    Missing,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Sample => "sample",
            Kind::Run => "run",
            Kind::Summary => "summary",
            Kind::Missing => "missing",
        }
    }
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

#[derive(Clone, Copy, Debug)]
pub struct Record {
    pub series: u64,
    pub kind: Kind,
    /// First and last event time covered (deadline for `Missing`).
    pub t0: i64,
    pub t1: i64,
    /// Arrival time of the last sample covered (the tick time for `Missing`).
    pub a: i64,
    /// Last value (0 for `Missing`).
    pub v: f64,
    /// Summary-only fields; for other kinds `sum == min == max == v`.
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub verdict: Verdict,
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub series: u64,
    pub t: i64,
    pub a: i64,
    pub seq: Option<i64>,
    pub v: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct SeriesConfig {
    /// 0 disables staleness and infrequency checks.
    pub expected_interval_ns: i64,
    pub min: f64,
    pub max: f64,
    /// 0 disables the step check.
    pub max_step: f64,
    pub monotonic: bool,
    /// 0 disables the lag check.
    pub lag_limit_ns: i64,
}

impl Default for SeriesConfig {
    fn default() -> Self {
        SeriesConfig {
            expected_interval_ns: 0,
            min: -1.0e18,
            max: 1.0e18,
            max_step: 0.0,
            monotonic: false,
            lag_limit_ns: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub window_ns: i64,
    pub budget: u64,
    pub global_budget: u64,
    pub sample_keep: u64,
    pub max_series: usize,
    pub threshold_version: u16,
    pub stale_factor: i64,
    pub infrequent_factor: i64,
    pub cold_required: bool,
    pub default_series: SeriesConfig,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            window_ns: 1_000_000_000,
            budget: 100,
            global_budget: 1_000_000,
            sample_keep: 4,
            max_series: 100_000,
            threshold_version: 1,
            stale_factor: 3,
            infrequent_factor: 3,
            cold_required: false,
            default_series: SeriesConfig::default(),
        }
    }
}

const P_NONE: u8 = 0;
const P_RUN: u8 = 1;
const P_SUMMARY: u8 = 2;
const P_DROPPED: u8 = 3;

#[derive(Clone, Copy)]
struct Pending {
    kind: u8,
    win: i64,
    n: u64,
    t0: i64,
    t1: i64,
    a: i64,
    v: f64,
    sum: f64,
    min: f64,
    max: f64,
    flags: u16,
    lag_ms: u32,
    rung: u8,
}

const NO_PENDING: Pending = Pending {
    kind: P_NONE,
    win: 0,
    n: 0,
    t0: 0,
    t1: 0,
    a: 0,
    v: 0.0,
    sum: 0.0,
    min: 0.0,
    max: 0.0,
    flags: 0,
    lag_ms: 0,
    rung: 0,
};

#[derive(Clone, Copy)]
struct Series {
    id: u64,
    cfg: SeriesConfig,
    has_last: bool,
    last_t: i64,
    last_a: i64,
    has_seq: bool,
    last_seq: i64,
    last_bits: u64,
    has_finite: bool,
    last_finite: f64,
    missing_fired: bool,
    win: i64,
    win_count: u64,
    rung: u8,
    keep_ctr: u64,
    pend: Pending,
}

fn new_series(id: u64, cfg: SeriesConfig, win: i64) -> Series {
    Series {
        id,
        cfg,
        has_last: false,
        last_t: 0,
        last_a: 0,
        has_seq: false,
        last_seq: 0,
        last_bits: 0,
        has_finite: false,
        last_finite: 0.0,
        missing_fired: false,
        win,
        win_count: 0,
        rung: 0,
        keep_ctr: 0,
        pend: NO_PENDING,
    }
}

pub struct Core {
    cfg: Config,
    series: Vec<Series>,
    table: Vec<u32>,
    mask: usize,
    gwin: i64,
    gcount: u64,
    cold_valid_until_ns: i64,
    /// Samples that arrived for series beyond `max_series`.
    pub unchecked_overflow: u64,
}

fn hash(id: u64) -> u64 {
    let mut z = id.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn lag_ms_of(lag_ns: i64) -> u32 {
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

fn rung_for(count: u64, budget: u64) -> u8 {
    if count <= budget {
        0
    } else if count <= budget.saturating_mul(4) {
        1
    } else if count <= budget.saturating_mul(16) {
        2
    } else {
        3
    }
}

fn mk_record(
    cfg: &Config,
    series: u64,
    kind: Kind,
    action: u8,
    t0: i64,
    t1: i64,
    a: i64,
    v: f64,
    (sum, min, max): (f64, f64, f64),
    mut flags: u16,
    suppressed: u64,
    lag_ms: u32,
    rung: u8,
) -> Record {
    if suppressed > 0 {
        flags |= F_SUMMARISED;
    }
    Record {
        series,
        kind,
        t0,
        t1,
        a,
        v,
        sum,
        min,
        max,
        verdict: Verdict {
            confidence: confidence(flags),
            action,
            flags,
            suppressed: if suppressed > u32::MAX as u64 { u32::MAX } else { suppressed as u32 },
            lag_ms,
            format_version: FORMAT_VERSION,
            rung,
            threshold_version: cfg.threshold_version,
        },
    }
}

fn flush_pending<F: FnMut(&Record)>(cfg: &Config, s: &mut Series, emit: &mut F) {
    let p = s.pend;
    if p.kind == P_NONE {
        return;
    }
    s.pend = NO_PENDING;
    let (kind, action, stats) = match p.kind {
        P_RUN => (Kind::Run, A_DEDUP, (p.v, p.v, p.v)),
        P_SUMMARY => (Kind::Summary, A_SUMMARISE, (p.sum, p.min, p.max)),
        _ => (Kind::Sample, A_SAMPLE, (p.v, p.v, p.v)),
    };
    let r = mk_record(
        cfg, s.id, kind, action, p.t0, p.t1, p.a, p.v, stats, p.flags, p.n - 1, p.lag_ms, p.rung,
    );
    emit(&r);
}

impl Core {
    pub fn new(cfg: Config) -> Core {
        let mut size = 2usize;
        while size < cfg.max_series.saturating_mul(2) {
            size <<= 1;
        }
        Core {
            series: Vec::with_capacity(cfg.max_series),
            table: vec![0u32; size],
            mask: size - 1,
            gwin: 0,
            gcount: 0,
            cold_valid_until_ns: 0,
            unchecked_overflow: 0,
            cfg,
        }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    pub fn series_count(&self) -> usize {
        self.series.len()
    }

    /// Install a cold-path table: cold flags are valid until `valid_until_ns`
    /// (stream time). With `cold_required`, later arrivals carry UNCHECKED (ADR 7, 8).
    pub fn set_cold_valid_until(&mut self, valid_until_ns: i64) {
        self.cold_valid_until_ns = valid_until_ns;
    }

    fn find(&self, id: u64) -> Option<usize> {
        let mut i = (hash(id) as usize) & self.mask;
        loop {
            let e = self.table[i];
            if e == 0 {
                return None;
            }
            if self.series[(e - 1) as usize].id == id {
                return Some((e - 1) as usize);
            }
            i = (i + 1) & self.mask;
        }
    }

    fn insert(&mut self, id: u64, cfg: SeriesConfig, win: i64) -> Option<usize> {
        if self.series.len() >= self.cfg.max_series {
            return None;
        }
        let idx = self.series.len();
        self.series.push(new_series(id, cfg, win));
        let mut i = (hash(id) as usize) & self.mask;
        while self.table[i] != 0 {
            i = (i + 1) & self.mask;
        }
        self.table[i] = (idx + 1) as u32;
        Some(idx)
    }

    /// Set per-series thresholds, creating the series if needed.
    /// Returns false if the series cap is reached.
    pub fn configure(&mut self, id: u64, cfg: SeriesConfig) -> bool {
        match self.find(id) {
            Some(i) => {
                self.series[i].cfg = cfg;
                true
            }
            None => self.insert(id, cfg, 0).is_some(),
        }
    }

    pub fn observe<F: FnMut(&Record)>(&mut self, s: &Sample, emit: &mut F) {
        let wn = self.cfg.window_ns;
        let a = s.a;
        let w_raw = if a < 0 { 0 } else { a / wn };
        let w_g = if w_raw > self.gwin { w_raw } else { self.gwin };
        if w_g != self.gwin {
            self.gwin = w_g;
            self.gcount = 0;
        }
        self.gcount += 1;
        let global_rapid = self.gcount > self.cfg.global_budget;
        let lag_ns = a.saturating_sub(s.t);
        let lag_ms = lag_ms_of(lag_ns);

        let idx = match self.find(s.series) {
            Some(i) => i,
            None => match self.insert(s.series, self.cfg.default_series, w_g) {
                Some(i) => i,
                None => {
                    self.unchecked_overflow += 1;
                    let r = mk_record(
                        &self.cfg, s.series, Kind::Sample, A_ANNOTATE, s.t, s.t, a, s.v,
                        (s.v, s.v, s.v), F_UNCHECKED, 0, lag_ms, 0,
                    );
                    emit(&r);
                    return;
                }
            },
        };
        let cfg = &self.cfg;
        let cold_expired = cfg.cold_required && a > self.cold_valid_until_ns;
        let ser = &mut self.series[idx];

        // Window roll and rung escalation (ADR 6).
        let w = if w_raw > ser.win { w_raw } else { ser.win };
        if w > ser.win {
            let d = w - ser.win;
            let mut r = ser.rung;
            let mut k = 0;
            while k < d && r > 0 {
                r -= 1;
                k += 1;
            }
            ser.rung = r;
            ser.win = w;
            ser.win_count = 0;
        }
        ser.win_count += 1;
        let need = rung_for(ser.win_count, cfg.budget);
        if need > ser.rung {
            ser.rung = need;
        }

        // Checks (SPEC.md section 4).
        let v = s.v;
        let finite = v.is_finite();
        let mut flags: u16 = 0;
        if cold_expired {
            flags |= F_UNCHECKED;
        }
        if !finite {
            flags |= F_CORRUPTED;
        } else if v < ser.cfg.min || v > ser.cfg.max {
            flags |= F_OVERFLOWED;
        }
        let ooo = ser.has_last
            && (s.t < ser.last_t
                || (s.seq.is_some() && ser.has_seq && s.seq.unwrap() <= ser.last_seq));
        let same = ser.has_last && v.to_bits() == ser.last_bits;
        if ooo {
            flags |= F_OUT_OF_ORDER;
        } else {
            if finite && ser.has_finite {
                if ser.cfg.monotonic && v < ser.last_finite {
                    flags |= F_OVERFLOWED;
                }
                if ser.cfg.max_step > 0.0 && (v - ser.last_finite).abs() > ser.cfg.max_step {
                    flags |= F_CORRUPTED;
                }
            }
            if ser.has_last
                && ser.cfg.expected_interval_ns > 0
                && s.t.saturating_sub(ser.last_t)
                    > ser.cfg.expected_interval_ns.saturating_mul(cfg.infrequent_factor)
            {
                flags |= F_INFREQUENT;
            }
        }
        if ser.cfg.lag_limit_ns > 0 && lag_ns > ser.cfg.lag_limit_ns {
            flags |= F_DELAYED;
        }
        if ser.rung > 0 || global_rapid {
            flags |= F_TOO_RAPID;
        }

        // State update.
        let first = !ser.has_last;
        if !ooo {
            ser.has_last = true;
            ser.last_t = s.t;
            if let Some(q) = s.seq {
                ser.has_seq = true;
                ser.last_seq = q;
            }
            ser.last_bits = v.to_bits();
            if finite {
                ser.has_finite = true;
                ser.last_finite = v;
            }
        }
        if first || a > ser.last_a {
            ser.last_a = a;
        }
        ser.missing_fired = false;

        // Dispatch on the rung.
        let rung = ser.rung;
        match rung {
            0 => {
                flush_pending(cfg, ser, emit);
                let act = if flags == 0 { A_PASS } else { A_ANNOTATE };
                let r = mk_record(cfg, ser.id, Kind::Sample, act, s.t, s.t, a, v, (v, v, v), flags, 0, lag_ms, rung);
                emit(&r);
            }
            1 => {
                let absorb = (flags & !F_TOO_RAPID) == 0 && same;
                if absorb {
                    if ser.pend.kind == P_RUN && ser.pend.win == w {
                        let p = &mut ser.pend;
                        p.n += 1;
                        p.t1 = s.t;
                        p.a = a;
                        p.flags |= flags;
                        p.lag_ms = lag_ms;
                        p.rung = rung;
                    } else {
                        flush_pending(cfg, ser, emit);
                        ser.pend = Pending {
                            kind: P_RUN, win: w, n: 1, t0: s.t, t1: s.t, a, v, sum: v, min: v, max: v,
                            flags, lag_ms, rung,
                        };
                    }
                } else {
                    flush_pending(cfg, ser, emit);
                    let act = if flags == 0 { A_PASS } else { A_ANNOTATE };
                    let r = mk_record(cfg, ser.id, Kind::Sample, act, s.t, s.t, a, v, (v, v, v), flags, 0, lag_ms, rung);
                    emit(&r);
                }
            }
            2 => {
                if ser.pend.kind == P_SUMMARY && ser.pend.win == w {
                    let p = &mut ser.pend;
                    p.n += 1;
                    p.t1 = s.t;
                    p.a = a;
                    p.v = v;
                    p.sum += v;
                    if v < p.min {
                        p.min = v;
                    }
                    if v > p.max {
                        p.max = v;
                    }
                    p.flags |= flags;
                    p.lag_ms = lag_ms;
                    p.rung = rung;
                } else {
                    flush_pending(cfg, ser, emit);
                    ser.pend = Pending {
                        kind: P_SUMMARY, win: w, n: 1, t0: s.t, t1: s.t, a, v, sum: 0.0 + v, min: v, max: v,
                        flags, lag_ms, rung,
                    };
                }
            }
            _ => {
                let keep = ser.keep_ctr % cfg.sample_keep.max(1) == 0;
                ser.keep_ctr = ser.keep_ctr.wrapping_add(1);
                if keep {
                    let mut f = flags;
                    let mut sup = 0u64;
                    let mut t0 = s.t;
                    if ser.pend.kind == P_DROPPED {
                        sup = ser.pend.n;
                        f |= ser.pend.flags;
                        t0 = ser.pend.t0;
                        ser.pend = NO_PENDING;
                    } else {
                        flush_pending(cfg, ser, emit);
                    }
                    let r = mk_record(cfg, ser.id, Kind::Sample, A_SAMPLE, t0, s.t, a, v, (v, v, v), f, sup, lag_ms, rung);
                    emit(&r);
                } else if ser.pend.kind == P_DROPPED {
                    let p = &mut ser.pend;
                    p.n += 1;
                    p.t1 = s.t;
                    p.a = a;
                    p.v = v;
                    p.flags |= flags;
                    p.lag_ms = lag_ms;
                    p.rung = rung;
                } else {
                    flush_pending(cfg, ser, emit);
                    ser.pend = Pending {
                        kind: P_DROPPED, win: w, n: 1, t0: s.t, t1: s.t, a, v, sum: v, min: v, max: v,
                        flags, lag_ms, rung,
                    };
                }
            }
        }
    }

    /// Advance stream time: flush pending records of finished windows and
    /// emit `Missing` records for stale series.
    pub fn tick<F: FnMut(&Record)>(&mut self, now: i64, emit: &mut F) {
        let wn = self.cfg.window_ns;
        let wnow = if now < 0 { 0 } else { now / wn };
        let cfg = &self.cfg;
        for ser in self.series.iter_mut() {
            if ser.pend.kind != P_NONE && ser.pend.win < wnow {
                flush_pending(cfg, ser, emit);
            }
            let e = ser.cfg.expected_interval_ns;
            if ser.has_last && !ser.missing_fired && e > 0 {
                let stale = e.saturating_mul(cfg.stale_factor);
                if now.saturating_sub(ser.last_a) > stale {
                    ser.missing_fired = true;
                    let deadline = ser.last_a.saturating_add(stale);
                    let r = mk_record(
                        cfg, ser.id, Kind::Missing, A_ANNOTATE, deadline, deadline, now, 0.0,
                        (0.0, 0.0, 0.0), F_MISSING, 0, 0, ser.rung,
                    );
                    emit(&r);
                }
            }
        }
    }

    /// Emit every pending record (end of stream).
    pub fn flush<F: FnMut(&Record)>(&mut self, emit: &mut F) {
        let cfg = &self.cfg;
        for ser in self.series.iter_mut() {
            flush_pending(cfg, ser, emit);
        }
    }
}

#[cfg(test)]
mod tests;

// ---------------------------------------------------------------------------
// Versioned immutable threshold table with atomic pointer swap (ADR 8).
// ---------------------------------------------------------------------------

/// Immutable cold-path product: per-series config, cold flags and a validity deadline.
#[derive(Clone, Debug, Default)]
pub struct ThresholdTable {
    pub version: u16,
    pub cold_valid_until_ns: i64,
    pub series: Vec<(u64, SeriesConfig)>,
    /// Cold flags (hazards 2, 4-cross, 9, 10) per series, valid until `cold_valid_until_ns`.
    pub cold_flags: Vec<(u64, u16)>,
}

/// Atomic pointer to the current table. Published tables are never freed before the
/// handle is dropped (retired tables are parked: a conservative grace period).
pub struct TableHandle {
    ptr: std::sync::atomic::AtomicPtr<ThresholdTable>,
    retired: std::sync::Mutex<Vec<*mut ThresholdTable>>,
}
unsafe impl Send for TableHandle {}
unsafe impl Sync for TableHandle {}

impl Default for TableHandle {
    fn default() -> Self {
        Self::new()
    }
}

impl TableHandle {
    pub fn new() -> Self {
        TableHandle {
            ptr: std::sync::atomic::AtomicPtr::new(std::ptr::null_mut()),
            retired: std::sync::Mutex::new(Vec::new()),
        }
    }
    /// Publish a new table with an atomic swap.
    pub fn publish(&self, t: ThresholdTable) {
        let new = Box::into_raw(Box::new(t));
        let old = self.ptr.swap(new, std::sync::atomic::Ordering::AcqRel);
        if !old.is_null() {
            self.retired.lock().unwrap().push(old);
        }
    }
    /// Current table (valid while the handle lives).
    pub fn load(&self) -> Option<&ThresholdTable> {
        let p = self.ptr.load(std::sync::atomic::Ordering::Acquire);
        if p.is_null() { None } else { Some(unsafe { &*p }) }
    }
}

impl Drop for TableHandle {
    fn drop(&mut self) {
        let p = *self.ptr.get_mut();
        if !p.is_null() {
            drop(unsafe { Box::from_raw(p) });
        }
        for r in self.retired.get_mut().unwrap().drain(..) {
            drop(unsafe { Box::from_raw(r) });
        }
    }
}

impl Core {
    /// Adopt the handle's table if its version differs from the one in use.
    /// Stamps `threshold_version` into subsequent verdicts. Returns true if applied.
    pub fn poll_table(&mut self, h: &TableHandle) -> bool {
        let Some(t) = h.load() else { return false };
        if t.version == self.cfg.threshold_version && self.cold_valid_until_ns == t.cold_valid_until_ns {
            return false;
        }
        for (id, c) in &t.series {
            self.configure(*id, *c);
        }
        self.cfg.threshold_version = t.version;
        self.cold_valid_until_ns = t.cold_valid_until_ns;
        true
    }
    pub fn cold_valid_until(&self) -> i64 {
        self.cold_valid_until_ns
    }
}

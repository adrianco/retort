//! `plausibility-core`: the reference hot path of the Plausibility filter.
//!
//! A pure, deterministic state machine. `observe`, `tick` and `flush` never
//! allocate, never perform I/O and use integer arithmetic for everything except
//! the comparisons, the `max_step` subtraction and the summary `sum` (ADR 5).
//! All storage is allocated once in [`Filter::new`].
//!
//! The behaviour is specified in `SPEC.md` at the repository root; the Go
//! port in `go/core` implements the same rules and both are checked against
//! the golden corpus (ADR 4).
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;
use alloc::vec::Vec;

// ---------------------------------------------------------------- flags ----

pub const MISSING: u16 = 1 << 0;
pub const ZEROED: u16 = 1 << 1;
pub const OVERFLOWED: u16 = 1 << 2;
pub const CORRUPTED: u16 = 1 << 3;
pub const OUT_OF_ORDER: u16 = 1 << 4;
pub const TOO_RAPID: u16 = 1 << 5;
pub const INFREQUENT: u16 = 1 << 6;
pub const DELAYED: u16 = 1 << 7;
pub const COORDINATION: u16 = 1 << 8;
pub const DEGRADATION: u16 = 1 << 9;
pub const UNCHECKED: u16 = 1 << 10;
pub const SUMMARISED: u16 = 1 << 11;
/// The ten hazard bits.
pub const HAZARD_MASK: u16 = 0x03FF;
/// Hazards decided (or co-decided) by the cold path: 2, 4, 9, 10.
pub const COLD_MASK: u16 = ZEROED | CORRUPTED | COORDINATION | DEGRADATION;
/// Bits 12..15 must be zero in format version 1.
pub const RESERVED_MASK: u16 = 0xF000;

pub const FORMAT_VERSION: u8 = 1;

/// Confidence penalty per flag bit (bit index -> penalty). SPEC.md §4.
pub const PENALTY: [u8; 12] = [255, 128, 192, 192, 96, 32, 64, 64, 64, 48, 16, 0];

pub const FLAG_NAMES: [&str; 12] = [
    "missing",
    "zeroed",
    "overflowed",
    "corrupted",
    "out_of_order",
    "too_rapid",
    "infrequent",
    "delayed",
    "coordination",
    "degradation",
    "unchecked",
    "summarised",
];

/// Confidence = 255 minus the saturating sum of the penalties of set bits.
pub fn confidence(flags: u16) -> u8 {
    let mut c: u8 = 255;
    let mut i = 0;
    while i < 12 {
        if flags & (1 << i) != 0 {
            c = c.saturating_sub(PENALTY[i]);
        }
        i += 1;
    }
    c
}

// ------------------------------------------------------- actions, rungs ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Action {
    Pass = 0,
    Annotate = 1,
    Dedup = 2,
    Summarise = 3,
    Sample = 4,
}

impl Action {
    pub fn name(self) -> &'static str {
        ["pass", "annotate", "dedup", "summarise", "sample"][self as usize]
    }
    pub fn from_u8(v: u8) -> Option<Action> {
        Some(match v {
            0 => Action::Pass,
            1 => Action::Annotate,
            2 => Action::Dedup,
            3 => Action::Summarise,
            4 => Action::Sample,
            _ => return None,
        })
    }
}

pub const RUNG_PASS: u8 = 0;
pub const RUNG_DEDUP: u8 = 1;
pub const RUNG_SUMMARISE: u8 = 2;
pub const RUNG_SAMPLE: u8 = 3;
pub const RUNG_NAMES: [&str; 4] = ["pass", "dedup", "summarise", "sample"];

/// Ladder target for a window count (ADR 6).
pub fn rung_target(count: u32, budget: u32) -> u8 {
    let b = budget as u64;
    let c = count as u64;
    if c <= b {
        RUNG_PASS
    } else if c <= b * 4 {
        RUNG_DEDUP
    } else if c <= b * 16 {
        RUNG_SUMMARISE
    } else {
        RUNG_SAMPLE
    }
}

// --------------------------------------------------------------- verdict ----

/// The 16-byte verdict (ADR 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub confidence: u8,
    pub action: Action,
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
        b[1] = self.action as u8;
        b[2..4].copy_from_slice(&self.flags.to_le_bytes());
        b[4..8].copy_from_slice(&self.suppressed.to_le_bytes());
        b[8..12].copy_from_slice(&self.lag_ms.to_le_bytes());
        b[12] = self.format_version;
        b[13] = self.rung;
        b[14..16].copy_from_slice(&self.threshold_version.to_le_bytes());
        b
    }

    /// Parse a verdict; rejects unknown actions/rungs, reserved bits and
    /// unknown format versions.
    pub fn from_bytes(b: &[u8; 16]) -> Option<Verdict> {
        let flags = u16::from_le_bytes([b[2], b[3]]);
        if flags & RESERVED_MASK != 0 || b[12] != FORMAT_VERSION || b[13] > RUNG_SAMPLE {
            return None;
        }
        Some(Verdict {
            confidence: b[0],
            action: Action::from_u8(b[1])?,
            flags,
            suppressed: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            lag_ms: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            format_version: b[12],
            rung: b[13],
            threshold_version: u16::from_le_bytes([b[14], b[15]]),
        })
    }
}

// ---------------------------------------------------------- input/output ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueKind {
    Gauge,
    Counter,
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub series: u64,
    /// Source sequence number; 0 means "none".
    pub seq: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub value: f64,
    pub kind: ValueKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordKind {
    Sample,
    Run,
    Summary,
    Missing,
}

impl RecordKind {
    pub fn name(self) -> &'static str {
        match self {
            RecordKind::Sample => "sample",
            RecordKind::Run => "run",
            RecordKind::Summary => "summary",
            RecordKind::Missing => "missing",
        }
    }
}

/// One output record: a sample, a run, a summary or a missing-update marker,
/// together with its verdict.
#[derive(Clone, Copy, Debug)]
pub struct Record {
    pub kind: RecordKind,
    pub series: u64,
    pub first_ns: i64,
    pub last_ns: i64,
    pub value: f64,
    pub count: u32,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub verdict: Verdict,
}

// ---------------------------------------------------------------- config ----

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub max_series: usize,
    pub window_ns: i64,
    pub budget: u32,
    pub global_budget: u32,
    pub sample_keep: u32,
    pub value_limit: f64,
    pub overflow_limit: f64,
    pub max_step: f64,
    pub ewma_shift: u32,
    pub warmup: u32,
    pub infrequent_num: i64,
    pub infrequent_den: i64,
    pub stale_factor: i64,
    pub delay_factor: i64,
    pub delay_slack_ns: i64,
    pub max_lag_ns: i64,
    pub cold_enabled: bool,
    pub threshold_version: u16,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            max_series: 4096,
            window_ns: 1_000_000_000,
            budget: 8,
            global_budget: 100_000,
            sample_keep: 8,
            value_limit: 1e12,
            overflow_limit: 9_223_372_036_854_775_808.0, // 2^63
            max_step: 1e9,
            ewma_shift: 3,
            warmup: 4,
            infrequent_num: 3,
            infrequent_den: 2,
            stale_factor: 3,
            delay_factor: 4,
            delay_slack_ns: 50_000_000,
            max_lag_ns: 5_000_000_000,
            cold_enabled: false,
            threshold_version: 1,
        }
    }
}

// ----------------------------------------------------------------- state ----

#[derive(Clone, Copy)]
struct Agg {
    active: bool,
    kind: RecordKind,
    rung: u8,
    count: u32,
    first_ns: i64,
    last_ns: i64,
    value: f64,
    sum: f64,
    min: f64,
    max: f64,
    flags: u16,
    lag_ms: u32,
}

const AGG_EMPTY: Agg = Agg {
    active: false,
    kind: RecordKind::Sample,
    rung: 0,
    count: 0,
    first_ns: 0,
    last_ns: 0,
    value: 0.0,
    sum: 0.0,
    min: 0.0,
    max: 0.0,
    flags: 0,
    lag_ms: 0,
};

#[derive(Clone, Copy)]
struct Series {
    id: u64,
    n: u32,
    last_event_ns: i64,
    last_arrival_ns: i64,
    last_seq: u64,
    last_value: f64,
    has_value: bool,
    ivl_ewma: i64,
    ivl_n: u32,
    lag_ewma: i64,
    lag_n: u32,
    deadline_ns: i64,
    missing_reported: bool,
    window: i64,
    window_count: u32,
    rung: u8,
    cold_flags: u16,
    cold_valid_until_ns: i64,
    pending: Agg,
}

const NO_DEADLINE: i64 = i64::MAX;

impl Series {
    fn new(id: u64) -> Series {
        Series {
            id,
            n: 0,
            last_event_ns: 0,
            last_arrival_ns: 0,
            last_seq: 0,
            last_value: 0.0,
            has_value: false,
            ivl_ewma: 0,
            ivl_n: 0,
            lag_ewma: 0,
            lag_n: 0,
            deadline_ns: NO_DEADLINE,
            missing_reported: false,
            window: 0,
            window_count: 0,
            rung: RUNG_PASS,
            cold_flags: 0,
            cold_valid_until_ns: i64::MIN,
            pending: AGG_EMPTY,
        }
    }
}

const EMPTY_SLOT: u32 = u32::MAX;

/// Counters about the filter itself (heartbeat material, ADR 7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub samples_in: u64,
    pub records_out: u64,
    pub unchecked_over_cap: u64,
    pub suppressed: u64,
}

/// The hot-path filter.
pub struct Filter {
    cfg: Config,
    series: Vec<Series>, // insertion order, capacity fixed at construction
    index: Vec<u32>,     // open-addressing table of indices into `series`
    index_mask: usize,
    global_window: i64,
    global_count: u32,
    global_started: bool,
    stats: Stats,
}

fn hash(id: u64) -> u64 {
    // SplitMix64 finaliser: good spread for sequential ids.
    let mut z = id.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn ewma(old: i64, x: i64, shift: u32) -> i64 {
    // Floor division by 2^shift (arithmetic shift), saturating.
    old.saturating_add(x.saturating_sub(old) >> shift)
}

/// Interval baseline: slow to shrink (shift + 3), and growth per step is
/// capped by clamping the input to twice the baseline (SPEC.md §5.6).
fn interval_ewma(old: i64, interval: i64, shift: u32) -> i64 {
    let x = if interval > old.saturating_mul(2) { old.saturating_mul(2) } else { interval };
    if x < old {
        ewma(old, x, shift + 3)
    } else {
        ewma(old, x, shift)
    }
}

/// Dedup identity: equal bit patterns, with all NaNs equal (SPEC.md §6).
pub fn same_value(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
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

impl Filter {
    pub fn new(cfg: Config) -> Filter {
        let cap = cfg.max_series.max(1);
        let mut slots = 1usize;
        while slots < cap * 2 {
            slots <<= 1;
        }
        Filter {
            cfg,
            series: Vec::with_capacity(cap),
            index: alloc::vec![EMPTY_SLOT; slots],
            index_mask: slots - 1,
            global_window: 0,
            global_count: 0,
            global_started: false,
            stats: Stats::default(),
        }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }
    pub fn stats(&self) -> Stats {
        self.stats
    }
    pub fn series_count(&self) -> usize {
        self.series.len()
    }

    fn find(&self, id: u64) -> Result<usize, usize> {
        let mut i = (hash(id) as usize) & self.index_mask;
        loop {
            let s = self.index[i];
            if s == EMPTY_SLOT {
                return Err(i);
            }
            if self.series[s as usize].id == id {
                return Ok(s as usize);
            }
            i = (i + 1) & self.index_mask;
        }
    }

    fn lookup_or_insert(&mut self, id: u64) -> Option<usize> {
        match self.find(id) {
            Ok(i) => Some(i),
            Err(slot) => {
                if self.series.len() >= self.cfg.max_series.max(1) {
                    return None;
                }
                let idx = self.series.len();
                self.series.push(Series::new(id)); // within reserved capacity
                self.index[slot] = idx as u32;
                Some(idx)
            }
        }
    }

    /// Install cold-path flags for a series (ADR 8). Creates the series if
    /// needed (subject to the cap). Returns false if the cap was hit.
    pub fn apply_cold(&mut self, series: u64, flags: u16, valid_until_ns: i64) -> bool {
        match self.lookup_or_insert(series) {
            Some(i) => {
                let s = &mut self.series[i];
                s.cold_flags = flags & COLD_MASK;
                s.cold_valid_until_ns = valid_until_ns;
                true
            }
            None => false,
        }
    }

    fn cold_bits(cfg: &Config, s: &Series, now: i64) -> u16 {
        if cfg.cold_enabled && now < s.cold_valid_until_ns {
            s.cold_flags & COLD_MASK
        } else {
            UNCHECKED
        }
    }

    fn emit_record<F: FnMut(&Record)>(stats: &mut Stats, rec: Record, out: &mut F) {
        stats.records_out += 1;
        stats.suppressed += rec.verdict.suppressed as u64;
        out(&rec);
    }

    fn emit_pending<F: FnMut(&Record)>(cfg: &Config, stats: &mut Stats, s: &mut Series, out: &mut F) {
        let a = s.pending;
        if !a.active {
            return;
        }
        s.pending = AGG_EMPTY;
        let flags = a.flags | SUMMARISED;
        let action = match a.kind {
            RecordKind::Run => Action::Dedup,
            RecordKind::Summary => Action::Summarise,
            _ => Action::Sample,
        };
        let rec = Record {
            kind: a.kind,
            series: s.id,
            first_ns: a.first_ns,
            last_ns: a.last_ns,
            value: a.value,
            count: a.count,
            sum: a.sum,
            min: a.min,
            max: a.max,
            verdict: Verdict {
                confidence: confidence(flags),
                action,
                flags,
                suppressed: a.count - 1,
                lag_ms: a.lag_ms,
                format_version: FORMAT_VERSION,
                rung: a.rung,
                threshold_version: cfg.threshold_version,
            },
        };
        Self::emit_record(stats, rec, out);
    }

    /// Judge one sample. Emits zero or more records through `out`.
    pub fn observe<F: FnMut(&Record)>(&mut self, smp: &Sample, mut out: F) {
        let cfg = self.cfg;
        self.stats.samples_in += 1;
        let w = smp.arrival_ns.div_euclid(cfg.window_ns.max(1));

        // Global window.
        if !self.global_started || w > self.global_window {
            self.global_started = true;
            self.global_window = w;
            self.global_count = 0;
        }
        self.global_count = self.global_count.saturating_add(1);
        let global_over = self.global_count > cfg.global_budget;

        let lag = smp.arrival_ns.saturating_sub(smp.event_ns);
        let idx = match self.lookup_or_insert(smp.series) {
            Some(i) => i,
            None => {
                self.stats.unchecked_over_cap += 1;
                let flags = UNCHECKED | if global_over { TOO_RAPID } else { 0 };
                let rec = Record {
                    kind: RecordKind::Sample,
                    series: smp.series,
                    first_ns: smp.arrival_ns,
                    last_ns: smp.arrival_ns,
                    value: smp.value,
                    count: 1,
                    sum: smp.value,
                    min: smp.value,
                    max: smp.value,
                    verdict: Verdict {
                        confidence: confidence(flags),
                        action: if flags & HAZARD_MASK != 0 { Action::Annotate } else { Action::Pass },
                        flags,
                        suppressed: 0,
                        lag_ms: lag_ms(lag),
                        format_version: FORMAT_VERSION,
                        rung: RUNG_PASS,
                        threshold_version: cfg.threshold_version,
                    },
                };
                Self::emit_record(&mut self.stats, rec, &mut out);
                return;
            }
        };
        let stats = &mut self.stats;
        let s = &mut self.series[idx];

        // Per-series window and ladder.
        if s.n == 0 {
            s.window = w;
            s.window_count = 0;
        } else if w > s.window {
            Self::emit_pending(&cfg, stats, s, &mut out);
            let elapsed = w - s.window;
            let dec = if elapsed > s.rung as i64 { s.rung } else { elapsed as u8 };
            s.rung -= dec;
            s.window = w;
            s.window_count = 0;
        }
        s.window_count = s.window_count.saturating_add(1);
        let target = rung_target(s.window_count, cfg.budget);
        if target > s.rung {
            Self::emit_pending(&cfg, stats, s, &mut out);
            s.rung = target;
        }

        // Checks.
        let mut flags: u16 = 0;
        if s.window_count > cfg.budget || global_over {
            flags |= TOO_RAPID;
        }
        if lag > cfg.max_lag_ns
            || (s.lag_n >= cfg.warmup
                && lag > s.lag_ewma.saturating_mul(cfg.delay_factor).saturating_add(cfg.delay_slack_ns))
        {
            flags |= DELAYED;
        }
        if s.n > 0
            && ((smp.seq != 0 && s.last_seq != 0 && smp.seq <= s.last_seq) || smp.event_ns < s.last_event_ns)
        {
            flags |= OUT_OF_ORDER;
        }
        let interval = if s.n > 0 { smp.event_ns.saturating_sub(s.last_event_ns) } else { 0 };
        if s.ivl_n >= cfg.warmup
            && interval > 0
            && interval.saturating_mul(cfg.infrequent_den) > s.ivl_ewma.saturating_mul(cfg.infrequent_num)
        {
            flags |= INFREQUENT;
        }
        let v = smp.value;
        let mut value_ok = true;
        if v.is_nan() {
            flags |= CORRUPTED;
            value_ok = false;
        } else if v.is_infinite() || v >= cfg.overflow_limit || v <= -cfg.overflow_limit {
            flags |= OVERFLOWED;
            value_ok = false;
        } else if v > cfg.value_limit || v < -cfg.value_limit {
            flags |= CORRUPTED;
            value_ok = false;
        } else {
            match smp.kind {
                ValueKind::Counter => {
                    if v < 0.0 || (s.has_value && v < s.last_value) {
                        flags |= OVERFLOWED;
                    }
                }
                ValueKind::Gauge => {
                    if s.has_value {
                        let d = v - s.last_value;
                        if d > cfg.max_step || d < -cfg.max_step {
                            flags |= CORRUPTED;
                        }
                    }
                }
            }
        }
        flags |= Self::cold_bits(&cfg, s, smp.arrival_ns);

        // State update.
        if flags & (OUT_OF_ORDER | TOO_RAPID) == 0 && s.rung == RUNG_PASS && interval > 0 {
            s.ivl_ewma = if s.ivl_n == 0 { interval } else { interval_ewma(s.ivl_ewma, interval, cfg.ewma_shift) };
            s.ivl_n = s.ivl_n.saturating_add(1);
        }
        if flags & DELAYED == 0 && lag >= 0 {
            s.lag_ewma = if s.lag_n == 0 { lag } else { ewma(s.lag_ewma, lag, cfg.ewma_shift) };
            s.lag_n = s.lag_n.saturating_add(1);
        }
        if value_ok {
            s.last_value = v;
            s.has_value = true;
        }
        if smp.seq > s.last_seq {
            s.last_seq = smp.seq;
        }
        if s.n == 0 || smp.event_ns > s.last_event_ns {
            s.last_event_ns = smp.event_ns;
        }
        s.last_arrival_ns = smp.arrival_ns;
        s.n = s.n.saturating_add(1);
        s.missing_reported = false;
        s.deadline_ns = if s.ivl_n >= 1 {
            smp.arrival_ns.saturating_add(s.ivl_ewma.saturating_mul(cfg.stale_factor))
        } else {
            NO_DEADLINE
        };

        // Output by rung.
        let lm = lag_ms(lag);
        let rung = s.rung;
        if rung == RUNG_PASS {
            let action = if flags & HAZARD_MASK != 0 { Action::Annotate } else { Action::Pass };
            let rec = Record {
                kind: RecordKind::Sample,
                series: s.id,
                first_ns: smp.arrival_ns,
                last_ns: smp.arrival_ns,
                value: v,
                count: 1,
                sum: v,
                min: v,
                max: v,
                verdict: Verdict {
                    confidence: confidence(flags),
                    action,
                    flags,
                    suppressed: 0,
                    lag_ms: lm,
                    format_version: FORMAT_VERSION,
                    rung,
                    threshold_version: cfg.threshold_version,
                },
            };
            Self::emit_record(stats, rec, &mut out);
            return;
        }
        let kind = match rung {
            RUNG_DEDUP => RecordKind::Run,
            RUNG_SUMMARISE => RecordKind::Summary,
            _ => RecordKind::Sample,
        };
        let p = &s.pending;
        let absorb = p.active
            && p.kind == kind
            && p.rung == rung
            && (kind != RecordKind::Run || same_value(p.value, v));
        if !absorb {
            Self::emit_pending(&cfg, stats, s, &mut out);
            s.pending = Agg {
                active: true,
                kind,
                rung,
                count: 1,
                first_ns: smp.arrival_ns,
                last_ns: smp.arrival_ns,
                value: v,
                sum: v,
                min: v,
                max: v,
                flags,
                lag_ms: lm,
            };
        } else {
            let p = &mut s.pending;
            p.count = p.count.saturating_add(1);
            p.last_ns = smp.arrival_ns;
            p.value = v;
            p.sum += v;
            if v < p.min {
                p.min = v;
            }
            if v > p.max {
                p.max = v;
            }
            p.flags |= flags;
            p.lag_ms = lm;
        }
        if kind == RecordKind::Sample && s.pending.count >= cfg.sample_keep.max(1) {
            Self::emit_pending(&cfg, stats, s, &mut out);
        }
    }

    /// Advance stream time: closes aggregates whose window has ended and
    /// reports series whose staleness deadline has passed.
    pub fn tick<F: FnMut(&Record)>(&mut self, now_ns: i64, mut out: F) {
        let cfg = self.cfg;
        let w = now_ns.div_euclid(cfg.window_ns.max(1));
        let stats = &mut self.stats;
        for s in self.series.iter_mut() {
            if s.pending.active && w > s.window {
                Self::emit_pending(&cfg, stats, s, &mut out);
            }
            if !s.missing_reported && s.deadline_ns != NO_DEADLINE && now_ns > s.deadline_ns {
                Self::emit_pending(&cfg, stats, s, &mut out);
                s.missing_reported = true;
                let flags = MISSING | Self::cold_bits(&cfg, s, now_ns);
                let rec = Record {
                    kind: RecordKind::Missing,
                    series: s.id,
                    first_ns: s.deadline_ns,
                    last_ns: s.deadline_ns,
                    value: f64::NAN,
                    count: 1,
                    sum: 0.0,
                    min: f64::NAN,
                    max: f64::NAN,
                    verdict: Verdict {
                        confidence: confidence(flags),
                        action: Action::Annotate,
                        flags,
                        suppressed: 0,
                        lag_ms: 0,
                        format_version: FORMAT_VERSION,
                        rung: s.rung,
                        threshold_version: cfg.threshold_version,
                    },
                };
                Self::emit_record(stats, rec, &mut out);
            }
        }
    }

    /// Emit every open aggregate, in series insertion order.
    pub fn flush<F: FnMut(&Record)>(&mut self, mut out: F) {
        let cfg = self.cfg;
        let stats = &mut self.stats;
        for s in self.series.iter_mut() {
            Self::emit_pending(&cfg, stats, s, &mut out);
        }
    }
}

#[cfg(test)]
mod tests;

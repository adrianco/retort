//! Plausibility hot path (reference implementation).
//!
//! Judges each sample from local state: seven stream checks, a four-rung spike
//! ladder, and a 16-byte verdict. No dependencies, no allocation per sample.
//! The behaviour is written down in `SPEC.md` at the repository root; the Go
//! port in `go/core` must produce identical records.

#![forbid(unsafe_code)]

mod verdict;

pub use verdict::{Verdict, FORMAT_VERSION};

/// Flag bits (SPEC.md section 2).
pub mod flags {
    pub const MISSING: u16 = 1 << 0;
    pub const ZEROED: u16 = 1 << 1;
    pub const OVERFLOW: u16 = 1 << 2;
    pub const CORRUPTED: u16 = 1 << 3;
    pub const OUT_OF_ORDER: u16 = 1 << 4;
    pub const TOO_RAPID: u16 = 1 << 5;
    pub const TOO_INFREQUENT: u16 = 1 << 6;
    pub const DELAYED: u16 = 1 << 7;
    pub const COORDINATION: u16 = 1 << 8;
    pub const DEGRADATION: u16 = 1 << 9;
    pub const UNCHECKED: u16 = 1 << 10;
    pub const SUMMARISED: u16 = 1 << 11;
    /// Hazard bits 0..=9, the ones a scorer counts as hazards.
    pub const HAZARD_MASK: u16 = 0x03ff;
}

/// Action codes (SPEC.md section 1).
pub mod action {
    pub const PASS: u8 = 0;
    pub const ANNOTATE: u8 = 1;
    pub const DEDUP: u8 = 2;
    pub const SUMMARISE: u8 = 3;
    pub const SAMPLE: u8 = 4;
}

/// Whether a series is a gauge or a monotonic counter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Gauge,
    Counter,
}

/// Per-series specification (SPEC.md section 6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeriesSpec {
    pub kind: Kind,
    pub min: f64,
    pub max: f64,
    pub non_negative: bool,
    pub max_step: f64,
    pub expected_interval_ns: i64,
    pub max_lag_ns: i64,
    /// Hazards 2, 4 (cross-signal), 9 and 10 are decided by the cold path for
    /// this series. Without a valid threshold table, its records are UNCHECKED.
    pub cold: bool,
}

impl Default for SeriesSpec {
    fn default() -> Self {
        SeriesSpec {
            kind: Kind::Gauge,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            non_negative: false,
            max_step: 0.0,
            expected_interval_ns: 0,
            max_lag_ns: 0,
            cold: false,
        }
    }
}

/// A versioned, immutable threshold table published by the cold path
/// (SPEC.md section 13, ADR 8). Installed atomically with `Filter::install_table`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThresholdTable {
    pub version: u16,
    /// The table may be used for samples arriving at or before this time.
    pub valid_until_ns: i64,
    /// Cold-path hazard flags per series, OR-ed into that series' records.
    pub cold_flags: Vec<(u64, u16)>,
}

/// Global configuration (SPEC.md section 7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub max_series: usize,
    pub window_ns: i64,
    pub budget: u64,
    pub global_budget: u64,
    pub sample_keep: u64,
    pub gap_mult: i64,
    pub threshold_version: u16,
    pub default_spec: SeriesSpec,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            max_series: 100_000,
            window_ns: 1_000_000_000,
            budget: 100,
            global_budget: 1_000_000,
            sample_keep: 4,
            gap_mult: 3,
            threshold_version: 1,
            default_spec: SeriesSpec::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigError {
    MaxSeries,
    Window,
    Budget,
    GlobalBudget,
    SampleKeep,
    GapMult,
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let msg = match self {
            ConfigError::MaxSeries => "max_series must be at least 1",
            ConfigError::Window => "window_ns must be positive",
            ConfigError::Budget => "budget must be at least 1",
            ConfigError::GlobalBudget => "global_budget must be at least 1",
            ConfigError::SampleKeep => "sample_keep must be at least 1",
            ConfigError::GapMult => "gap_mult must be at least 1",
        };
        f.write_str(msg)
    }
}

impl std::error::Error for ConfigError {}

/// One observed sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub series: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub seq: Option<u64>,
    pub value: f64,
}

/// An output record: a sample, a run or summary of samples, or a missing marker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record {
    pub series: u64,
    pub time_ns: i64,
    pub end_ns: i64,
    pub value: f64,
    pub count: u64,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub verdict: Verdict,
}

/// Aggregate of the samples a pending record stands for.
#[derive(Clone, Copy, Debug)]
struct Agg {
    count: u64,
    sum: f64,
    min: f64,
    max: f64,
    last: f64,
    first_ns: i64,
    last_ns: i64,
    max_lag_ns: i64,
    flags: u16,
    /// 1 for dedup runs, 3 for dropped samples and summaries (rung at creation).
    rung: u8,
    /// Dedup run or summary: used to decide when a run must flush.
    mode: u8,
}

impl Agg {
    fn new(value: f64, arrival: i64, lag: i64, flags: u16, rung: u8, mode: u8) -> Agg {
        let mut a = Agg {
            count: 0,
            sum: 0.0,
            min: f64::INFINITY,
            max: f64::NEG_INFINITY,
            last: value,
            first_ns: arrival,
            last_ns: arrival,
            max_lag_ns: lag,
            flags,
            rung,
            mode,
        };
        a.add(value, arrival, lag, flags);
        a
    }

    fn add(&mut self, value: f64, arrival: i64, lag: i64, flags: u16) {
        self.count = self.count.saturating_add(1);
        if value.is_finite() {
            self.sum += value;
            if value < self.min {
                self.min = value;
            }
            if value > self.max {
                self.max = value;
            }
        }
        self.last = value;
        self.last_ns = arrival;
        if lag > self.max_lag_ns {
            self.max_lag_ns = lag;
        }
        self.flags |= flags;
    }
}

#[derive(Clone, Copy, Debug)]
struct State {
    has_last: bool,
    last_event_ns: i64,
    has_seq: bool,
    last_seq: u64,
    has_value: bool,
    last_value: f64,
    reported_missing: bool,

    window_init: bool,
    window_start: i64,
    window_count: u64,
    rung: u8,
    sample_ctr: u64,

    has_run: bool,
    run: Agg,
    has_dropped: bool,
    dropped: Agg,
}

impl State {
    const EMPTY: State = State {
        has_last: false,
        last_event_ns: 0,
        has_seq: false,
        last_seq: 0,
        has_value: false,
        last_value: 0.0,
        reported_missing: false,
        window_init: false,
        window_start: 0,
        window_count: 0,
        rung: 0,
        sample_ctr: 0,
        has_run: false,
        run: Agg {
            count: 0,
            sum: 0.0,
            min: 0.0,
            max: 0.0,
            last: 0.0,
            first_ns: 0,
            last_ns: 0,
            max_lag_ns: 0,
            flags: 0,
            rung: 0,
            mode: 0,
        },
        has_dropped: false,
        dropped: Agg {
            count: 0,
            sum: 0.0,
            min: 0.0,
            max: 0.0,
            last: 0.0,
            first_ns: 0,
            last_ns: 0,
            max_lag_ns: 0,
            flags: 0,
            rung: 0,
            mode: 0,
        },
    };
}

#[derive(Clone, Copy, Debug)]
struct Slot {
    used: bool,
    key: u64,
    spec: SeriesSpec,
    /// Cold-path flags from the installed threshold table.
    cold_flags: u16,
    st: State,
}

const EMPTY_SLOT: Slot = Slot {
    used: false,
    key: 0,
    spec: SeriesSpec {
        kind: Kind::Gauge,
        min: f64::NEG_INFINITY,
        max: f64::INFINITY,
        non_negative: false,
        max_step: 0.0,
        expected_interval_ns: 0,
        max_lag_ns: 0,
        cold: false,
    },
    cold_flags: 0,
    st: State::EMPTY,
};

/// Flags the cold path may set (SPEC section 13).
pub const COLD_FLAGS: u16 = flags::ZEROED | flags::CORRUPTED | flags::COORDINATION | flags::DEGRADATION;

/// Confidence penalty per hazard flag (SPEC.md section 3), indexed by bit.
const PENALTY: [u8; 12] = [255, 200, 200, 255, 60, 40, 60, 80, 120, 120, 128, 0];

/// Compute the confidence of a set of flags (SPEC.md section 3).
pub fn confidence(flag_bits: u16) -> u8 {
    let mut c: u8 = 255;
    for (bit, penalty) in PENALTY.iter().enumerate() {
        if flag_bits & (1 << bit) != 0 {
            c = c.saturating_sub(*penalty);
        }
    }
    c
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Rung target for a window count (SPEC.md section 8, check 5).
fn rung_target(count: u64, budget: u64) -> u8 {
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

fn lag_ms(lag_ns: i64) -> u32 {
    let ms = lag_ns / 1_000_000;
    if ms <= 0 {
        0
    } else if ms > u32::MAX as i64 {
        u32::MAX
    } else {
        ms as u32
    }
}

/// The plausibility filter. Create one per process (or per shard).
pub struct Filter {
    cfg: Config,
    slots: Vec<Slot>,
    occupied: usize,
    global_started: bool,
    global_start: i64,
    global_count: u64,
    /// Samples that passed unchecked because the series table was full.
    pub unchecked_series: u64,
    /// Last tick-independent validity deadline of the installed table; `None`
    /// means no threshold table has been installed.
    cold_valid_until: Option<i64>,
}

impl Filter {
    pub fn new(cfg: Config) -> Result<Filter, ConfigError> {
        if cfg.max_series < 1 {
            return Err(ConfigError::MaxSeries);
        }
        if cfg.window_ns <= 0 {
            return Err(ConfigError::Window);
        }
        if cfg.budget < 1 {
            return Err(ConfigError::Budget);
        }
        if cfg.global_budget < 1 {
            return Err(ConfigError::GlobalBudget);
        }
        if cfg.sample_keep < 1 {
            return Err(ConfigError::SampleKeep);
        }
        if cfg.gap_mult < 1 {
            return Err(ConfigError::GapMult);
        }
        Ok(Filter {
            cfg,
            slots: vec![EMPTY_SLOT; cfg.max_series],
            occupied: 0,
            global_started: false,
            global_start: 0,
            global_count: 0,
            unchecked_series: 0,
            cold_valid_until: None,
        })
    }

    /// Install a threshold table. The table replaces any previous one as a
    /// whole: cold flags of series not named in it are cleared, and records
    /// are stamped with `table.version` from the next sample on (SPEC section 13).
    pub fn install_table(&mut self, table: &ThresholdTable) {
        for slot in self.slots.iter_mut() {
            slot.cold_flags = 0;
        }
        for &(series, bits) in &table.cold_flags {
            if let Some(idx) = self.lookup(series) {
                self.slots[idx].cold_flags = bits & COLD_FLAGS;
            }
        }
        self.cfg.threshold_version = table.version;
        self.cold_valid_until = Some(table.valid_until_ns);
    }

    /// Remove the installed table: cold series are UNCHECKED until one is installed.
    pub fn clear_table(&mut self) {
        for slot in self.slots.iter_mut() {
            slot.cold_flags = 0;
        }
        self.cold_valid_until = None;
    }

    /// Whether a cold result is valid for a sample arriving at `now_ns`.
    pub fn cold_valid_at(&self, now_ns: i64) -> bool {
        matches!(self.cold_valid_until, Some(v) if now_ns <= v)
    }

    fn lookup(&self, key: u64) -> Option<usize> {
        let cap = self.slots.len();
        let start = (splitmix64(key) % cap as u64) as usize;
        for i in 0..cap {
            let idx = (start + i) % cap;
            if !self.slots[idx].used {
                return None;
            }
            if self.slots[idx].key == key {
                return Some(idx);
            }
        }
        None
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// Number of series currently in the table.
    pub fn series_count(&self) -> usize {
        self.occupied
    }

    /// Register a series with its specification before its first sample.
    /// Returns false if the table is full (the series will pass unchecked).
    pub fn register(&mut self, series: u64, spec: SeriesSpec) -> bool {
        match self.find_or_insert(series) {
            Some(idx) => {
                self.slots[idx].spec = spec;
                true
            }
            None => false,
        }
    }

    fn find_or_insert(&mut self, key: u64) -> Option<usize> {
        let cap = self.slots.len();
        let start = (splitmix64(key) % cap as u64) as usize;
        for i in 0..cap {
            let idx = (start + i) % cap;
            if !self.slots[idx].used {
                if self.occupied >= cap {
                    return None;
                }
                self.slots[idx] = Slot {
                    used: true,
                    key,
                    spec: self.cfg.default_spec,
                    cold_flags: 0,
                    st: State::EMPTY,
                };
                self.occupied += 1;
                return Some(idx);
            }
            if self.slots[idx].key == key {
                return Some(idx);
            }
        }
        None
    }

    /// Judge one sample, emitting zero or more records through `emit`.
    pub fn observe(&mut self, s: &Sample, emit: &mut dyn FnMut(Record)) {
        let idx = match self.find_or_insert(s.series) {
            Some(i) => i,
            None => {
                self.unchecked_series = self.unchecked_series.saturating_add(1);
                let lag = 0;
                let agg = Agg::new(s.value, s.arrival_ns, lag, flags::UNCHECKED, 0, 0);
                emit(make_record(
                    self.cfg.threshold_version,
                    s.series,
                    &agg,
                    action::PASS,
                    0,
                ));
                return;
            }
        };
        let window = self.cfg.window_ns;
        let budget = self.cfg.budget;
        let arrival = s.arrival_ns;

        // Global window roll and count.
        if !self.global_started {
            self.global_started = true;
            self.global_start = arrival;
        } else if arrival >= self.global_start.saturating_add(window) {
            let k = (arrival - self.global_start) / window;
            self.global_start += k * window;
            self.global_count = 0;
        }
        self.global_count = self.global_count.saturating_add(1);
        let global_exceeded = self.global_count > self.cfg.global_budget;

        let spec = self.slots[idx].spec;
        let gap_mult = self.cfg.gap_mult;
        let sample_keep = self.cfg.sample_keep;

        // Series window roll.
        {
            let st = &mut self.slots[idx].st;
            if !st.window_init {
                st.window_init = true;
                st.window_start = arrival;
            }
        }
        if arrival >= self.slots[idx].st.window_start.saturating_add(window) {
            self.roll(idx, arrival, emit);
        }

        // Checks (SPEC section 8).
        let (check_flags, lag) = check(&spec, &mut self.slots[idx].st, s, gap_mult);
        let mut fl = check_flags;
        // Cold-path hazards (SPEC section 13): flags from the installed table,
        // or UNCHECKED when no valid table covers this sample.
        if spec.cold {
            if self.cold_valid_at(arrival) {
                fl |= self.slots[idx].cold_flags;
            } else {
                fl |= flags::UNCHECKED;
            }
        }

        let st = &mut self.slots[idx].st;
        st.window_count = st.window_count.saturating_add(1);
        let target = rung_target(st.window_count, budget);
        if target > st.rung {
            st.rung = target;
        }
        if st.rung > 0 || global_exceeded {
            fl |= flags::TOO_RAPID;
        }
        let rung = st.rung;

        match rung {
            0 => {
                let agg = Agg::new(s.value, arrival, lag, fl, 0, 0);
                emit(make_record(
                    self.cfg.threshold_version,
                    s.series,
                    &agg,
                    action::PASS,
                    0,
                ));
            }
            1 | 2 => {
                let mode = rung;
                let needs_flush = st.has_run
                    && (st.run.mode != mode
                        || (mode == 1 && st.run.last.to_bits() != s.value.to_bits()));
                if needs_flush {
                    let run = st.run;
                    st.has_run = false;
                    emit(make_record(
                        self.cfg.threshold_version,
                        s.series,
                        &run,
                        run_action(run.mode),
                        run.rung,
                    ));
                }
                let st = &mut self.slots[idx].st;
                if st.has_run {
                    st.run.add(s.value, arrival, lag, fl);
                } else {
                    st.run = Agg::new(s.value, arrival, lag, fl, rung, mode);
                    st.has_run = true;
                }
            }
            _ => {
                st.sample_ctr = st.sample_ctr.saturating_add(1);
                let kept = (st.sample_ctr - 1).is_multiple_of(sample_keep);
                if kept {
                    let mut agg = Agg::new(s.value, arrival, lag, fl, 3, 3);
                    if st.has_dropped {
                        let d = st.dropped;
                        agg.count = agg.count.saturating_add(d.count);
                        agg.sum += d.sum;
                        if d.min < agg.min {
                            agg.min = d.min;
                        }
                        if d.max > agg.max {
                            agg.max = d.max;
                        }
                        if d.max_lag_ns > agg.max_lag_ns {
                            agg.max_lag_ns = d.max_lag_ns;
                        }
                        agg.flags |= d.flags;
                        agg.first_ns = d.first_ns.min(agg.first_ns);
                        st.has_dropped = false;
                    }
                    emit(make_record(
                        self.cfg.threshold_version,
                        s.series,
                        &agg,
                        action::SAMPLE,
                        3,
                    ));
                } else if st.has_dropped {
                    st.dropped.add(s.value, arrival, lag, fl);
                } else {
                    st.dropped = Agg::new(s.value, arrival, lag, fl, 3, 3);
                    st.has_dropped = true;
                }
            }
        }
    }

    /// Advance time without a sample: emits MISSING records and rolls windows.
    /// Visits series in slot order, so the output is deterministic.
    pub fn tick(&mut self, now_ns: i64, emit: &mut dyn FnMut(Record)) {
        let gap_mult = self.cfg.gap_mult;
        let window = self.cfg.window_ns;
        for idx in 0..self.slots.len() {
            if !self.slots[idx].used {
                continue;
            }
            let spec = self.slots[idx].spec;
            let st = self.slots[idx].st;
            if spec.expected_interval_ns > 0 && st.has_last && !st.reported_missing {
                let deadline = st
                    .last_event_ns
                    .saturating_add(gap_mult.saturating_mul(spec.expected_interval_ns));
                if now_ns > deadline {
                    let value = if st.has_value { st.last_value } else { 0.0 };
                    let agg = Agg::new(value, deadline, 0, flags::MISSING, st.rung, 0);
                    let key = self.slots[idx].key;
                    self.slots[idx].st.reported_missing = true;
                    emit(make_record(
                        self.cfg.threshold_version,
                        key,
                        &agg,
                        action::ANNOTATE,
                        st.rung,
                    ));
                }
            }
            let st = self.slots[idx].st;
            if st.window_init && now_ns >= st.window_start.saturating_add(window) {
                self.roll(idx, now_ns, emit);
            }
        }
    }

    /// Flush all pending state (end of stream). Pending runs and dropped
    /// samples become records, so every accepted sample is accounted for.
    pub fn drain(&mut self, emit: &mut dyn FnMut(Record)) {
        for idx in 0..self.slots.len() {
            if self.slots[idx].used {
                self.flush_pending(idx, emit);
            }
        }
    }

    /// Samples accepted but not yet emitted (pending in runs or dropped).
    pub fn pending_samples(&self) -> u64 {
        self.slots
            .iter()
            .filter(|s| s.used)
            .map(|s| {
                let mut n = 0;
                if s.st.has_run {
                    n += s.st.run.count;
                }
                if s.st.has_dropped {
                    n += s.st.dropped.count;
                }
                n
            })
            .sum()
    }

    fn flush_pending(&mut self, idx: usize, emit: &mut dyn FnMut(Record)) {
        let key = self.slots[idx].key;
        let st = self.slots[idx].st;
        if st.has_run {
            emit(make_record(
                self.cfg.threshold_version,
                key,
                &st.run,
                run_action(st.run.mode),
                st.run.rung,
            ));
        }
        if st.has_dropped {
            emit(make_record(
                self.cfg.threshold_version,
                key,
                &st.dropped,
                action::SAMPLE,
                3,
            ));
        }
        let st = &mut self.slots[idx].st;
        st.has_run = false;
        st.has_dropped = false;
    }

    fn roll(&mut self, idx: usize, now_ns: i64, emit: &mut dyn FnMut(Record)) {
        self.flush_pending(idx, emit);
        let window = self.cfg.window_ns;
        let st = &mut self.slots[idx].st;
        let k = (now_ns - st.window_start) / window;
        st.window_start += k * window;
        st.window_count = 0;
        st.rung = st.rung.saturating_sub(1);
    }
}

fn make_record(threshold_version: u16, series: u64, a: &Agg, action: u8, rung: u8) -> Record {
    let mut fl = a.flags;
    if action == action::DEDUP || action == action::SUMMARISE {
        fl |= flags::SUMMARISED;
    }
    let suppressed = (a.count.saturating_sub(1)).min(u32::MAX as u64) as u32;
    Record {
        series,
        time_ns: a.first_ns,
        end_ns: a.last_ns,
        value: a.last,
        count: a.count,
        sum: a.sum,
        min: a.min,
        max: a.max,
        verdict: Verdict {
            confidence: confidence(fl),
            action,
            flags: fl,
            suppressed,
            lag_ms: lag_ms(a.max_lag_ns),
            format_version: FORMAT_VERSION,
            rung,
            threshold_version,
        },
    }
}

fn run_action(mode: u8) -> u8 {
    if mode == 1 {
        action::DEDUP
    } else {
        action::SUMMARISE
    }
}

/// Checks 1 to 4 and the state update of SPEC section 8. Returns the flags and
/// the lag of the sample.
fn check(spec: &SeriesSpec, st: &mut State, s: &Sample, gap_mult: i64) -> (u16, i64) {
    let mut fl: u16 = 0;
    let event = s.event_ns;
    let arrival = s.arrival_ns;
    let lag = if arrival > event { arrival - event } else { 0 };
    st.reported_missing = false;

    // 1. Time order and delay.
    if event > arrival {
        fl |= flags::CORRUPTED;
    }
    if spec.max_lag_ns > 0 && lag > spec.max_lag_ns {
        fl |= flags::DELAYED;
    }

    // 2. Out of order.
    let ooo = (s.seq.is_some() && st.has_seq && s.seq.unwrap() <= st.last_seq)
        || (st.has_last && event < st.last_event_ns);
    if ooo {
        fl |= flags::OUT_OF_ORDER;
    }

    // 3. Infrequent (in-order samples only).
    if !ooo && st.has_last && spec.expected_interval_ns > 0 {
        let gap = event.saturating_sub(st.last_event_ns);
        if gap > gap_mult.saturating_mul(spec.expected_interval_ns) {
            fl |= flags::TOO_INFREQUENT;
        }
    }

    // 4. Value bounds and steps.
    let v = s.value;
    if !v.is_finite() {
        fl |= flags::CORRUPTED;
    } else {
        if v < spec.min || v > spec.max || (spec.non_negative && v < 0.0) {
            fl |= flags::OVERFLOW;
        }
        if !ooo && st.has_value {
            if spec.kind == Kind::Counter && v < st.last_value {
                fl |= flags::OVERFLOW;
            }
            if spec.max_step > 0.0 && (v - st.last_value).abs() > spec.max_step {
                fl |= flags::CORRUPTED;
            }
        }
    }

    // 6. State update.
    if !ooo && v.is_finite() {
        st.has_value = true;
        st.last_value = v;
    }
    if !st.has_last || event > st.last_event_ns {
        st.last_event_ns = event;
    }
    st.has_last = true;
    if let Some(seq) = s.seq {
        if !st.has_seq || seq > st.last_seq {
            st.last_seq = seq;
        }
        st.has_seq = true;
    }
    (fl, lag)
}

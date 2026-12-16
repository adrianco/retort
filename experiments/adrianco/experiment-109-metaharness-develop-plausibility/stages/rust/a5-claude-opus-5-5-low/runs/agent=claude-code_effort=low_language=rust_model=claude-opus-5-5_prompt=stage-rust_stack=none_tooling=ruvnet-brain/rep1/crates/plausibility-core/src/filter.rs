//! The hot path state machine: `observe`, `tick`, `flush` (SPEC.md sections 3 to 6).
//!
//! All memory is allocated in `Filter::new`. `observe`, `tick` and `flush` never allocate.

use crate::sketch::Sketch;
use crate::table::{ColdMode, Kind, SeriesConfig, ThresholdTable};
use crate::verdict::{confidence, flags, Action, Rung, Verdict, FORMAT_VERSION};

/// One input sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub series: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    /// Source sequence number, if the source provides one.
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
    pub fn name(self) -> &'static str {
        match self {
            RecordKind::Sample => "sample",
            RecordKind::Run => "run",
            RecordKind::Summary => "summary",
            RecordKind::Missing => "missing",
        }
    }
    pub fn from_name(s: &str) -> Option<RecordKind> {
        Some(match s {
            "sample" => RecordKind::Sample,
            "run" => RecordKind::Run,
            "summary" => RecordKind::Summary,
            "missing" => RecordKind::Missing,
            _ => return None,
        })
    }
}

/// One output record: a verdict plus the values it stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record {
    pub kind: RecordKind,
    pub series: u64,
    /// Arrival time of the first / last sample covered; the deadline for `missing`.
    pub t_first_ns: i64,
    pub t_last_ns: i64,
    /// Event time of the last sample covered; for `missing`, of the last sample seen.
    pub event_ns: i64,
    /// The sample value (sample, run), the last value (summary), NaN (missing).
    pub value: f64,
    /// Number of values aggregated in `sum`/`min`/`max`/`sketch` (0 for missing).
    pub count: u32,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub sketch: Sketch,
    pub verdict: Verdict,
}

/// Something that receives output records.
pub trait Sink {
    fn emit(&mut self, r: &Record);
}

impl<F: FnMut(&Record)> Sink for F {
    #[inline]
    fn emit(&mut self, r: &Record) {
        self(r)
    }
}

/// Counters the filter keeps about itself (ADR 7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub samples: u64,
    pub records: u64,
    /// Samples of series refused because the table was at `max_series`.
    pub over_cap_samples: u64,
    pub missing_fired: u64,
    pub series: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pending {
    None,
    Run,
    Summary,
    Dropped,
}

#[derive(Clone, Copy, Debug)]
struct Agg {
    count: u32,
    sum: f64,
    min: f64,
    max: f64,
    last: f64,
    t_first: i64,
    t_last: i64,
    event_last: i64,
    flags: u16,
    lag_ms: u32,
    rung: Rung,
    sketch: Sketch,
}

impl Agg {
    const EMPTY: Agg = Agg {
        count: 0,
        sum: 0.0,
        min: f64::NAN,
        max: f64::NAN,
        last: f64::NAN,
        t_first: 0,
        t_last: 0,
        event_last: 0,
        flags: 0,
        lag_ms: 0,
        rung: Rung::Pass,
        sketch: Sketch { len: 0, keys: [0; 16], counts: [0; 16] },
    };

    #[inline]
    fn start(&mut self, s: &Sample, f: u16, lag_ms: u32, rung: Rung) {
        *self = Agg::EMPTY;
        self.count = 1;
        self.sum = s.value;
        self.min = s.value;
        self.max = s.value;
        self.last = s.value;
        self.t_first = s.arrival_ns;
        self.t_last = s.arrival_ns;
        self.event_last = s.event_ns;
        self.flags = f;
        self.lag_ms = lag_ms;
        self.rung = rung;
        self.sketch.add(s.value);
    }

    #[inline]
    fn add(&mut self, s: &Sample, f: u16, lag_ms: u32) {
        let v = s.value;
        self.count = self.count.saturating_add(1);
        self.sum += v;
        // min/max ignore NaN; NaN only if every value was NaN.
        if !v.is_nan() {
            if self.min.is_nan() || v < self.min {
                self.min = v;
            }
            if self.max.is_nan() || v > self.max {
                self.max = v;
            }
        }
        self.last = v;
        self.t_last = s.arrival_ns;
        self.event_last = s.event_ns;
        self.flags |= f;
        if lag_ms > self.lag_ms {
            self.lag_ms = lag_ms;
        }
        self.sketch.add(v);
    }
}

#[derive(Clone, Copy, Debug)]
struct SeriesState {
    id: u64,
    cfg: SeriesConfig,
    budget: u32,
    has_last: bool,
    last_event_ns: i64,
    has_seq: bool,
    last_seq: u64,
    has_value: bool,
    last_value: f64,
    deadline_ns: i64,
    armed: bool,
    wslot: u32,
    wprev: u32,
    wnext: u32,
    window_init: bool,
    window: i64,
    window_count: u32,
    rung: Rung,
    sample_ctr: u32,
    pending: Pending,
    agg: Agg,
}

const NONE: u32 = u32::MAX;
const WHEEL_SLOTS: usize = 1024;
const WHEEL_RES_NS: i64 = 100_000_000;

impl SeriesState {
    fn new(id: u64, cfg: SeriesConfig, budget: u32) -> SeriesState {
        SeriesState {
            id,
            cfg,
            budget,
            has_last: false,
            last_event_ns: 0,
            has_seq: false,
            last_seq: 0,
            has_value: false,
            last_value: 0.0,
            deadline_ns: 0,
            armed: false,
            wslot: NONE,
            wprev: NONE,
            wnext: NONE,
            window_init: false,
            window: 0,
            window_count: 0,
            rung: Rung::Pass,
            sample_ctr: 0,
            pending: Pending::None,
            agg: Agg::EMPTY,
        }
    }
}

/// The plausibility hot path.
pub struct Filter {
    table: ThresholdTable,
    max_series: usize,
    index: Vec<u32>, // open addressing, power-of-two size; NONE = empty
    mask: usize,
    states: Vec<SeriesState>,
    wheel: Vec<u32>, // head per slot
    wheel_cursor: i64,
    wheel_started: bool,
    scratch: Vec<u32>,
    global_window: i64,
    global_init: bool,
    global_count: u32,
    stats: Stats,
}

#[inline]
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

#[inline]
fn hash(id: u64) -> u64 {
    // Fibonacci hashing; only affects placement, never output.
    let x = id ^ (id >> 33);
    x.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

fn target_rung(count: u32, budget: u32) -> Rung {
    let b = budget as u64;
    let c = count as u64;
    if c <= b {
        Rung::Pass
    } else if c <= 4 * b {
        Rung::Dedup
    } else if c <= 16 * b {
        Rung::Summarise
    } else {
        Rung::Sample
    }
}

impl Filter {
    /// Create a filter holding at most `max_series` series. All memory is allocated here.
    pub fn new(table: ThresholdTable, max_series: usize) -> Filter {
        let max_series = max_series.min(u32::MAX as usize - 1);
        let size = (max_series.max(1) * 2).next_power_of_two();
        Filter {
            table,
            max_series,
            index: vec![NONE; size],
            mask: size - 1,
            states: Vec::with_capacity(max_series),
            wheel: vec![NONE; WHEEL_SLOTS],
            wheel_cursor: 0,
            wheel_started: false,
            scratch: Vec::with_capacity(max_series),
            global_window: 0,
            global_init: false,
            global_count: 0,
            stats: Stats::default(),
        }
    }

    pub fn table(&self) -> &ThresholdTable {
        &self.table
    }

    /// Replace the threshold table. Effective budgets are recomputed for every series.
    pub fn set_table(&mut self, table: ThresholdTable) {
        self.table = table;
        for s in self.states.iter_mut() {
            s.budget = table.budget(&s.cfg);
        }
    }

    pub fn stats(&self) -> Stats {
        let mut s = self.stats;
        s.series = self.states.len() as u32;
        s
    }

    fn find(&self, id: u64) -> Option<usize> {
        let mut i = (hash(id) as usize) & self.mask;
        loop {
            let e = self.index[i];
            if e == NONE {
                return None;
            }
            if self.states[e as usize].id == id {
                return Some(e as usize);
            }
            i = (i + 1) & self.mask;
        }
    }

    fn find_or_insert(&mut self, id: u64, cfg: Option<SeriesConfig>) -> Option<usize> {
        let mut i = (hash(id) as usize) & self.mask;
        loop {
            let e = self.index[i];
            if e == NONE {
                break;
            }
            if self.states[e as usize].id == id {
                return Some(e as usize);
            }
            i = (i + 1) & self.mask;
        }
        if self.states.len() >= self.max_series {
            return None;
        }
        let cfg = cfg.unwrap_or(self.table.default_series);
        let idx = self.states.len();
        self.states.push(SeriesState::new(id, cfg, self.table.budget(&cfg)));
        self.index[i] = idx as u32;
        Some(idx)
    }

    /// Declare a series and its thresholds. Returns false if the table is full.
    pub fn register(&mut self, id: u64, cfg: SeriesConfig) -> bool {
        match self.find_or_insert(id, Some(cfg)) {
            Some(i) => {
                self.states[i].cfg = cfg;
                self.states[i].budget = self.table.budget(&cfg);
                true
            }
            None => false,
        }
    }

    #[inline]
    fn cold_flags(&self, t: i64) -> u16 {
        match self.table.cold_mode {
            ColdMode::Disabled => 0,
            ColdMode::Required => {
                if t > self.table.cold_valid_until_ns {
                    flags::UNCHECKED
                } else {
                    0
                }
            }
        }
    }

    #[inline]
    fn verdict(&self, f: u16, action: Action, suppressed: u32, lag_ms: u32, rung: Rung) -> Verdict {
        Verdict {
            confidence: confidence(f, &self.table.penalties),
            action,
            flags: f,
            suppressed,
            lag_ms,
            format_version: FORMAT_VERSION,
            rung,
            threshold_version: self.table.version,
        }
    }

    // ---- timer wheel -------------------------------------------------------------------

    #[inline]
    fn wheel_unlink(&mut self, i: usize) {
        let (slot, prev, next) = {
            let s = &self.states[i];
            (s.wslot, s.wprev, s.wnext)
        };
        if slot == NONE {
            return;
        }
        if prev == NONE {
            self.wheel[slot as usize] = next;
        } else {
            self.states[prev as usize].wnext = next;
        }
        if next != NONE {
            self.states[next as usize].wprev = prev;
        }
        let s = &mut self.states[i];
        s.wslot = NONE;
        s.wprev = NONE;
        s.wnext = NONE;
    }

    #[inline]
    fn wheel_arm(&mut self, i: usize, deadline: i64) {
        let abs = (deadline.div_euclid(WHEEL_RES_NS)).max(self.wheel_cursor);
        let slot = abs.rem_euclid(WHEEL_SLOTS as i64) as u32;
        self.states[i].deadline_ns = deadline;
        self.states[i].armed = true;
        if self.states[i].wslot == slot {
            return;
        }
        self.wheel_unlink(i);
        let head = self.wheel[slot as usize];
        if head != NONE {
            self.states[head as usize].wprev = i as u32;
        }
        let s = &mut self.states[i];
        s.wslot = slot;
        s.wprev = NONE;
        s.wnext = head;
        self.wheel[slot as usize] = i as u32;
    }

    // ---- aggregates --------------------------------------------------------------------

    /// Close the series' pending aggregate, if any, emitting its record.
    fn close_pending<S: Sink + ?Sized>(&mut self, i: usize, out: &mut S) {
        let st = &mut self.states[i];
        let pend = st.pending;
        if pend == Pending::None {
            return;
        }
        st.pending = Pending::None;
        let a = st.agg;
        let id = st.id;
        let (kind, action) = match pend {
            Pending::Run => (RecordKind::Run, Action::Dedup),
            Pending::Summary => (RecordKind::Summary, Action::Summarise),
            _ => (RecordKind::Summary, Action::Sample),
        };
        let mut f = a.flags;
        if a.count > 1 {
            f |= flags::SUMMARISED;
        }
        let r = Record {
            kind,
            series: id,
            t_first_ns: a.t_first,
            t_last_ns: a.t_last,
            event_ns: a.event_last,
            value: a.last,
            count: a.count,
            sum: a.sum,
            min: a.min,
            max: a.max,
            sketch: a.sketch,
            verdict: self.verdict(f, action, a.count - 1, a.lag_ms, a.rung),
        };
        self.stats.records += 1;
        out.emit(&r);
    }

    // ---- the three entry points --------------------------------------------------------

    /// Judge one sample. Emits zero or more records (SPEC.md section 5).
    pub fn observe<S: Sink + ?Sized>(&mut self, s: &Sample, out: &mut S) {
        self.stats.samples += 1;
        let t = &self.table;
        let window_ns = if t.window_ns > 0 { t.window_ns } else { 1 };

        // 1. global window
        let gw = s.arrival_ns.div_euclid(window_ns);
        if !self.global_init || gw > self.global_window {
            self.global_init = true;
            self.global_window = gw;
            self.global_count = 0;
        }
        self.global_count = self.global_count.saturating_add(1);
        let global_rapid = self.global_count > self.table.global_budget;

        let lag_ns = s.arrival_ns.saturating_sub(s.event_ns);
        let lag_ms = lag_ms_of(lag_ns);
        let cold = self.cold_flags(s.arrival_ns);

        // 2. series lookup; fail open beyond the cap
        let Some(i) = self.find_or_insert(s.series, None) else {
            self.stats.over_cap_samples += 1;
            self.stats.records += 1;
            let f = flags::UNCHECKED | cold;
            let r = Record {
                kind: RecordKind::Sample,
                series: s.series,
                t_first_ns: s.arrival_ns,
                t_last_ns: s.arrival_ns,
                event_ns: s.event_ns,
                value: s.value,
                count: 1,
                sum: s.value,
                min: s.value,
                max: s.value,
                sketch: Sketch::default(),
                verdict: self.verdict(f, Action::Annotate, 0, lag_ms, Rung::Pass),
            };
            out.emit(&r);
            return;
        };

        let table = self.table;
        let st = &self.states[i];
        let cfg = st.cfg;
        let mut f: u16 = cold;

        // 3a. lag (hazard 8) and clock skew
        if lag_ns > cfg.max_lag_ns {
            f |= flags::DELAYED;
        }
        if lag_ns < cfg.max_skew_ns.saturating_neg() {
            f |= flags::CORRUPTED;
        }

        // 3b. order (hazard 5)
        let mut ooo = false;
        if let Some(q) = s.seq {
            if st.has_seq && q <= st.last_seq {
                ooo = true;
            }
        }
        if st.has_last && s.event_ns < st.last_event_ns {
            ooo = true;
        }
        if ooo {
            f |= flags::OUT_OF_ORDER;
        }

        // 3c. value (hazards 3 and 4)
        let v = s.value;
        let mut value_ok = false;
        if v.is_nan() {
            f |= flags::CORRUPTED;
        } else if v.is_infinite() {
            f |= flags::OVERFLOW;
        } else if cfg.kind == Kind::Counter && v < 0.0 {
            f |= flags::OVERFLOW; // sign flip of a counter
        } else if v < cfg.min || v > cfg.max {
            f |= flags::CORRUPTED;
        } else {
            value_ok = true;
            match cfg.kind {
                Kind::Counter => {
                    if st.has_value && !ooo && v < st.last_value {
                        f |= flags::OVERFLOW;
                    }
                }
                Kind::Gauge => {
                    if st.has_value && !ooo && (v - st.last_value).abs() > cfg.max_step {
                        f |= flags::CORRUPTED;
                    }
                }
            }
        }

        // 3d. interval (hazard 7)
        if st.has_last && !ooo {
            let gap = s.event_ns.saturating_sub(st.last_event_ns);
            if gap > table.infrequent_factor.saturating_mul(cfg.expected_interval_ns) {
                f |= flags::INFREQUENT;
            }
        }

        // 3e. window and ladder (hazard 6, ADR 6)
        let w = s.arrival_ns.div_euclid(window_ns);
        let (init, cur_w) = (st.window_init, st.window);
        if !init || w > cur_w {
            self.close_pending(i, out);
            let st = &mut self.states[i];
            if init {
                let elapsed = w - cur_w;
                let down = if elapsed > 3 { 3 } else { elapsed as u8 };
                let r = (st.rung as u8).saturating_sub(down);
                if r != st.rung as u8 {
                    st.rung = Rung::from_u8(r).unwrap_or(Rung::Pass);
                    st.sample_ctr = 0;
                }
            }
            st.window_init = true;
            st.window = w;
            st.window_count = 0;
        }
        let st = &mut self.states[i];
        st.window_count = st.window_count.saturating_add(1);
        let tgt = target_rung(st.window_count, st.budget);
        if st.window_count > st.budget || global_rapid {
            f |= flags::TOO_RAPID;
        }
        if tgt > st.rung {
            self.close_pending(i, out);
            let st = &mut self.states[i];
            st.rung = tgt;
            st.sample_ctr = 0;
        }

        // 4. update order/value state
        let st = &mut self.states[i];
        if !ooo {
            st.has_last = true;
            st.last_event_ns = s.event_ns;
            if let Some(q) = s.seq {
                st.has_seq = true;
                st.last_seq = q;
            }
            if value_ok {
                st.has_value = true;
                st.last_value = v;
            }
        }
        let rung = st.rung;

        // 5. staleness deadline (hazard 1)
        let deadline = s
            .arrival_ns
            .saturating_add(table.missing_factor.saturating_mul(cfg.expected_interval_ns));
        if !self.wheel_started {
            self.wheel_started = true;
            self.wheel_cursor = s.arrival_ns.div_euclid(WHEEL_RES_NS);
        }
        self.wheel_arm(i, deadline);

        // 6. emit according to rung
        match rung {
            Rung::Pass => {
                let action = if f != 0 { Action::Annotate } else { Action::Pass };
                self.emit_sample(s, f, action, 0, lag_ms, rung, out);
            }
            Rung::Dedup => {
                let st = &mut self.states[i];
                if st.pending == Pending::Run && st.agg.last.to_bits() == v.to_bits() {
                    st.agg.add(s, f, lag_ms);
                } else {
                    self.close_pending(i, out);
                    let st = &mut self.states[i];
                    st.pending = Pending::Run;
                    st.agg.start(s, f, lag_ms, rung);
                }
            }
            Rung::Summarise => {
                let st = &mut self.states[i];
                if st.pending == Pending::Summary {
                    st.agg.add(s, f, lag_ms);
                } else {
                    st.pending = Pending::Summary;
                    st.agg.start(s, f, lag_ms, rung);
                }
            }
            Rung::Sample => {
                let keep = if table.sample_keep == 0 { 1 } else { table.sample_keep };
                let st = &mut self.states[i];
                let ctr = st.sample_ctr;
                st.sample_ctr = if ctr + 1 >= keep { 0 } else { ctr + 1 };
                if ctr == 0 {
                    let (mut ff, sup, lag) = if st.pending == Pending::Dropped {
                        st.pending = Pending::None;
                        (f | st.agg.flags, st.agg.count, st.agg.lag_ms.max(lag_ms))
                    } else {
                        (f, 0, lag_ms)
                    };
                    if sup > 0 {
                        ff |= flags::SUMMARISED;
                    }
                    self.emit_sample(s, ff, Action::Sample, sup, lag, rung, out);
                } else if st.pending == Pending::Dropped {
                    st.agg.add(s, f, lag_ms);
                } else {
                    st.pending = Pending::Dropped;
                    st.agg.start(s, f, lag_ms, rung);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn emit_sample<S: Sink + ?Sized>(
        &mut self,
        s: &Sample,
        f: u16,
        action: Action,
        suppressed: u32,
        lag_ms: u32,
        rung: Rung,
        out: &mut S,
    ) {
        let mut sk = Sketch::default();
        sk.add(s.value);
        let r = Record {
            kind: RecordKind::Sample,
            series: s.series,
            t_first_ns: s.arrival_ns,
            t_last_ns: s.arrival_ns,
            event_ns: s.event_ns,
            value: s.value,
            count: 1,
            sum: s.value,
            min: s.value,
            max: s.value,
            sketch: sk,
            verdict: self.verdict(f, action, suppressed, lag_ms, rung),
        };
        self.stats.records += 1;
        out.emit(&r);
    }

    /// Advance stream time to `now_ns`: every armed series whose deadline is `<= now_ns`
    /// closes its pending aggregate and emits one `missing` record, in ascending
    /// (deadline, series id) order. Time never goes backwards; earlier `now_ns` is ignored.
    pub fn tick<S: Sink + ?Sized>(&mut self, now_ns: i64, out: &mut S) {
        let target = now_ns.div_euclid(WHEEL_RES_NS);
        if !self.wheel_started {
            self.wheel_started = true;
            self.wheel_cursor = target;
            return;
        }
        if target < self.wheel_cursor {
            return;
        }
        let span = (target - self.wheel_cursor + 1).min(WHEEL_SLOTS as i64);
        self.scratch.clear();
        for k in 0..span {
            let slot = (self.wheel_cursor + k).rem_euclid(WHEEL_SLOTS as i64) as usize;
            let mut e = self.wheel[slot];
            while e != NONE {
                let st = &self.states[e as usize];
                let next = st.wnext;
                if st.armed && st.deadline_ns <= now_ns {
                    self.wheel_unlink(e as usize);
                    self.states[e as usize].armed = false;
                    self.scratch.push(e);
                }
                e = next;
            }
        }
        self.wheel_cursor = target;
        let states = &self.states;
        self.scratch
            .sort_unstable_by_key(|&e| (states[e as usize].deadline_ns, states[e as usize].id));
        for k in 0..self.scratch.len() {
            let i = self.scratch[k] as usize;
            self.close_pending(i, out);
            let st = &self.states[i];
            let dl = st.deadline_ns;
            let f = flags::MISSING | self.cold_flags(dl);
            let r = Record {
                kind: RecordKind::Missing,
                series: st.id,
                t_first_ns: dl,
                t_last_ns: dl,
                event_ns: st.last_event_ns,
                value: f64::NAN,
                count: 0,
                sum: 0.0,
                min: f64::NAN,
                max: f64::NAN,
                sketch: Sketch::default(),
                verdict: self.verdict(
                    f,
                    Action::Annotate,
                    0,
                    lag_ms_of(dl.saturating_sub(st.last_event_ns)),
                    st.rung,
                ),
            };
            self.stats.records += 1;
            self.stats.missing_fired += 1;
            out.emit(&r);
        }
        self.scratch.clear();
    }

    /// Close every pending aggregate, in series registration order.
    pub fn flush<S: Sink + ?Sized>(&mut self, out: &mut S) {
        for i in 0..self.states.len() {
            self.close_pending(i, out);
        }
    }

    /// Look up whether a series is tracked (for tests and tooling).
    pub fn contains(&self, id: u64) -> bool {
        self.find(id).is_some()
    }

    /// Current rung of a series.
    pub fn rung_of(&self, id: u64) -> Option<Rung> {
        self.find(id).map(|i| self.states[i].rung)
    }
}

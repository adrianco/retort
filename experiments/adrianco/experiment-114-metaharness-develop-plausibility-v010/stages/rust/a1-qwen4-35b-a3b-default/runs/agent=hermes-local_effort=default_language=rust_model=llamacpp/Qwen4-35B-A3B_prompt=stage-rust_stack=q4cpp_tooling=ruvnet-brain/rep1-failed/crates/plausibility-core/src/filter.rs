//! The hot path: `observe`, staleness, the spike ladder and accounting (SPEC.md section 5).

use crate::config::{ConfigError, EngineConfig, SeriesConfig};
use crate::hash::IdMap;
use crate::sketch::Sketch;
use crate::table::{Table, TableError, TableSpec};
use crate::verdict::{self, action, flag, Verdict, ANNOTATE_MASK, COLD_MASK, FORMAT_VERSION};

/// What a record stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sample,
    Run,
    Summary,
    Missing,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Sample => "sample",
            Kind::Run => "run",
            Kind::Summary => "summary",
            Kind::Missing => "missing",
        }
    }
}

/// One output record. Plain data, no heap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record {
    pub kind: Kind,
    /// Effective series id (ADR 20): the representative when the series is clustered.
    pub series: u64,
    pub seq_first: u64,
    pub seq_last: u64,
    pub t_first_ns: i64,
    pub t_last_ns: i64,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub sum: f64,
    /// Value sketch of the aggregated samples: meaningful only on `summary` records;
    /// [`Sketch::ZERO`] on every other kind.
    pub sketch: Sketch,
    pub verdict: Verdict,
}

/// One input sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub series: u64,
    pub seq: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub value: f64,
}

/// Where records go. Implementations must not allocate per record if the caller cares about
/// the hot path's allocation guarantee.
pub trait Sink {
    fn emit(&mut self, record: Record);
}

impl Sink for Vec<Record> {
    fn emit(&mut self, record: Record) {
        self.push(record);
    }
}

/// Counters for the filter itself (its own heartbeat, ADR 7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub samples: u64,
    pub passthrough_overflow: u64,
    pub tables_installed: u64,
    pub tables_rejected: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Snap {
    value: f64,
    seq: u64,
    event: i64,
    arrival: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AggKind {
    None,
    Run,
    Summary,
}

/// A held run (rung 1) or summary (rung 2).
#[derive(Clone, Copy, Debug)]
struct Agg {
    kind: AggKind,
    window: i64,
    count: u64,
    first: Snap,
    last: Snap,
    min: f64,
    max: f64,
    sum: f64,
    flags: u16,
    max_lag_ns: i64,
    /// Magnitude sketch of the aggregated samples; zero for runs (a run holds identical
    /// values, so there is nothing to sketch).
    sketch: Sketch,
}

impl Agg {
    const NONE: Agg = Agg {
        kind: AggKind::None,
        window: 0,
        count: 0,
        first: Snap {
            value: 0.0,
            seq: 0,
            event: 0,
            arrival: 0,
        },
        last: Snap {
            value: 0.0,
            seq: 0,
            event: 0,
            arrival: 0,
        },
        min: 0.0,
        max: 0.0,
        sum: 0.0,
        flags: 0,
        max_lag_ns: 0,
        sketch: Sketch::ZERO,
    };
}

#[derive(Clone, Copy, Debug)]
struct State {
    id: u64,
    live: bool,
    deadline: i64,
    missing: bool,
    has_last: bool,
    last_seq: u64,
    last_event: i64,
    has_arrival: bool,
    last_arrival: i64,
    has_value: bool,
    last_value: f64,
    last_snap: Snap,
    win_init: bool,
    win: i64,
    win_count: u64,
    rung: u8,
    sample_idx: u64,
    agg: Agg,
    carry_count: u64,
    carry_flags: u16,
    carry: Snap,
}

impl State {
    fn fresh(id: u64) -> State {
        State {
            id,
            live: false,
            deadline: i64::MAX,
            missing: false,
            has_last: false,
            last_seq: 0,
            last_event: 0,
            has_arrival: false,
            last_arrival: 0,
            has_value: false,
            last_value: 0.0,
            last_snap: Snap::default(),
            win_init: false,
            win: 0,
            win_count: 0,
            rung: 0,
            sample_idx: 0,
            agg: Agg::NONE,
            carry_count: 0,
            carry_flags: 0,
            carry: Snap::default(),
        }
    }
}

/// Ladder target rung for a window count (ADR 6): pass up to `B`, dedup up to `4B`,
/// summarise up to `16B`, sample beyond.
fn target(count: u64, budget: u64) -> u8 {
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

fn lag_ms(ns: i64) -> u32 {
    if ns <= 0 {
        0
    } else {
        let ms = ns / 1_000_000;
        if ms > u32::MAX as i64 {
            u32::MAX
        } else {
            ms as u32
        }
    }
}

fn make_verdict(
    flags: u16,
    action: u8,
    suppressed: u64,
    lag_ns: i64,
    rung: u8,
    version: u16,
) -> Verdict {
    Verdict {
        confidence: verdict::confidence(flags),
        action,
        flags,
        suppressed: suppressed.min(u32::MAX as u64) as u32,
        lag_ms: lag_ms(lag_ns),
        format_version: FORMAT_VERSION,
        rung,
        threshold_version: version,
    }
}

/// Emits one sample record and absorbs the carry (SPEC 5.5).
fn push_sample<S: Sink>(
    st: &mut State,
    version: u16,
    snap: Snap,
    flags: u16,
    act: u8,
    lag_ns: i64,
    out: &mut S,
) {
    let suppressed = st.carry_count;
    let f = flags | st.carry_flags;
    st.carry_count = 0;
    st.carry_flags = 0;
    out.emit(Record {
        kind: Kind::Sample,
        series: st.id,
        seq_first: snap.seq,
        seq_last: snap.seq,
        t_first_ns: snap.arrival,
        t_last_ns: snap.arrival,
        value: snap.value,
        min: snap.value,
        max: snap.value,
        sum: snap.value,
        sketch: Sketch::ZERO,
        verdict: make_verdict(f, act, suppressed, lag_ns, st.rung, version),
    });
}

fn annotate_action(flags: u16) -> u8 {
    if flags & ANNOTATE_MASK != 0 {
        action::ANNOTATE
    } else {
        action::PASS
    }
}

/// Emits the pending aggregate of a series, if any.
fn flush_agg<S: Sink>(st: &mut State, version: u16, out: &mut S) {
    if st.agg.kind == AggKind::None {
        return;
    }
    let a = st.agg;
    st.agg = Agg::NONE;
    if a.count == 1 {
        push_sample(
            st,
            version,
            a.first,
            a.flags,
            annotate_action(a.flags),
            a.max_lag_ns,
            out,
        );
        return;
    }
    let (kind, act) = match a.kind {
        AggKind::Run => (Kind::Run, action::DEDUP),
        AggKind::Summary => (Kind::Summary, action::SUMMARISE),
        AggKind::None => return,
    };
    let suppressed = (a.count - 1).saturating_add(st.carry_count);
    let f = a.flags | flag::SUMMARISED | st.carry_flags;
    st.carry_count = 0;
    st.carry_flags = 0;
    out.emit(Record {
        kind,
        series: st.id,
        seq_first: a.first.seq,
        seq_last: a.last.seq,
        t_first_ns: a.first.arrival,
        t_last_ns: a.last.arrival,
        value: a.last.value,
        min: a.min,
        max: a.max,
        sum: a.sum,
        // Taken from the copy `a`: a run's sketch is zero (runs hold identical values),
        // a summary's is the magnitude sketch of its samples.
        sketch: a.sketch,
        verdict: make_verdict(f, act, suppressed, a.max_lag_ns, st.rung, version),
    });
}

/// Emits the carry of a series as a sample record, if it has no record to be absorbed by.
fn flush_carry<S: Sink>(st: &mut State, version: u16, out: &mut S) {
    if st.carry_count == 0 {
        return;
    }
    let c = st.carry_count;
    let f = st.carry_flags;
    let snap = st.carry;
    st.carry_count = 0;
    st.carry_flags = 0;
    let lag = snap.arrival.saturating_sub(snap.event);
    out.emit(Record {
        kind: Kind::Sample,
        series: st.id,
        seq_first: snap.seq,
        seq_last: snap.seq,
        t_first_ns: snap.arrival,
        t_last_ns: snap.arrival,
        value: snap.value,
        min: snap.value,
        max: snap.value,
        sum: snap.value,
        sketch: Sketch::ZERO,
        verdict: make_verdict(f, action::SAMPLE, c - 1, lag, st.rung, version),
    });
}

/// The plausibility filter. One instance per Collector pipeline (or per test).
pub struct Filter {
    engine: EngineConfig,
    table: Table,
    slots: Vec<State>,
    index: IdMap<u32>,
    free: Vec<u32>,
    live: usize,
    now: i64,
    min_deadline: i64,
    g_init: bool,
    g_win: i64,
    g_count: u64,
    scratch: Vec<(i64, u64, u32)>,
    flush_ids: Vec<(u64, u32)>,
    stats: Stats,
}

impl Filter {
    /// Creates a filter. All state is allocated here; nothing is allocated per sample.
    pub fn new(engine: EngineConfig) -> Result<Filter, ConfigError> {
        engine.validate()?;
        let n = engine.max_series;
        Ok(Filter {
            engine,
            table: Table::empty(),
            slots: vec![State::fresh(0); n],
            index: IdMap::with_capacity_and_hasher(n, Default::default()),
            free: (0..n as u32).rev().collect(),
            live: 0,
            now: i64::MIN,
            min_deadline: i64::MAX,
            g_init: false,
            g_win: 0,
            g_count: 0,
            scratch: Vec::with_capacity(n),
            flush_ids: Vec::with_capacity(n),
            stats: Stats::default(),
        })
    }

    /// Validates and installs a threshold table. A rejected table leaves the previous one in force.
    pub fn install_table(&mut self, spec: TableSpec) -> Result<(), TableError> {
        match Table::build(spec) {
            Ok(t) => {
                self.table = t;
                self.stats.tables_installed += 1;
                Ok(())
            }
            Err(e) => {
                self.stats.tables_rejected += 1;
                Err(e)
            }
        }
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// Number of live series (state slots in use).
    pub fn live_series(&self) -> usize {
        self.live
    }

    /// Stream time: the largest arrival or tick seen.
    pub fn now_ns(&self) -> i64 {
        self.now
    }

    pub fn table_version(&self) -> u16 {
        self.table.version
    }

    /// Advances stream time without a sample, firing staleness deadlines (a `tick` record).
    pub fn tick<S: Sink>(&mut self, now_ns: i64, out: &mut S) {
        self.advance(now_ns, out);
    }

    /// Processes one sample (SPEC.md section 5).
    pub fn observe<S: Sink>(&mut self, s: &Sample, out: &mut S) {
        self.advance(s.arrival_ns, out);
        let version = self.table.version;
        let r = self.table.lookup(s.series);

        // Lazy retire (ADR 20, item 3): the received id may still hold state from before it joined a cluster.
        if r.eff != s.series {
            if let Some(&slot) = self.index.get(&s.series) {
                self.retire_slot(slot as usize, out);
            }
        }

        let slot = match self.slot_for(r.eff) {
            Some(i) => i,
            None => {
                // Fail open: pass the sample unchecked, count it, keep no state (ADR 7).
                self.stats.passthrough_overflow += 1;
                let f = flag::UNCHECKED;
                out.emit(Record {
                    kind: Kind::Sample,
                    series: s.series,
                    seq_first: s.seq,
                    seq_last: s.seq,
                    t_first_ns: s.arrival_ns,
                    t_last_ns: s.arrival_ns,
                    value: s.value,
                    min: s.value,
                    max: s.value,
                    sum: s.value,
                    sketch: Sketch::ZERO,
                    verdict: make_verdict(
                        f,
                        action::PASS,
                        0,
                        s.arrival_ns.saturating_sub(s.event_ns),
                        0,
                        version,
                    ),
                });
                return;
            }
        };
        self.stats.samples += 1;

        let cfg: SeriesConfig = *self.table.config(r.cfg);
        let now = self.now;
        let cold_valid = matches!(self.table.cold_valid_until_ns, Some(v) if now <= v);

        // Global window (SPEC 5.3).
        let gwin = s.arrival_ns.div_euclid(self.engine.window_ns);
        if !self.g_init {
            self.g_init = true;
            self.g_win = gwin;
        }
        if gwin > self.g_win {
            self.g_win = gwin;
            self.g_count = 0;
        }
        self.g_count += 1;
        let global_hot = self.g_count > self.engine.global_budget as u64;

        let st = &mut self.slots[slot];
        let finite = s.value.is_finite();
        let lag_ns = s.arrival_ns.saturating_sub(s.event_ns);
        let snap = Snap {
            value: s.value,
            seq: s.seq,
            event: s.event_ns,
            arrival: s.arrival_ns,
        };

        // Checks (SPEC 5.2).
        let in_order = !st.has_last || (s.event_ns >= st.last_event && s.seq > st.last_seq);
        let mut f: u16 = 0;
        if !in_order {
            f |= flag::OUT_OF_ORDER;
        }
        if !finite || s.value < cfg.min {
            f |= flag::CORRUPT;
        }
        if finite
            && (s.value > cfg.max
                || (cfg.nonneg && s.value < 0.0)
                || (cfg.counter && st.has_value && s.value < st.last_value))
        {
            f |= flag::OVERFLOW;
        }
        if finite && st.has_value && (s.value - st.last_value).abs() > cfg.max_step {
            f |= flag::CORRUPT;
        }
        if st.has_arrival
            && s.arrival_ns > st.last_arrival
            && s.arrival_ns.saturating_sub(st.last_arrival)
                > cfg
                    .expected_interval_ns
                    .saturating_mul(cfg.infrequent_factor as i64)
        {
            f |= flag::INFREQUENT;
        }
        if lag_ns > cfg.max_lag_ns {
            f |= flag::DELAYED;
        }

        // Staleness deadline (SPEC 5.1).
        if !st.has_arrival || s.arrival_ns > st.last_arrival {
            st.has_arrival = true;
            st.last_arrival = s.arrival_ns;
            st.deadline = s.arrival_ns.saturating_add(cfg.max_gap_ns());
            st.missing = false;
            if st.deadline < self.min_deadline {
                self.min_deadline = st.deadline;
            }
        }

        if in_order {
            st.has_last = true;
            st.last_seq = s.seq;
            st.last_event = s.event_ns;
            if finite {
                st.has_value = true;
                st.last_value = s.value;
            }
        }
        st.last_snap = snap;

        // Spike ladder window (SPEC 5.3).
        let win = s.arrival_ns.div_euclid(self.engine.window_ns);
        let budget = cfg.budget as u64;
        if !st.win_init {
            st.win_init = true;
            st.win = win;
            st.win_count = 0;
        }
        if win > st.win {
            let elapsed = win.saturating_sub(st.win);
            if elapsed == 1 {
                if target(st.win_count, budget) < st.rung {
                    st.rung -= 1;
                }
            } else {
                st.rung = st.rung.saturating_sub(elapsed.min(3) as u8);
            }
            st.win = win;
            st.win_count = 0;
        }
        st.win_count += 1;
        let t = target(st.win_count, budget);
        if t > st.rung {
            st.rung = t;
        }
        if st.win_count > budget || global_hot {
            f |= flag::TOO_RAPID;
        }

        // Cold bits (SPEC 6): valid results add their bits; expired results mark UNCHECKED.
        if cold_valid {
            f |= r.cold & COLD_MASK;
        } else {
            f |= flag::UNCHECKED;
        }

        // Route by rung (SPEC 5.3).
        if !finite || st.rung == 0 {
            flush_agg(st, version, out);
            let act = annotate_action(f);
            push_sample(st, version, snap, f, act, lag_ns, out);
        } else if st.rung == 1 {
            if st.agg.kind == AggKind::Run && st.agg.last.value.to_bits() == s.value.to_bits() {
                agg_add(&mut st.agg, snap, f, lag_ns);
            } else {
                flush_agg(st, version, out);
                agg_start(&mut st.agg, AggKind::Run, win, snap, f, lag_ns);
            }
        } else if st.rung == 2 {
            if st.agg.kind == AggKind::Summary && st.agg.window == win {
                agg_add(&mut st.agg, snap, f, lag_ns);
            } else {
                flush_agg(st, version, out);
                agg_start(&mut st.agg, AggKind::Summary, win, snap, f, lag_ns);
            }
        } else {
            flush_agg(st, version, out);
            let idx = st.sample_idx;
            st.sample_idx += 1;
            if idx.is_multiple_of(cfg.sample_keep as u64) {
                push_sample(st, version, snap, f, action::SAMPLE, lag_ns, out);
            } else {
                st.carry_count += 1;
                st.carry_flags |= f;
                st.carry = snap;
            }
        }
    }

    /// Retires a series explicitly: flush its pending output and free its state.
    pub fn retire<S: Sink>(&mut self, series: u64, out: &mut S) {
        if let Some(&slot) = self.index.get(&series) {
            self.retire_slot(slot as usize, out);
        }
    }

    /// Flushes every series in ascending id order (end of stream). State is kept.
    pub fn flush<S: Sink>(&mut self, out: &mut S) {
        let version = self.table.version;
        self.flush_ids.clear();
        self.flush_ids
            .extend(self.index.iter().map(|(id, slot)| (*id, *slot)));
        self.flush_ids.sort_unstable();
        for k in 0..self.flush_ids.len() {
            let slot = self.flush_ids[k].1 as usize;
            let st = &mut self.slots[slot];
            flush_agg(st, version, out);
            flush_carry(st, version, out);
        }
    }

    /// Stream time advance: sets `now` and fires due staleness deadlines (SPEC 5.1).
    fn advance<S: Sink>(&mut self, t: i64, out: &mut S) {
        if t > self.now {
            self.now = t;
        }
        self.fire_due(self.now, out);
    }

    fn fire_due<S: Sink>(&mut self, now: i64, out: &mut S) {
        if self.min_deadline > now {
            return;
        }
        self.scratch.clear();
        let mut next = i64::MAX;
        for (i, st) in self.slots.iter().enumerate() {
            if st.live && st.deadline != i64::MAX {
                if st.deadline <= now {
                    self.scratch.push((st.deadline, st.id, i as u32));
                } else if st.deadline < next {
                    next = st.deadline;
                }
            }
        }
        self.scratch.sort_unstable();
        self.min_deadline = next;
        let version = self.table.version;
        for k in 0..self.scratch.len() {
            let (deadline, id, slot) = self.scratch[k];
            let cold_bits = if matches!(self.table.cold_valid_until_ns, Some(v) if now <= v) {
                self.table.lookup(id).cold & COLD_MASK
            } else {
                flag::UNCHECKED
            };
            let st = &mut self.slots[slot as usize];
            flush_agg(st, version, out);
            let snap = st.last_snap;
            let rung = st.rung;
            out.emit(Record {
                kind: Kind::Missing,
                series: id,
                seq_first: snap.seq,
                seq_last: snap.seq,
                t_first_ns: deadline,
                t_last_ns: deadline,
                value: snap.value,
                min: snap.value,
                max: snap.value,
                sum: snap.value,
                sketch: Sketch::ZERO,
                verdict: make_verdict(
                    flag::MISSING | cold_bits,
                    action::ANNOTATE,
                    0,
                    0,
                    rung,
                    version,
                ),
            });
            st.missing = true;
            st.deadline = i64::MAX;
        }
    }

    fn retire_slot<S: Sink>(&mut self, slot: usize, out: &mut S) {
        let version = self.table.version;
        let st = &mut self.slots[slot];
        flush_agg(st, version, out);
        flush_carry(st, version, out);
        let id = st.id;
        st.live = false;
        st.deadline = i64::MAX;
        self.index.remove(&id);
        self.free.push(slot as u32);
        self.live -= 1;
    }

    fn slot_for(&mut self, id: u64) -> Option<usize> {
        if let Some(&slot) = self.index.get(&id) {
            return Some(slot as usize);
        }
        let slot = self.free.pop()? as usize;
        self.slots[slot] = State::fresh(id);
        self.slots[slot].live = true;
        self.index.insert(id, slot as u32);
        self.live += 1;
        Some(slot)
    }
}

fn agg_start(agg: &mut Agg, kind: AggKind, window: i64, snap: Snap, flags: u16, lag_ns: i64) {
    // A summary sketches its samples from the first one; a run holds identical values, so it
    // carries no sketch.
    let mut sketch = Sketch::ZERO;
    if kind == AggKind::Summary {
        sketch.add(snap.value);
    }
    *agg = Agg {
        kind,
        window,
        count: 1,
        first: snap,
        last: snap,
        min: snap.value,
        max: snap.value,
        sum: snap.value,
        flags,
        max_lag_ns: lag_ns,
        sketch,
    };
}

fn agg_add(agg: &mut Agg, snap: Snap, flags: u16, lag_ns: i64) {
    agg.count += 1;
    agg.last = snap;
    agg.min = agg.min.min(snap.value);
    agg.max = agg.max.max(snap.value);
    agg.sum += snap.value;
    agg.flags |= flags;
    agg.max_lag_ns = agg.max_lag_ns.max(lag_ns);
    if agg.kind == AggKind::Summary {
        agg.sketch.add(snap.value);
    }
}

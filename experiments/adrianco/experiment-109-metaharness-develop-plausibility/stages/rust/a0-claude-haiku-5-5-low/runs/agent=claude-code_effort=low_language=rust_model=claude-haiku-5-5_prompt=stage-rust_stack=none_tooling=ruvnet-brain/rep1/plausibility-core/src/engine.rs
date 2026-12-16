//! The hot-path engine: `observe` for each sample, `tick` for timers, `finish`
//! at end of stream. Behaviour is specified in `SPEC.md` sections 6 to 8.
//!
//! Memory: the series table is allocated once at construction with capacity
//! `max_series`; `observe` and `tick` never allocate. Each series costs a fixed
//! amount of state, so memory is bounded by `max_series` (ADR 7).

use crate::record::{Record, Sink, Summary};
use crate::sketch::Sketch;
use crate::table::{Table, TableError, Thresholds};
use crate::verdict::{confidence, flag, Action, Verdict, FORMAT_VERSION};

const EMPTY: u32 = u32::MAX;

/// One arriving sample. Times are integer nanoseconds of stream time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub series: u64,
    /// When the value was produced.
    pub event_ns: i64,
    /// When the filter received it.
    pub arrival_ns: i64,
    /// Producer sequence number, if the producer supplies one.
    pub seq: Option<u64>,
    /// IEEE binary64 value; NaN and infinities are legal inputs.
    pub value: f64,
}

/// Counters maintained by the engine. They never reset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub samples: u64,
    pub records: u64,
    pub ticks: u64,
    /// Samples that passed unchecked because the series table was full.
    pub unchecked_samples: u64,
    /// Series currently held in the table.
    pub series: u64,
}

#[derive(Clone, Copy, Debug)]
struct Run {
    value: f64,
    count: u64,
    first_ns: i64,
    last_ns: i64,
    flags: u16,
    lag_ns: i64,
}

#[derive(Clone, Copy, Debug)]
struct Window {
    count: u64,
    first_ns: i64,
    last_ns: i64,
    flags: u16,
    lag_ns: i64,
    last_value: f64,
    stats: Summary,
}

#[derive(Clone, Copy, Debug)]
struct Dropped {
    count: u64,
    first_ns: i64,
    last_ns: i64,
    flags: u16,
    lag_ns: i64,
    value: f64,
}

#[derive(Clone, Copy, Debug)]
struct SeriesState {
    id: u64,
    seen: bool,
    last_event_ns: i64,
    last_arrival_ns: i64,
    last_seq: Option<u64>,
    last_value: f64,
    has_value: bool,
    /// Current rate window index.
    window: i64,
    window_count: u64,
    rung: u8,
    missing_open: bool,
    /// Samples seen at rung 3, for the keep-one-in-K counter.
    keep_counter: u64,
    run: Option<Run>,
    summary: Option<Window>,
    dropped: Option<Dropped>,
}

impl SeriesState {
    fn new(id: u64) -> Self {
        SeriesState {
            id,
            seen: false,
            last_event_ns: 0,
            last_arrival_ns: 0,
            last_seq: None,
            last_value: 0.0,
            has_value: false,
            window: 0,
            window_count: 0,
            rung: 0,
            missing_open: false,
            keep_counter: 0,
            run: None,
            summary: None,
            dropped: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct GlobalWindow {
    init: bool,
    window: i64,
    count: u64,
}

/// The reference hot path.
pub struct Engine {
    table: Table,
    max_series: usize,
    index: Vec<u32>,
    mask: usize,
    states: Vec<SeriesState>,
    global: GlobalWindow,
    stats: Stats,
}

/// splitmix64 finaliser, used to place series ids in the index.
fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn lag_ms_of(lag_ns: i64) -> u32 {
    let ms = lag_ns.max(0) / 1_000_000;
    u32::try_from(ms).unwrap_or(u32::MAX)
}

/// Build a record with its verdict. `flags` are the check flags; SUMMARISED is
/// added when `count > 1`, UNCHECKED when cold-path results are not valid at `last_ns`.
#[allow(clippy::too_many_arguments)]
fn build(
    table: &Table,
    series: u64,
    action: Action,
    rung: u8,
    first_ns: i64,
    last_ns: i64,
    count: u64,
    value: f64,
    summary: Option<Summary>,
    flags: u16,
    lag_ns: i64,
) -> Record {
    let mut f = flags;
    if count > 1 {
        f |= flag::SUMMARISED;
    }
    let cold_valid = table
        .cold_valid_until_ns
        .is_some_and(|until| last_ns <= until);
    if !cold_valid {
        f |= flag::UNCHECKED;
    }
    let verdict = Verdict {
        confidence: confidence(f, &table.penalties),
        action,
        flags: f,
        suppressed: u32::try_from(count.saturating_sub(1)).unwrap_or(u32::MAX),
        lag_ms: lag_ms_of(lag_ns),
        format_version: FORMAT_VERSION,
        rung,
        threshold_version: table.version,
    };
    Record {
        series,
        action,
        rung,
        first_ns,
        last_ns,
        count,
        value,
        summary,
        verdict,
    }
}

fn send<S: Sink>(stats: &mut Stats, out: &mut S, rec: &Record) {
    stats.records += 1;
    out.emit(rec);
}

fn flush_run<S: Sink>(st: &mut SeriesState, t: &Table, stats: &mut Stats, out: &mut S) {
    if let Some(r) = st.run.take() {
        let rec = build(
            t,
            st.id,
            Action::Dedup,
            1,
            r.first_ns,
            r.last_ns,
            r.count,
            r.value,
            None,
            r.flags,
            r.lag_ns,
        );
        send(stats, out, &rec);
    }
}

fn flush_window<S: Sink>(st: &mut SeriesState, t: &Table, stats: &mut Stats, out: &mut S) {
    if let Some(w) = st.summary.take() {
        let mut summary = w.stats;
        if summary.finite == 0 {
            summary.min = f64::NAN;
            summary.max = f64::NAN;
        }
        let rec = build(
            t,
            st.id,
            Action::Summarise,
            2,
            w.first_ns,
            w.last_ns,
            w.count,
            w.last_value,
            Some(summary),
            w.flags,
            w.lag_ns,
        );
        send(stats, out, &rec);
    }
}

fn flush_dropped<S: Sink>(st: &mut SeriesState, t: &Table, stats: &mut Stats, out: &mut S) {
    if let Some(d) = st.dropped.take() {
        let rec = build(
            t,
            st.id,
            Action::Sample,
            3,
            d.first_ns,
            d.last_ns,
            d.count,
            d.value,
            None,
            d.flags,
            d.lag_ns,
        );
        send(stats, out, &rec);
    }
}

fn flush_all<S: Sink>(st: &mut SeriesState, t: &Table, stats: &mut Stats, out: &mut S) {
    flush_run(st, t, stats, out);
    flush_window(st, t, stats, out);
    flush_dropped(st, t, stats, out);
}

/// Close open ladder state that does not belong to `rung`, so each rung's
/// state is only open while that rung is in force.
fn flush_except<S: Sink>(
    st: &mut SeriesState,
    rung: u8,
    t: &Table,
    stats: &mut Stats,
    out: &mut S,
) {
    if rung != 1 {
        flush_run(st, t, stats, out);
    }
    if rung != 2 {
        flush_window(st, t, stats, out);
    }
    if rung != 3 {
        flush_dropped(st, t, stats, out);
    }
}

/// Move a series into window `w`: flush everything open, decay the rung by one.
fn roll<S: Sink>(st: &mut SeriesState, w: i64, t: &Table, stats: &mut Stats, out: &mut S) {
    flush_all(st, t, stats, out);
    st.window = w;
    st.window_count = 0;
    st.rung = st.rung.saturating_sub(1);
}

impl Engine {
    /// Create an engine for at most `max_series` series, with an initial table.
    ///
    /// Panics if `max_series` is zero. Returns the table error if `table` is invalid.
    pub fn new(max_series: usize, table: Table) -> Result<Self, TableError> {
        assert!(max_series > 0, "max_series must be > 0");
        table.validate()?;
        let slots = (max_series * 2).next_power_of_two();
        Ok(Engine {
            table,
            max_series,
            index: vec![EMPTY; slots],
            mask: slots - 1,
            states: Vec::with_capacity(max_series),
            global: GlobalWindow::default(),
            stats: Stats::default(),
        })
    }

    /// Install a new threshold table. Takes effect for the next sample or tick.
    /// Existing per-series state is kept.
    pub fn install_table(&mut self, table: Table) -> Result<(), TableError> {
        table.validate()?;
        self.table = table;
        Ok(())
    }

    /// The table in force.
    pub fn table(&self) -> &Table {
        &self.table
    }

    /// Counters.
    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// Series capacity given at construction.
    pub fn max_series(&self) -> usize {
        self.max_series
    }

    /// The thresholds currently applied to a series.
    pub fn thresholds_for(&self, series: u64) -> Thresholds {
        *self.table.thresholds(series)
    }

    fn find_or_insert(&mut self, id: u64) -> Option<usize> {
        let mut h = (mix(id) as usize) & self.mask;
        loop {
            let e = self.index[h];
            if e == EMPTY {
                break;
            }
            if self.states[e as usize].id == id {
                return Some(e as usize);
            }
            h = (h + 1) & self.mask;
        }
        if self.states.len() >= self.max_series {
            return None;
        }
        let idx = self.states.len();
        self.states.push(SeriesState::new(id));
        self.index[h] = idx as u32;
        self.stats.series = self.states.len() as u64;
        Some(idx)
    }

    /// Judge one sample and emit the records it causes (SPEC section 6 and 7).
    pub fn observe<S: Sink>(&mut self, s: &Sample, out: &mut S) {
        self.stats.samples += 1;
        let Some(idx) = self.find_or_insert(s.series) else {
            // Table full: pass unchecked and count it (ADR 7).
            self.stats.unchecked_samples += 1;
            let lag = s.arrival_ns.saturating_sub(s.event_ns);
            let rec = build(
                &self.table,
                s.series,
                Action::Pass,
                0,
                s.arrival_ns,
                s.arrival_ns,
                1,
                s.value,
                None,
                flag::UNCHECKED,
                lag,
            );
            send(&mut self.stats, out, &rec);
            return;
        };

        let Engine {
            table,
            states,
            global,
            stats,
            ..
        } = self;
        let t: &Table = table;
        let th = *t.thresholds(s.series);
        let st = &mut states[idx];
        let mut flags: u16 = 0;
        let (e, a, v) = (s.event_ns, s.arrival_ns, s.value);
        let window_ns = t.window_ns;

        // Hazards 3, 4: value checks (SPEC section 6.3).
        if v.is_finite() {
            if st.has_value {
                if (v - st.last_value).abs() > th.max_step {
                    flags |= flag::CORRUPTED;
                }
                if th.monotonic && v < st.last_value {
                    flags |= flag::OVERFLOW;
                }
            }
            if v > th.max {
                flags |= flag::OVERFLOW;
            } else if v < th.min {
                flags |= flag::CORRUPTED;
            }
            st.last_value = v;
            st.has_value = true;
        } else {
            flags |= flag::CORRUPTED;
        }

        // Hazards 5, 7: ordering and event gaps (SPEC section 6.4).
        let first = !st.seen;
        if !first {
            let seq_back = matches!((s.seq, st.last_seq), (Some(q), Some(l)) if q <= l);
            let ev_back = e < st.last_event_ns;
            if seq_back || ev_back {
                flags |= flag::OUT_OF_ORDER;
            }
            let gap = e.saturating_sub(st.last_event_ns);
            if !ev_back && gap > t.infrequent_factor.saturating_mul(th.expected_interval_ns) {
                flags |= flag::TOO_INFREQUENT;
            }
            st.last_event_ns = st.last_event_ns.max(e);
        } else {
            st.last_event_ns = e;
        }
        if let Some(q) = s.seq {
            st.last_seq = Some(st.last_seq.map_or(q, |l| l.max(q)));
        }

        // Hazard 8: delay (SPEC section 6.5).
        let lag = a.saturating_sub(e);
        if lag > th.max_lag_ns {
            flags |= flag::DELAYED;
        }
        let lag_ns = lag.max(0);

        // Rate windows and the ladder (SPEC section 6.2).
        let w = a.div_euclid(window_ns);
        if first {
            st.window = w;
            st.window_count = 0;
            st.rung = 0;
            st.last_arrival_ns = a;
        } else {
            if w > st.window {
                roll(st, w, t, stats, out);
            }
            st.last_arrival_ns = st.last_arrival_ns.max(a);
        }
        st.seen = true;
        st.missing_open = false;

        st.window_count = st.window_count.saturating_add(1);
        if st.window_count > t.budget {
            flags |= flag::TOO_RAPID;
        }
        if !global.init || w > global.window {
            global.init = true;
            global.window = w;
            global.count = 0;
        }
        global.count = global.count.saturating_add(1);
        if global.count > t.global_budget {
            flags |= flag::TOO_RAPID;
        }

        let target = t.rung_for(st.window_count);
        if target > st.rung {
            st.rung = target; // escalation is immediate within a window
        }
        let rung = st.rung;
        flush_except(st, rung, t, stats, out);

        match rung {
            0 => {
                let rec = build(
                    t,
                    s.series,
                    Action::Pass,
                    0,
                    a,
                    a,
                    1,
                    v,
                    None,
                    flags,
                    lag_ns,
                );
                send(stats, out, &rec);
            }
            1 => {
                if let Some(r) = st.run.as_mut() {
                    if r.value.to_bits() == v.to_bits() {
                        r.count = r.count.saturating_add(1);
                        r.last_ns = a;
                        r.flags |= flags;
                        r.lag_ns = r.lag_ns.max(lag_ns);
                        return;
                    }
                }
                flush_run(st, t, stats, out);
                st.run = Some(Run {
                    value: v,
                    count: 1,
                    first_ns: a,
                    last_ns: a,
                    flags,
                    lag_ns,
                });
            }
            2 => {
                let w = st.summary.get_or_insert_with(|| Window {
                    count: 0,
                    first_ns: a,
                    last_ns: a,
                    flags: 0,
                    lag_ns: 0,
                    last_value: v,
                    stats: Summary {
                        finite: 0,
                        sum: 0.0,
                        min: f64::INFINITY,
                        max: f64::NEG_INFINITY,
                        sketch: Sketch::new(),
                    },
                });
                w.count = w.count.saturating_add(1);
                w.last_ns = a;
                w.last_value = v;
                w.flags |= flags;
                w.lag_ns = w.lag_ns.max(lag_ns);
                if v.is_finite() {
                    w.stats.finite += 1;
                    w.stats.sum += v;
                    w.stats.min = w.stats.min.min(v);
                    w.stats.max = w.stats.max.max(v);
                    w.stats.sketch.add(v);
                }
            }
            _ => {
                let keep = st.keep_counter % t.sample_keep == 0;
                st.keep_counter = st.keep_counter.wrapping_add(1);
                if keep {
                    let (first_ns, dropped, dflags, dlag) = match st.dropped.take() {
                        Some(d) => (d.first_ns, d.count, d.flags, d.lag_ns),
                        None => (a, 0, 0, 0),
                    };
                    let rec = build(
                        t,
                        s.series,
                        Action::Sample,
                        3,
                        first_ns,
                        a,
                        dropped.saturating_add(1),
                        v,
                        None,
                        flags | dflags,
                        lag_ns.max(dlag),
                    );
                    send(stats, out, &rec);
                } else {
                    match st.dropped.as_mut() {
                        Some(d) => {
                            d.count = d.count.saturating_add(1);
                            d.last_ns = a;
                            d.flags |= flags;
                            d.lag_ns = d.lag_ns.max(lag_ns);
                            d.value = v;
                        }
                        None => {
                            st.dropped = Some(Dropped {
                                count: 1,
                                first_ns: a,
                                last_ns: a,
                                flags,
                                lag_ns,
                                value: v,
                            });
                        }
                    }
                }
            }
        }
    }

    /// Advance stream time to `now_ns`: close windows that ended, flush their
    /// state, and emit MISSING records for series whose deadline has passed
    /// (SPEC section 6.6). Series are visited in order of first appearance.
    pub fn tick<S: Sink>(&mut self, now_ns: i64, out: &mut S) {
        self.stats.ticks += 1;
        let Engine {
            table,
            states,
            stats,
            ..
        } = self;
        let t: &Table = table;
        let w = now_ns.div_euclid(t.window_ns);
        for st in states.iter_mut() {
            if !st.seen {
                continue;
            }
            if w > st.window {
                roll(st, w, t, stats, out);
            }
            if !st.missing_open {
                let th = t.thresholds(st.id);
                let deadline = st
                    .last_arrival_ns
                    .saturating_add(t.missing_factor.saturating_mul(th.expected_interval_ns));
                if now_ns > deadline {
                    st.missing_open = true;
                    let rec = build(
                        t,
                        st.id,
                        Action::Annotate,
                        st.rung,
                        deadline,
                        deadline,
                        1,
                        f64::NAN,
                        None,
                        flag::MISSING,
                        0,
                    );
                    send(stats, out, &rec);
                }
            }
        }
    }

    /// End of stream: flush all open ladder state so every sample is accounted for.
    pub fn finish<S: Sink>(&mut self, out: &mut S) {
        let Engine {
            table,
            states,
            stats,
            ..
        } = self;
        let t: &Table = table;
        for st in states.iter_mut() {
            flush_all(st, t, stats, out);
        }
    }
}

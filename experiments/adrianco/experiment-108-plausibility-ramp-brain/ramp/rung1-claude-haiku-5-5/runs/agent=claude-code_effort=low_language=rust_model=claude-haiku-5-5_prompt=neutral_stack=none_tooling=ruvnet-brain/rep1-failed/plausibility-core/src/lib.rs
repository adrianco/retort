//! `plausibility-core`: the reference hot path of the Plausibility filter.
//!
//! Implements the seven hot-path checks (hazards 1, 3, 4, 5, 6, 7, 8), the
//! four-rung spike ladder, and the 16-byte verdict, as specified in `SPEC.md`
//! (ADRs 2, 5, 6, 7). It has no dependencies and performs no allocation per
//! sample: the series table is allocated once in [`Filter::new`].
#![forbid(unsafe_code)]

/// Verdict format version written into every record (ADR 2).
pub const FORMAT_VERSION: u8 = 1;

/// Sequence number meaning "this sample carries no sequence number".
pub const NO_SEQ: u64 = u64::MAX;

/// Flag bits (SPEC.md section 3). Bits 12 to 15 are reserved and always zero.
pub mod flag {
    pub const MISSING: u16 = 1 << 0; // hazard 1
    pub const ZEROED: u16 = 1 << 1; // hazard 2, cold path only
    pub const OVERFLOWED: u16 = 1 << 2; // hazard 3
    pub const CORRUPTED: u16 = 1 << 3; // hazard 4
    pub const OUT_OF_ORDER: u16 = 1 << 4; // hazard 5
    pub const TOO_RAPID: u16 = 1 << 5; // hazard 6
    pub const TOO_INFREQUENT: u16 = 1 << 6; // hazard 7
    pub const DELAYED: u16 = 1 << 7; // hazard 8
    pub const COORDINATION: u16 = 1 << 8; // hazard 9, cold path only
    pub const DEGRADATION: u16 = 1 << 9; // hazard 10, cold path only
    pub const UNCHECKED: u16 = 1 << 10;
    pub const SUMMARISED: u16 = 1 << 11;
}

/// The ten hazard bits.
pub const HAZARD_MASK: u16 = 0x03FF;
/// Hazard bits that force a record out immediately, i.e. all but TOO_RAPID.
/// UNCHECKED does not force emission either (SPEC.md section 6).
const FORCE_MASK: u16 = HAZARD_MASK & !flag::TOO_RAPID;

/// Action codes: what happened to a record (SPEC.md section 3).
pub mod action {
    pub const PASS: u8 = 0;
    pub const DEDUP: u8 = 1;
    pub const SUMMARISE: u8 = 2;
    pub const SAMPLE: u8 = 3;
}

/// Confidence penalty per flag bit 0..=11 (SPEC.md section 4).
const PENALTY: [u8; 12] = [200, 200, 150, 150, 60, 60, 40, 40, 80, 60, 127, 0];

/// Confidence of a record carrying `flags`: 255 minus the saturating sum of penalties.
pub fn confidence_for(flags: u16) -> u8 {
    let mut c: u8 = 255;
    for (bit, penalty) in PENALTY.iter().enumerate() {
        if flags & (1 << bit) != 0 {
            c = c.saturating_sub(*penalty);
        }
    }
    c
}

/// The 16-byte verdict (ADR 2). Little-endian on the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    Gauge = 0,
    Counter = 1,
}

/// One input sample. Times are integer nanoseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub series: u64,
    pub kind: Kind,
    pub value: f64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub seq: u64,
}

/// An output record. `count` is the number of samples it stands for (exact,
/// ADR 6); `verdict.suppressed == count - 1` for sample records. A MISSING
/// record stands for no sample and has `count == 0`; the scorer counts it as one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record {
    pub series: u64,
    pub verdict: Verdict,
    pub count: u64,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub last: f64,
    pub first_ns: i64,
    pub last_ns: i64,
}

/// Thresholds and window settings (SPEC.md section 2). One table applies to all series in v1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub version: u16,
    pub window_ns: i64,
    pub budget: u32,
    pub global_budget: u32,
    pub sample_keep: u32,
    pub max_series: usize,
    pub interval_ns: i64,
    pub infrequent_factor: i64,
    pub missing_after_ns: i64,
    pub max_lag_ns: i64,
    pub min: f64,
    pub max: f64,
    pub max_step: f64,
    pub cold_required: bool,
    pub cold_valid_until_ns: i64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            version: 1,
            window_ns: 1_000_000_000,
            budget: 100,
            global_budget: 10_000,
            sample_keep: 10,
            max_series: 100_000,
            interval_ns: 1_000_000_000,
            infrequent_factor: 2,
            missing_after_ns: 5_000_000_000,
            max_lag_ns: 5_000_000_000,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            max_step: f64::INFINITY,
            cold_required: false,
            cold_valid_until_ns: 0,
        }
    }
}

/// Aggregate of samples not yet emitted for one series.
#[derive(Clone, Copy, Debug, Default)]
struct Pending {
    n: u64,
    sum: f64,
    min: f64,
    max: f64,
    last: f64,
    first_ns: i64,
    last_ns: i64,
    lag_ms: u32,
    flags: u16,
    action: u8,
    window: i64,
}

impl Pending {
    /// Fold `o` (the newer aggregate) into `self`.
    fn add(&mut self, o: &Pending) {
        if self.n == 0 {
            *self = *o;
            return;
        }
        self.n += o.n;
        self.sum += o.sum;
        if o.min < self.min {
            self.min = o.min;
        }
        if o.max > self.max {
            self.max = o.max;
        }
        self.last = o.last;
        self.last_ns = o.last_ns;
        self.lag_ms = o.lag_ms;
        self.flags |= o.flags;
        self.window = o.window;
    }

    fn single(v: f64, arrival: i64, flags: u16, lag_ms: u32, window: i64) -> Pending {
        Pending {
            n: 1,
            sum: v,
            min: v,
            max: v,
            last: v,
            first_ns: arrival,
            last_ns: arrival,
            lag_ms,
            flags,
            action: action::PASS,
            window,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct SeriesState {
    occupied: bool,
    key: u64,
    has_last: bool,
    last_event: i64,
    last_arrival: i64,
    last_seq: u64,
    has_raw: bool,
    last_raw: f64,
    has_finite: bool,
    last_finite: f64,
    window: i64,
    win_count: u64,
    rung: u8,
    sample_ctr: u32,
    missing_reported: bool,
    pending: Pending,
}

impl SeriesState {
    fn fresh(key: u64) -> SeriesState {
        SeriesState {
            occupied: true,
            key,
            last_seq: NO_SEQ,
            window: i64::MIN,
            ..Default::default()
        }
    }
}

/// splitmix64 finaliser, used to place series keys in the table. Go port uses the same function.
fn mix(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn action_for_rung(rung: u8) -> u8 {
    match rung {
        0 => action::PASS,
        1 => action::DEDUP,
        2 => action::SUMMARISE,
        _ => action::SAMPLE,
    }
}

fn record_from(series: u64, agg: &Pending, act: u8, rung: u8, version: u16) -> Record {
    let n = agg.n;
    let mut flags = agg.flags;
    if n > 1 {
        flags |= flag::SUMMARISED;
    }
    let suppressed = u32::try_from(n.saturating_sub(1)).unwrap_or(u32::MAX);
    Record {
        series,
        verdict: Verdict {
            confidence: confidence_for(flags),
            action: act,
            flags,
            suppressed,
            lag_ms: agg.lag_ms,
            format_version: FORMAT_VERSION,
            rung,
            threshold_version: version,
        },
        count: n,
        sum: agg.sum,
        min: agg.min,
        max: agg.max,
        last: agg.last,
        first_ns: agg.first_ns,
        last_ns: agg.last_ns,
    }
}

/// The hot-path filter. One instance judges every series it is given.
pub struct Filter {
    cfg: Config,
    slots: Vec<SeriesState>,
    mask: usize,
    len: usize,
    unchecked_samples: u64,
    global_window: i64,
    global_count: u64,
}

impl Filter {
    /// Build a filter. Settings that would make the arithmetic undefined are clamped
    /// (fail open, ADR 7): `window_ns` and `sample_keep` are at least 1.
    pub fn new(mut cfg: Config) -> Filter {
        cfg.window_ns = cfg.window_ns.max(1);
        cfg.sample_keep = cfg.sample_keep.max(1);
        let cap = cfg.max_series.saturating_mul(2).max(2).next_power_of_two();
        Filter {
            cfg,
            slots: vec![SeriesState::default(); cap],
            mask: cap - 1,
            len: 0,
            unchecked_samples: 0,
            global_window: i64::MIN,
            global_count: 0,
        }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// Number of series currently tracked.
    pub fn series_count(&self) -> usize {
        self.len
    }

    /// Samples passed through unchecked because the series table was full.
    pub fn unchecked_samples(&self) -> u64 {
        self.unchecked_samples
    }

    fn find_or_insert(&mut self, key: u64) -> Option<usize> {
        let mut i = (mix(key) as usize) & self.mask;
        loop {
            let s = &self.slots[i];
            if !s.occupied {
                if self.len >= self.cfg.max_series {
                    return None;
                }
                self.slots[i] = SeriesState::fresh(key);
                self.len += 1;
                return Some(i);
            }
            if s.key == key {
                return Some(i);
            }
            i = (i + 1) & self.mask;
        }
    }

    fn passthrough(&self, s: &Sample) -> Record {
        let lag_ns = s.arrival_ns.saturating_sub(s.event_ns).max(0);
        let lag_ms = u32::try_from(lag_ns / 1_000_000).unwrap_or(u32::MAX);
        let p = Pending::single(s.value, s.arrival_ns, flag::UNCHECKED, lag_ms, 0);
        record_from(s.series, &p, action::PASS, 0, self.cfg.version)
    }

    /// Judge one sample. Returns at most one record. `None` means the sample was
    /// absorbed by the ladder and will be reported in a later record's `suppressed`.
    pub fn observe(&mut self, s: &Sample) -> Option<Record> {
        let c = self.cfg;
        let idx = match self.find_or_insert(s.series) {
            Some(i) => i,
            None => {
                self.unchecked_samples += 1;
                return Some(self.passthrough(s));
            }
        };

        let event = s.event_ns;
        let arrival = s.arrival_ns;
        let lag_ns = arrival.saturating_sub(event).max(0);
        let lag_ms = u32::try_from(lag_ns / 1_000_000).unwrap_or(u32::MAX);
        let w = arrival.div_euclid(c.window_ns);
        let mut flags: u16 = 0;

        // Global budget for TOO_RAPID (ADR 6).
        if self.global_window != w {
            self.global_window = w;
            self.global_count = 0;
        }
        self.global_count += 1;
        if self.global_count > u64::from(c.global_budget) {
            flags |= flag::TOO_RAPID;
        }

        let st = &mut self.slots[idx];

        // Hazards 1 and 7: gaps between samples.
        if st.has_last {
            let gap = arrival.saturating_sub(st.last_arrival);
            if gap > c.missing_after_ns && !st.missing_reported {
                flags |= flag::MISSING;
            }
            let egap = event.saturating_sub(st.last_event);
            if egap > c.interval_ns.saturating_mul(c.infrequent_factor) {
                flags |= flag::TOO_INFREQUENT;
            }
        }
        st.missing_reported = false;

        // Hazard 5: out of order, by sequence number when present, else by event time.
        if s.seq != NO_SEQ {
            if st.last_seq != NO_SEQ && s.seq <= st.last_seq {
                flags |= flag::OUT_OF_ORDER;
            }
            if st.last_seq == NO_SEQ || s.seq > st.last_seq {
                st.last_seq = s.seq;
            }
        } else if st.has_last && event < st.last_event {
            flags |= flag::OUT_OF_ORDER;
        }
        if !st.has_last || event > st.last_event {
            st.last_event = event;
        }
        st.has_last = true;
        st.last_arrival = arrival;

        // Hazard 8: delay.
        if lag_ns > c.max_lag_ns {
            flags |= flag::DELAYED;
        }

        // Hazards 3 and 4: bounds, counter reset, non-finite values, step size.
        let v = s.value;
        if v.is_finite() {
            if v < c.min || v > c.max {
                flags |= flag::OVERFLOWED;
            }
            if s.kind == Kind::Counter && st.has_finite && v < st.last_finite {
                flags |= flag::OVERFLOWED;
            }
            if st.has_finite && (v - st.last_finite).abs() > c.max_step {
                flags |= flag::CORRUPTED;
            }
            st.last_finite = v;
            st.has_finite = true;
        } else {
            flags |= flag::CORRUPTED;
        }

        // Cold-path hazards are unknown once the cold verdict has expired (ADR 7, 8).
        if c.cold_required && event > c.cold_valid_until_ns {
            flags |= flag::UNCHECKED;
        }

        let dup = st.has_raw && v.to_bits() == st.last_raw.to_bits();
        st.last_raw = v;
        st.has_raw = true;

        // Spike ladder, windowed counts (ADR 6).
        let mut closed: Option<Record> = None;
        if st.window != w {
            st.window = w;
            st.win_count = 0;
            st.rung = st.rung.saturating_sub(1);
            if st.pending.n > 0 && st.pending.action == action::SUMMARISE {
                closed = Some(record_from(
                    s.series,
                    &st.pending,
                    st.pending.action,
                    st.rung,
                    c.version,
                ));
                st.pending = Pending::default();
            }
        }
        st.win_count += 1;
        let b = u64::from(c.budget);
        let target = if st.win_count <= b {
            0
        } else if st.win_count <= b.saturating_mul(4) {
            1
        } else if st.win_count <= b.saturating_mul(16) {
            2
        } else {
            3
        };
        if st.win_count > b {
            flags |= flag::TOO_RAPID;
        }
        if target > st.rung {
            st.rung = target;
        }
        let rung = st.rung;

        st.sample_ctr = st.sample_ctr.wrapping_add(1);
        let forced = flags & FORCE_MASK != 0;
        let emit_now = match rung {
            0 => true,
            1 => !(dup && !forced),
            2 => false,
            _ => {
                let keep = st.sample_ctr.wrapping_sub(1) % c.sample_keep == 0;
                keep || forced
            }
        };

        let act = action_for_rung(rung);
        let mut cur = Pending::single(v, arrival, flags, lag_ms, w);
        cur.action = act;

        if closed.is_some() || !emit_now {
            // Only one record per call: the sample joins the pending aggregate.
            st.pending.add(&cur);
            st.pending.action = act;
            st.pending.window = w;
            closed
        } else {
            let mut agg = st.pending;
            agg.add(&cur);
            st.pending = Pending::default();
            Some(record_from(s.series, &agg, act, rung, c.version))
        }
    }

    /// Advance stream time to `now_ns`. Emits a MISSING record for every series whose
    /// staleness deadline has passed (once per gap), and flushes aggregates whose window
    /// has ended. Records are appended to `out` in table order, which is deterministic.
    pub fn tick(&mut self, now_ns: i64, out: &mut Vec<Record>) {
        let c = self.cfg;
        let cur_w = now_ns.div_euclid(c.window_ns);
        for st in self.slots.iter_mut() {
            if !st.occupied {
                continue;
            }
            if st.has_last && !st.missing_reported {
                let deadline = st.last_arrival.saturating_add(c.missing_after_ns);
                if now_ns > deadline {
                    st.missing_reported = true;
                    out.push(Record {
                        series: st.key,
                        verdict: Verdict {
                            confidence: confidence_for(flag::MISSING),
                            action: action::PASS,
                            flags: flag::MISSING,
                            suppressed: 0,
                            lag_ms: 0,
                            format_version: FORMAT_VERSION,
                            rung: st.rung,
                            threshold_version: c.version,
                        },
                        count: 0,
                        sum: 0.0,
                        min: 0.0,
                        max: 0.0,
                        last: st.last_raw,
                        first_ns: deadline,
                        last_ns: deadline,
                    });
                }
            }
            if st.pending.n > 0 && st.pending.window < cur_w {
                out.push(record_from(
                    st.key,
                    &st.pending,
                    st.pending.action,
                    st.rung,
                    c.version,
                ));
                st.pending = Pending::default();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(series: u64, value: f64, event_ns: i64, arrival_ns: i64, seq: u64) -> Sample {
        Sample { series, kind: Kind::Gauge, value, event_ns, arrival_ns, seq }
    }

    fn cfg() -> Config {
        Config { cold_required: false, ..Config::default() }
    }

    #[test]
    fn verdict_is_sixteen_bytes_and_round_trips() {
        let v = Verdict {
            confidence: 7,
            action: 3,
            flags: 0x0A05,
            suppressed: 123_456,
            lag_ms: 99,
            format_version: 1,
            rung: 2,
            threshold_version: 513,
        };
        let b = v.to_bytes();
        assert_eq!(b.len(), 16);
        assert_eq!(Verdict::from_bytes(&b), v);
        assert_eq!(b[0], 7);
        assert_eq!(&b[2..4], &0x0A05u16.to_le_bytes());
        assert_eq!(b[12], 1);
        assert_eq!(b[13], 2);
    }

    #[test]
    fn confidence_is_saturating_penalty_sum() {
        assert_eq!(confidence_for(0), 255);
        assert_eq!(confidence_for(flag::MISSING), 55);
        assert_eq!(confidence_for(flag::MISSING | flag::OVERFLOWED), 0);
        assert_eq!(confidence_for(flag::SUMMARISED), 255);
    }

    #[test]
    fn clean_stream_passes_with_full_confidence() {
        let mut f = Filter::new(cfg());
        for i in 0..50i64 {
            let r = f.observe(&s(1, i as f64, i * 1_000_000_000, i * 1_000_000_000 + 1_000_000, i as u64)).unwrap();
            assert_eq!(r.verdict.flags, 0);
            assert_eq!(r.verdict.confidence, 255);
            assert_eq!(r.count, 1);
            assert_eq!(r.verdict.suppressed, 0);
            assert_eq!(r.verdict.action, action::PASS);
        }
    }

    #[test]
    fn missing_is_emitted_by_tick_once_per_gap() {
        let mut f = Filter::new(cfg());
        f.observe(&s(1, 1.0, 0, 0, 0));
        let mut out = Vec::new();
        f.tick(4_000_000_000, &mut out);
        assert!(out.is_empty());
        f.tick(6_000_000_000, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].verdict.flags, flag::MISSING);
        assert_eq!(out[0].first_ns, 5_000_000_000);
        out.clear();
        f.tick(9_000_000_000, &mut out);
        assert!(out.is_empty(), "missing is reported once per gap");
        // The next sample is judged normally, and does not repeat the flag.
        let r = f.observe(&s(1, 2.0, 10_000_000_000, 10_000_000_000, 1)).unwrap();
        assert_eq!(r.verdict.flags & flag::MISSING, 0);
    }

    #[test]
    fn late_sample_after_gap_flags_missing_when_tick_did_not_run() {
        let mut f = Filter::new(cfg());
        f.observe(&s(1, 1.0, 0, 0, 0));
        let r = f.observe(&s(1, 2.0, 20_000_000_000, 20_000_000_000, 1)).unwrap();
        assert_ne!(r.verdict.flags & flag::MISSING, 0);
        assert_ne!(r.verdict.flags & flag::TOO_INFREQUENT, 0);
    }

    #[test]
    fn overflow_bounds_and_counter_reset() {
        let mut c = cfg();
        c.min = 0.0;
        c.max = 1000.0;
        let mut f = Filter::new(c);
        let r = f.observe(&s(1, 2000.0, 0, 0, 0)).unwrap();
        assert_ne!(r.verdict.flags & flag::OVERFLOWED, 0);
        let counter = |v: f64, e: i64, seq: u64| Sample { series: 2, kind: Kind::Counter, value: v, event_ns: e, arrival_ns: e, seq };
        f.observe(&counter(100.0, 1_000_000_000, 0));
        let r = f.observe(&counter(5.0, 2_000_000_000, 1)).unwrap();
        assert_ne!(r.verdict.flags & flag::OVERFLOWED, 0, "counter decrease is a reset");
    }

    #[test]
    fn non_finite_and_step_are_corrupted() {
        let mut c = cfg();
        c.max_step = 10.0;
        let mut f = Filter::new(c);
        f.observe(&s(1, 1.0, 0, 0, 0));
        let r = f.observe(&s(1, f64::NAN, 1, 1, 1)).unwrap();
        assert_ne!(r.verdict.flags & flag::CORRUPTED, 0);
        let r = f.observe(&s(1, 50.0, 2, 2, 2)).unwrap();
        assert_ne!(r.verdict.flags & flag::CORRUPTED, 0, "step from last finite value 1.0 to 50.0");
    }

    #[test]
    fn out_of_order_by_sequence_and_event_time() {
        let mut f = Filter::new(cfg());
        f.observe(&s(1, 1.0, 1_000, 1_000, 5));
        let r = f.observe(&s(1, 1.0, 2_000, 2_000, 4)).unwrap();
        assert_ne!(r.verdict.flags & flag::OUT_OF_ORDER, 0);
        let mut g = Filter::new(cfg());
        g.observe(&s(1, 1.0, 1_000, 1_000, NO_SEQ));
        let r = g.observe(&s(1, 1.0, 500, 2_000, NO_SEQ)).unwrap();
        assert_ne!(r.verdict.flags & flag::OUT_OF_ORDER, 0);
    }

    #[test]
    fn delayed_when_lag_exceeds_limit() {
        let mut f = Filter::new(cfg());
        let r = f.observe(&s(1, 1.0, 0, 6_000_000_000, 0)).unwrap();
        assert_ne!(r.verdict.flags & flag::DELAYED, 0);
        assert_eq!(r.verdict.lag_ms, 6000);
    }

    #[test]
    fn spike_ladder_steps_down_and_counts_stay_exact() {
        let mut c = cfg();
        c.budget = 2;
        c.sample_keep = 4;
        let mut f = Filter::new(c);
        let mut emitted: Vec<Record> = Vec::new();
        // 40 identical values within one window: rung climbs to dedup, summarise, sample.
        for i in 0..40u64 {
            let t = 100 + i as i64;
            if let Some(r) = f.observe(&s(7, 5.0, t, t, i)) {
                emitted.push(r);
            }
        }
        let mut out = Vec::new();
        f.tick(10_000_000_000, &mut out);
        emitted.extend(out);
        let total: u64 = emitted.iter().map(|r| r.count).sum();
        assert_eq!(total, 40, "every sample is accounted for");
        let max_rung = emitted.iter().map(|r| r.verdict.rung).max().unwrap();
        assert_eq!(max_rung, 3);
        assert!(emitted.iter().any(|r| r.verdict.flags & flag::TOO_RAPID != 0));
        assert!(emitted.iter().any(|r| r.verdict.flags & flag::SUMMARISED != 0));
        for r in &emitted {
            assert_eq!(r.verdict.suppressed as u64, r.count.saturating_sub(1));
        }
    }

    #[test]
    fn ladder_deescalates_at_most_one_rung_per_window() {
        let mut c = cfg();
        c.budget = 1;
        let mut f = Filter::new(c);
        for i in 0..20u64 {
            f.observe(&s(3, 1.0, i as i64, i as i64, i));
        }
        assert_eq!(f.slots[f.find_existing(3)].rung, 3);
        f.observe(&s(3, 1.0, 1_000_000_000, 1_000_000_000, 100));
        assert_eq!(f.slots[f.find_existing(3)].rung, 2);
        f.observe(&s(3, 1.0, 2_000_000_000, 2_000_000_000, 101));
        assert_eq!(f.slots[f.find_existing(3)].rung, 1);
    }

    #[test]
    fn global_budget_marks_every_series_too_rapid() {
        let mut c = cfg();
        c.global_budget = 3;
        let mut f = Filter::new(c);
        let mut flagged = 0;
        for series in 0..6u64 {
            let r = f.observe(&s(series, 1.0, 0, 0, 0)).unwrap();
            if r.verdict.flags & flag::TOO_RAPID != 0 {
                flagged += 1;
            }
        }
        assert_eq!(flagged, 3);
    }

    #[test]
    fn cardinality_cap_passes_unchecked_and_counts() {
        let mut c = cfg();
        c.max_series = 2;
        let mut f = Filter::new(c);
        f.observe(&s(1, 1.0, 0, 0, 0));
        f.observe(&s(2, 1.0, 0, 0, 0));
        let r = f.observe(&s(3, 1.0, 0, 0, 0)).unwrap();
        assert_eq!(r.verdict.flags, flag::UNCHECKED);
        assert_eq!(f.unchecked_samples(), 1);
        assert_eq!(f.series_count(), 2);
    }

    #[test]
    fn expired_cold_verdict_is_unchecked_but_does_not_force_output() {
        let mut c = cfg();
        c.cold_required = true;
        c.cold_valid_until_ns = 0;
        c.budget = 1;
        let mut f = Filter::new(c);
        let r = f.observe(&s(1, 1.0, 10, 10, 0)).unwrap();
        assert_ne!(r.verdict.flags & flag::UNCHECKED, 0);
        // Repeated identical value at rung 1: UNCHECKED alone must not force emission.
        f.observe(&s(1, 1.0, 11, 11, 1));
        assert!(f.observe(&s(1, 1.0, 12, 12, 2)).is_none());
    }

    #[test]
    fn identical_stream_gives_identical_output() {
        let run = || {
            let mut f = Filter::new(cfg());
            let mut out = Vec::new();
            for i in 0..200u64 {
                let v = ((i * 7919) % 13) as f64;
                if let Some(r) = f.observe(&s(i % 3, v, i as i64 * 10_000_000, i as i64 * 10_000_000 + 5, i / 3)) {
                    out.push(r);
                }
            }
            f.tick(1_000_000_000_000, &mut out);
            out
        };
        assert_eq!(run(), run());
    }

    impl Filter {
        fn find_existing(&self, key: u64) -> usize {
            let mut i = (mix(key) as usize) & self.mask;
            loop {
                if self.slots[i].occupied && self.slots[i].key == key {
                    return i;
                }
                i = (i + 1) & self.mask;
            }
        }
    }
}

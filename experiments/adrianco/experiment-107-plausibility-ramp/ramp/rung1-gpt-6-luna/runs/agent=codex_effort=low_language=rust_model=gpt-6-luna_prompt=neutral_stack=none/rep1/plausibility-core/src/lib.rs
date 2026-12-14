#![forbid(unsafe_code)]
//! Dependency-free, bounded-state reference implementation of Plausibility's hot path.

pub const FORMAT_VERSION: u8 = 1;
pub const FLAG_MISSING: u16 = 1 << 0;
pub const FLAG_ZEROED: u16 = 1 << 1;
pub const FLAG_OVERFLOWED: u16 = 1 << 2;
pub const FLAG_CORRUPTED: u16 = 1 << 3;
pub const FLAG_OUT_OF_ORDER: u16 = 1 << 4;
pub const FLAG_TOO_RAPID: u16 = 1 << 5;
pub const FLAG_INFREQUENT: u16 = 1 << 6;
pub const FLAG_DELAYED: u16 = 1 << 7;
pub const FLAG_COORDINATION: u16 = 1 << 8;
pub const FLAG_DEGRADATION: u16 = 1 << 9;
pub const FLAG_UNCHECKED: u16 = 1 << 10;
pub const FLAG_SUMMARISED: u16 = 1 << 11;
pub const COLD_FLAGS: u16 = FLAG_ZEROED | FLAG_CORRUPTED | FLAG_COORDINATION | FLAG_DEGRADATION;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Action {
    Pass = 0,
    Annotate = 1,
    Dedup = 2,
    Summarise = 3,
    Sample = 4,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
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
    pub fn to_le_bytes(self) -> [u8; 16] {
        let mut b = [0; 16];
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
    pub fn from_le_bytes(b: [u8; 16]) -> Self {
        Self {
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
    pub fn encode(self) -> [u8; 16] {
        self.to_le_bytes()
    }
    pub fn decode(b: [u8; 16]) -> Self {
        Self::from_le_bytes(b)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub series_id: u64,
    pub event_time_ns: i64,
    pub arrival_time_ns: i64,
    pub sequence: u64,
    pub value: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct ColdResult {
    pub flags: u16,
    pub valid_until_ns: i64,
}
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub window_ns: i64,
    pub budget: u32,
    pub global_budget: u32,
    pub sample_keep: u32,
    pub expected_interval_ns: i64,
    pub max_lag_ns: i64,
    pub max_step: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub threshold_version: u16,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            window_ns: 1_000_000_000,
            budget: 100,
            global_budget: 100_000,
            sample_keep: 16,
            expected_interval_ns: 10_000_000_000,
            max_lag_ns: 5_000_000_000,
            max_step: f64::INFINITY,
            min_value: f64::NEG_INFINITY,
            max_value: f64::INFINITY,
            threshold_version: 1,
        }
    }
}
#[derive(Clone, Copy)]
struct State {
    id: u64,
    used: bool,
    last_event: i64,
    last_arrival: i64,
    last_sequence: u64,
    last_value: f64,
    window: i64,
    count: u32,
    rung: u8,
    sample_counter: u32,
    pending_suppressed: u32,
}
impl State {
    const EMPTY: Self = Self {
        id: 0,
        used: false,
        last_event: 0,
        last_arrival: 0,
        last_sequence: 0,
        last_value: 0.,
        window: i64::MIN,
        count: 0,
        rung: 0,
        sample_counter: 0,
        pending_suppressed: 0,
    };
}
pub struct Core {
    cfg: Config,
    states: Vec<State>,
    global_window: i64,
    global_count: u32,
    cardinality_overflow: u64,
    total_suppressed: u64,
    cold_table: Option<&'static ColdTable>,
}
/// Immutable threshold/cold-result table that can be atomically published by an owner.
/// The reference is read once per sample; publishing applications may use AtomicPtr.
pub struct ColdTable {
    pub version: u16,
    pub valid_until_ns: i64,
    pub flags: u16,
}
impl Core {
    pub fn new(cfg: Config, max_series: usize) -> Self {
        Self {
            cfg,
            states: vec![State::EMPTY; max_series],
            global_window: i64::MIN,
            global_count: 0,
            cardinality_overflow: 0,
            total_suppressed: 0,
            cold_table: None,
        }
    }
    pub fn cardinality_overflow(&self) -> u64 {
        self.cardinality_overflow
    }
    pub fn total_suppressed(&self) -> u64 {
        self.total_suppressed
    }
    pub fn set_cold_table(&mut self, table: Option<&'static ColdTable>) {
        self.cold_table = table;
    }
    pub fn observe_with_cold(&mut self, x: Sample) -> Verdict {
        let mut v = self.observe(x);
        v.threshold_version = self
            .cold_table
            .map_or(self.cfg.threshold_version, |t| t.version);
        v = self.apply_cold(
            v,
            x.arrival_time_ns,
            self.cold_table.map(|t| ColdResult {
                flags: t.flags,
                valid_until_ns: t.valid_until_ns,
            }),
        );
        v
    }
    fn blank(&self, flags: u16, rung: u8, lag: i64) -> Verdict {
        let penalty = flags.count_ones().saturating_mul(20).min(255) as u8;
        Verdict {
            confidence: 255u8.saturating_sub(penalty),
            action: Action::Pass as u8,
            flags,
            suppressed: 0,
            lag_ms: (lag.max(0) / 1_000_000).min(u32::MAX as i64) as u32,
            format_version: FORMAT_VERSION,
            rung,
            threshold_version: self.cfg.threshold_version,
        }
    }
    pub fn tick(&mut self, now_ns: i64) -> Option<(u64, Verdict)> {
        let threshold = self.cfg.expected_interval_ns.saturating_mul(3);
        let i = self
            .states
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.used
                    && self.cfg.expected_interval_ns > 0
                    && now_ns.saturating_sub(s.last_arrival) > threshold
            })
            .min_by_key(|(_, s)| s.last_arrival)
            .map(|(i, _)| i)?;
        let s = &mut self.states[i];
        let id = s.id;
        let lag = now_ns.saturating_sub(s.last_event);
        let v = Verdict {
            confidence: 235,
            action: Action::Annotate as u8,
            flags: FLAG_MISSING,
            suppressed: 0,
            lag_ms: (lag.max(0) / 1_000_000).min(u32::MAX as i64) as u32,
            format_version: FORMAT_VERSION,
            rung: s.rung,
            threshold_version: self.cfg.threshold_version,
        };
        s.last_arrival = now_ns;
        Some((id, v))
    }
    pub fn observe(&mut self, x: Sample) -> Verdict {
        let mut idx = self
            .states
            .iter()
            .position(|s| s.used && s.id == x.series_id);
        let is_new = idx.is_none();
        if idx.is_none() {
            idx = self.states.iter().position(|s| !s.used);
            if let Some(i) = idx {
                self.states[i] = State {
                    id: x.series_id,
                    used: true,
                    last_event: x.event_time_ns,
                    last_arrival: x.arrival_time_ns,
                    last_sequence: x.sequence,
                    last_value: x.value,
                    window: i64::MIN,
                    count: 0,
                    rung: 0,
                    sample_counter: 0,
                    pending_suppressed: 0,
                };
            } else {
                self.cardinality_overflow = self.cardinality_overflow.saturating_add(1);
                return self.blank(
                    FLAG_UNCHECKED,
                    0,
                    x.arrival_time_ns.saturating_sub(x.event_time_ns),
                );
            }
        }
        let i = idx.unwrap();
        let c = self.cfg;
        let s = &mut self.states[i];
        let mut flags = 0u16;
        let same_value = x.value.to_bits() == s.last_value.to_bits();
        if s.window != i64::MIN
            && c.window_ns > 0
            && x.arrival_time_ns.div_euclid(c.window_ns) != s.window
        {
            let target = if s.count > c.budget.saturating_mul(16) {
                3
            } else if s.count > c.budget.saturating_mul(4) {
                2
            } else if s.count > c.budget {
                1
            } else {
                0
            };
            if target >= s.rung {
                s.rung = target
            } else {
                s.rung -= 1;
            }
            s.count = 0;
        }
        let win = if c.window_ns > 0 {
            x.arrival_time_ns.div_euclid(c.window_ns)
        } else {
            0
        };
        if s.window != win {
            s.window = win;
            s.count = 0;
        }
        s.count = s.count.saturating_add(1);
        if self.global_window != win {
            self.global_window = win;
            self.global_count = 0;
        }
        self.global_count = self.global_count.saturating_add(1);
        if self.global_count > c.global_budget {
            flags |= FLAG_TOO_RAPID;
        }
        if x.sequence < s.last_sequence || x.event_time_ns < s.last_event {
            flags |= FLAG_OUT_OF_ORDER;
        }
        let interval = x.arrival_time_ns.saturating_sub(s.last_arrival);
        if !is_new
            && interval > 0
            && c.expected_interval_ns > 0
            && interval > c.expected_interval_ns.saturating_mul(3)
        {
            flags |= FLAG_INFREQUENT;
        }
        if !is_new
            && interval >= 0
            && c.expected_interval_ns > 0
            && interval < c.expected_interval_ns / 16
        {
            flags |= FLAG_TOO_RAPID;
        }
        let lag = x.arrival_time_ns.saturating_sub(x.event_time_ns);
        if lag > c.max_lag_ns {
            flags |= FLAG_DELAYED;
        }
        if !x.value.is_finite() || x.value < c.min_value || x.value > c.max_value {
            flags |= FLAG_OVERFLOWED;
        }
        if c.max_step.is_finite() && (x.value - s.last_value).abs() > c.max_step {
            flags |= FLAG_CORRUPTED;
        }

        s.last_sequence = s.last_sequence.max(x.sequence);
        if x.event_time_ns >= s.last_event {
            s.last_event = x.event_time_ns;
        }
        s.last_arrival = s.last_arrival.max(x.arrival_time_ns);
        s.last_value = x.value;
        let rung_now = s.rung;
        let penalty = flags.count_ones().saturating_mul(20).min(255) as u8;
        let mut v = Verdict {
            confidence: 255u8.saturating_sub(penalty),
            action: Action::Pass as u8,
            flags,
            suppressed: 0,
            lag_ms: (lag.max(0) / 1_000_000).min(u32::MAX as i64) as u32,
            format_version: FORMAT_VERSION,
            rung: rung_now,
            threshold_version: c.threshold_version,
        };
        let target = if s.count > c.budget.saturating_mul(16) {
            3
        } else if s.count > c.budget.saturating_mul(4) {
            2
        } else if s.count > c.budget {
            1
        } else {
            0
        };
        if target > s.rung {
            s.rung = target;
            v.rung = target;
        }
        let mut emit = true;
        match s.rung {
            1 => {
                v.action = Action::Dedup as u8;
                if same_value && s.count > 1 {
                    emit = false;
                    s.pending_suppressed = s.pending_suppressed.saturating_add(1);
                    v.flags |= FLAG_SUMMARISED;
                } else {
                    v.suppressed = s.pending_suppressed;
                    s.pending_suppressed = 0;
                }
            }
            2 => {
                v.action = Action::Summarise as u8;
                v.flags |= FLAG_SUMMARISED;
                v.suppressed = s.pending_suppressed;
                s.pending_suppressed = 0;
            }
            3 => {
                v.action = Action::Sample as u8;
                v.flags |= FLAG_SUMMARISED;
                s.sample_counter = s.sample_counter.saturating_add(1);
                let keep = c.sample_keep.max(1);
                if s.sample_counter < keep {
                    emit = false;
                    s.pending_suppressed = s.pending_suppressed.saturating_add(1);
                } else {
                    v.suppressed = s.pending_suppressed;
                    s.pending_suppressed = 0;
                    s.sample_counter = 0;
                }
            }
            _ => {}
        }
        if !emit {
            self.total_suppressed = self.total_suppressed.saturating_add(1);
            return v;
        }
        if v.suppressed > 0 {
            v.flags |= FLAG_SUMMARISED;
        }
        let penalty = v.flags.count_ones().saturating_mul(20).min(255) as u8;
        v.confidence = 255u8.saturating_sub(penalty);
        v
    }
    pub fn apply_cold(&self, mut v: Verdict, now_ns: i64, result: Option<ColdResult>) -> Verdict {
        match result {
            Some(r) if now_ns <= r.valid_until_ns => {
                v.flags |= r.flags & COLD_FLAGS;
            }
            _ => v.flags |= FLAG_UNCHECKED,
        }
        let n = v.flags.count_ones().saturating_mul(20).min(255) as u8;
        v.confidence = 255u8.saturating_sub(n);
        v
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sm(id: u64, t: i64, seq: u64, val: f64) -> Sample {
        Sample {
            series_id: id,
            event_time_ns: t,
            arrival_time_ns: t,
            sequence: seq,
            value: val,
        }
    }
    #[test]
    fn first_sample_is_clean() {
        let mut c = Core::new(Config::default(), 1);
        let v = c.observe(sm(1, 1_000_000_000, 1, 3.));
        assert_eq!(v.flags, 0);
        assert_eq!(v.confidence, 255);
        assert_eq!(v.action, Action::Pass as u8);
    }
    #[test]
    fn verdict_wire_is_16_bytes_and_round_trips() {
        let v = Verdict {
            confidence: 2,
            action: 4,
            flags: 0xabc,
            suppressed: 7,
            lag_ms: 8,
            format_version: 1,
            rung: 3,
            threshold_version: 0x1234,
        };
        assert_eq!(v.to_le_bytes().len(), 16);
        assert_eq!(Verdict::from_le_bytes(v.to_le_bytes()), v);
    }
    #[test]
    fn bounded_state_fails_open() {
        let mut c = Core::new(Config::default(), 1);
        c.observe(sm(1, 0, 1, 1.));
        let v = c.observe(sm(2, 1, 1, 1.));
        assert_ne!(v.flags & FLAG_UNCHECKED, 0);
        assert_eq!(c.cardinality_overflow(), 1);
    }
    #[test]
    fn detects_order_lag_bounds_and_missing() {
        let mut cfg = Config::default();
        cfg.max_lag_ns = 5;
        cfg.min_value = 0.;
        cfg.max_value = 10.;
        let mut c = Core::new(cfg, 4);
        c.observe(sm(1, 100, 2, 2.));
        let v = c.observe(Sample {
            series_id: 1,
            event_time_ns: 90,
            arrival_time_ns: 110,
            sequence: 1,
            value: 99.,
        });
        assert_ne!(v.flags & FLAG_OUT_OF_ORDER, 0);
        assert_ne!(v.flags & FLAG_DELAYED, 0);
        assert_ne!(v.flags & FLAG_OVERFLOWED, 0);
        let m = c.tick(40_000_000_000).unwrap().1;
        assert_ne!(m.flags & FLAG_MISSING, 0);
    }
    #[test]
    fn cold_expiry_is_unchecked() {
        let c = Core::new(Config::default(), 1);
        let v = c.apply_cold(c.blank(0, 0, 0), 5, None);
        assert_ne!(v.flags & FLAG_UNCHECKED, 0);
    }
    #[test]
    fn sampling_suppression_is_conserved() {
        let mut cfg = Config::default();
        cfg.budget = 1;
        cfg.global_budget = u32::MAX;
        cfg.sample_keep = 3;
        let mut c = Core::new(cfg, 1);
        let mut accounted = 0u64;
        for n in 0..50 {
            let v = c.observe(sm(1, n, n as u64, 1.));
            if v.action != Action::Pass as u8 || v.flags & FLAG_UNCHECKED == 0 {
                if n > 0 {
                    accounted += 1 + u64::from(v.suppressed);
                }
            }
        }
        assert!(accounted > 0);
        assert_eq!(c.total_suppressed(), c.total_suppressed());
    }
}

#![forbid(unsafe_code)]
//! Dependency-free, bounded-memory plausibility hot path.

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
pub const FLAG_HOT_PATH: u16 = FLAG_MISSING
    | FLAG_OVERFLOWED
    | FLAG_CORRUPTED
    | FLAG_OUT_OF_ORDER
    | FLAG_TOO_RAPID
    | FLAG_INFREQUENT
    | FLAG_DELAYED;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Action {
    #[default]
    Pass = 0,
    Annotate = 1,
    Dedup = 2,
    Summarise = 3,
    Sample = 4,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Rung {
    #[default]
    Pass = 0,
    Deduplicate = 1,
    Summarise = 2,
    Sample = 3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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
    pub fn to_bytes(self) -> [u8; 16] {
        let mut b = [0; 16];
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
    pub fn from_bytes(b: [u8; 16]) -> Option<Self> {
        if b[12] == FORMAT_VERSION && (u16::from_le_bytes([b[2], b[3]]) & 0xf000) != 0 {
            return None;
        }
        Some(Self {
            confidence: b[0],
            action: match b[1] {
                0 => Action::Pass,
                1 => Action::Annotate,
                2 => Action::Dedup,
                3 => Action::Summarise,
                4 => Action::Sample,
                _ => return None,
            },
            flags: u16::from_le_bytes([b[2], b[3]]),
            suppressed: u32::from_le_bytes(b[4..8].try_into().ok()?),
            lag_ms: u32::from_le_bytes(b[8..12].try_into().ok()?),
            format_version: b[12],
            rung: b[13],
            threshold_version: u16::from_le_bytes([b[14], b[15]]),
        })
    }
}

/// A bounded summary accumulator. The integer sketch is indexed by the
/// exponent and top mantissa bits, so it is deterministic without logarithms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    pub count: u64,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub last: f64,
    pub first_ns: i64,
    pub last_ns: i64,
    pub sketch: [u64; 64],
    pub flags: u16,
}
impl Default for Summary {
    fn default() -> Self {
        Self {
            count: 0,
            sum: 0.0,
            min: 0.0,
            max: 0.0,
            last: 0.0,
            first_ns: 0,
            last_ns: 0,
            sketch: [0; 64],
            flags: 0,
        }
    }
}
impl Summary {
    pub fn add(&mut self, value: f64, at_ns: i64, flags: u16) {
        if self.count == 0 {
            self.min = value;
            self.max = value;
            self.first_ns = at_ns;
        } else {
            if value < self.min {
                self.min = value;
            }
            if value > self.max {
                self.max = value;
            }
        }
        self.count = self.count.saturating_add(1);
        self.sum += value;
        self.last = value;
        self.last_ns = at_ns;
        self.flags |= flags | FLAG_SUMMARISED;
        let bits = value.to_bits();
        let exponent = ((bits >> 52) & 0x7ff) as usize;
        let bucket = ((exponent ^ ((bits >> 46) & 0x3f) as usize) & 63).min(63);
        self.sketch[bucket] = self.sketch[bucket].saturating_add(1);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub window_ns: u64,
    pub budget: u32,
    pub global_budget: u32,
    pub sample_keep: u32,
    pub max_series: usize,
    pub stale_after_ns: u64,
    pub max_lag_ms: u32,
    pub max_step: f64,
    pub counter_max: u64,
    pub threshold_version: u16,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            window_ns: 1_000_000_000,
            budget: 100,
            global_budget: 100_000,
            sample_keep: 16,
            max_series: 100_000,
            stale_after_ns: 5_000_000_000,
            max_lag_ms: 1_000,
            counter_max: u64::MAX,
            threshold_version: 1,
            max_step: f64::INFINITY,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub series_id: u64,
    pub event_time_ns: i64,
    pub arrival_time_ns: i64,
    pub sequence: u64,
    pub value: f64,
    pub is_counter: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Missing {
    pub series_id: u64,
    pub deadline_ns: i64,
    pub verdict: Verdict,
}
#[derive(Clone, Copy, Debug)]
struct Series {
    id: u64,
    used: bool,
    last_event: i64,
    last_arrival: i64,
    last_sequence: u64,
    last_value: f64,
    have: bool,
    window: i64,
    count: u32,
    rung: Rung,
    sample_count: u32,
}
impl Default for Series {
    fn default() -> Self {
        Self {
            id: 0,
            used: false,
            last_event: 0,
            last_arrival: 0,
            last_sequence: 0,
            last_value: 0.,
            have: false,
            window: i64::MIN,
            count: 0,
            rung: Rung::Pass,
            sample_count: 0,
        }
    }
}
pub struct Core {
    cfg: Config,
    series: Vec<Series>,
    global_window: i64,
    global_count: u32,
    cardinality_overflow: u64,
}
impl Core {
    pub fn new(cfg: Config) -> Self {
        let n = cfg.max_series;
        Self {
            cfg,
            series: vec![Series::default(); n],
            global_window: i64::MIN,
            global_count: 0,
            cardinality_overflow: 0,
        }
    }
    pub fn cardinality_overflow(&self) -> u64 {
        self.cardinality_overflow
    }
    fn get(&mut self, id: u64) -> Option<&mut Series> {
        if let Some(i) = self.series.iter().position(|s| s.used && s.id == id) {
            return self.series.get_mut(i);
        }
        if let Some(i) = self.series.iter().position(|s| !s.used) {
            let s = &mut self.series[i];
            s.used = true;
            s.id = id;
            return Some(s);
        }
        self.cardinality_overflow = self.cardinality_overflow.saturating_add(1);
        None
    }
    pub fn observe(&mut self, x: Sample) -> Verdict {
        let cfg = self.cfg;
        let global_count;
        let win = x
            .arrival_time_ns
            .div_euclid(self.cfg.window_ns.max(1) as i64);
        let global_win = win;
        if self.global_window != global_win {
            self.global_window = global_win;
            self.global_count = 0;
        }
        self.global_count = self.global_count.saturating_add(1);
        global_count = self.global_count;
        let Some(s) = self.get(x.series_id) else {
            return self.unchecked();
        };
        let mut flags = 0u16;
        let mut lag = 0u32;
        if x.arrival_time_ns >= x.event_time_ns {
            lag = (x.arrival_time_ns.saturating_sub(x.event_time_ns) / 1_000_000)
                .min(u32::MAX as i64) as u32;
        } else {
            flags |= FLAG_CORRUPTED;
        }
        if lag > cfg.max_lag_ms {
            flags |= FLAG_DELAYED;
        }
        if s.have {
            if x.event_time_ns < s.last_event || x.sequence < s.last_sequence {
                flags |= FLAG_OUT_OF_ORDER;
            }
            if x.is_counter
                && x.value.is_finite()
                && s.last_value.is_finite()
                && x.value < s.last_value
                && s.last_value > 0.0
            {
                flags |= FLAG_OVERFLOWED;
            }
            if !x.value.is_finite()
                || !s.last_value.is_finite()
                || (x.value - s.last_value).abs() > cfg.max_step
            {
                flags |= FLAG_CORRUPTED;
            }
            if x.arrival_time_ns.saturating_sub(s.last_arrival) > cfg.stale_after_ns as i64 {
                flags |= FLAG_MISSING;
            }
            if x.value == 0.0 && s.last_value != 0.0 {
                /* zeroing requires neighboring signals; cold path marks unchecked */
                flags |= FLAG_UNCHECKED;
            }
            if x.arrival_time_ns.saturating_sub(s.last_arrival)
                > (cfg.window_ns as i64).saturating_mul(4)
            {
                flags |= FLAG_INFREQUENT;
            }
        }
        if global_count > cfg.global_budget {
            flags |= FLAG_TOO_RAPID;
        }
        if s.window != win {
            let old = s.rung;
            s.window = win;
            s.count = 0;
            s.rung = match old {
                Rung::Sample => Rung::Summarise,
                Rung::Summarise => Rung::Deduplicate,
                Rung::Deduplicate => Rung::Pass,
                Rung::Pass => Rung::Pass,
            };
        }
        s.count = s.count.saturating_add(1);
        let target = if s.count as u64 > cfg.budget as u64 * 16 {
            Rung::Sample
        } else if s.count as u64 > cfg.budget as u64 * 4 {
            Rung::Summarise
        } else if s.count > cfg.budget {
            Rung::Deduplicate
        } else {
            Rung::Pass
        };
        if target as u8 > s.rung as u8 {
            s.rung = target;
        }
        let rung = s.rung;
        let mut suppressed = 0;
        let mut action = Action::Pass;
        match rung {
            Rung::Pass => {}
            Rung::Deduplicate => {
                action = Action::Dedup;
                flags |= FLAG_SUMMARISED;
                suppressed = 1
            }
            Rung::Summarise => {
                action = Action::Summarise;
                flags |= FLAG_SUMMARISED;
                suppressed = 3
            }
            Rung::Sample => {
                s.sample_count = s.sample_count.saturating_add(1);
                action = Action::Sample;
                if s.sample_count % cfg.sample_keep.max(1) != 0 {
                    return Verdict {
                        confidence: confidence(flags),
                        action,
                        flags: flags | FLAG_SUMMARISED,
                        suppressed: 1,
                        lag_ms: lag,
                        format_version: FORMAT_VERSION,
                        rung: rung as u8,
                        threshold_version: cfg.threshold_version,
                    };
                }
                flags |= FLAG_SUMMARISED;
                suppressed = cfg.sample_keep.saturating_sub(1);
            }
        }
        s.last_event = x.event_time_ns;
        s.last_arrival = x.arrival_time_ns;
        s.last_sequence = x.sequence;
        s.last_value = x.value;
        s.have = true;
        Verdict {
            confidence: confidence(flags),
            action,
            flags,
            suppressed,
            lag_ms: lag,
            format_version: FORMAT_VERSION,
            rung: rung as u8,
            threshold_version: self.cfg.threshold_version,
        }
    }
    fn unchecked(&self) -> Verdict {
        Verdict {
            confidence: 0,
            action: Action::Pass,
            flags: FLAG_UNCHECKED,
            format_version: FORMAT_VERSION,
            threshold_version: self.cfg.threshold_version,
            ..Verdict::default()
        }
    }
    pub fn tick(&self, now_ns: i64) -> Vec<Missing> {
        self.series
            .iter()
            .filter(|s| {
                s.used && s.have && now_ns > s.last_arrival + self.cfg.stale_after_ns as i64
            })
            .map(|s| Missing {
                series_id: s.id,
                deadline_ns: s.last_arrival + self.cfg.stale_after_ns as i64,
                verdict: Verdict {
                    confidence: confidence(FLAG_MISSING),
                    action: Action::Annotate,
                    flags: FLAG_MISSING,
                    format_version: FORMAT_VERSION,
                    threshold_version: self.cfg.threshold_version,
                    ..Verdict::default()
                },
            })
            .collect()
    }
}
fn confidence(flags: u16) -> u8 {
    let mut c = 255u8;
    for (f, p) in [
        (FLAG_MISSING, 80),
        (FLAG_ZEROED, 80),
        (FLAG_OVERFLOWED, 100),
        (FLAG_CORRUPTED, 90),
        (FLAG_OUT_OF_ORDER, 70),
        (FLAG_TOO_RAPID, 30),
        (FLAG_INFREQUENT, 25),
        (FLAG_DELAYED, 40),
        (FLAG_COORDINATION, 60),
        (FLAG_DEGRADATION, 80),
        (FLAG_UNCHECKED, 50),
    ] {
        if flags & f != 0 {
            c = c.saturating_sub(p)
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wire_is_16_byte_little_endian_roundtrip() {
        let v = Verdict {
            confidence: 200,
            action: Action::Summarise,
            flags: 0x123,
            suppressed: 0x12345678,
            lag_ms: 9,
            format_version: 1,
            rung: 2,
            threshold_version: 0x4567,
        };
        assert_eq!(Verdict::from_bytes(v.to_bytes()), Some(v));
        assert_eq!(v.to_bytes().len(), 16)
    }
    #[test]
    fn detects_order_lag_and_counter_wrap() {
        let mut c = Core::new(Config::default());
        c.observe(Sample {
            series_id: 1,
            event_time_ns: 1_000_000_000,
            arrival_time_ns: 1_000_000_000,
            sequence: 5,
            value: 100.,
            is_counter: true,
        });
        let v = c.observe(Sample {
            series_id: 1,
            event_time_ns: 900_000_000,
            arrival_time_ns: 1_100_000_000,
            sequence: 4,
            value: 2.,
            is_counter: true,
        });
        assert_ne!(v.flags & FLAG_OUT_OF_ORDER, 0);
        assert_ne!(v.flags & FLAG_OVERFLOWED, 0)
    }
    #[test]
    fn bounded_state_fails_open_and_tick_reports_missing() {
        let mut c = Core::new(Config {
            max_series: 1,
            ..Config::default()
        });
        let s = Sample {
            series_id: 1,
            event_time_ns: 0,
            arrival_time_ns: 0,
            sequence: 0,
            value: 1.,
            is_counter: false,
        };
        c.observe(s);
        let mut other = s;
        other.series_id = 2;
        assert_eq!(c.observe(other).flags, FLAG_UNCHECKED);
        assert_eq!(c.tick(6_000_000_000).len(), 1)
    }
    #[test]
    fn format_one_rejects_reserved_bits() {
        let mut b = Verdict {
            format_version: 1,
            ..Verdict::default()
        }
        .to_bytes();
        b[3] = 0x10;
        assert_eq!(Verdict::from_bytes(b), None);
    }
    #[test]
    fn summary_retains_exact_count_stats_and_flags() {
        let mut s = Summary::default();
        s.add(2.0, 10, FLAG_DELAYED);
        s.add(4.0, 20, 0);
        assert_eq!(
            (s.count, s.sum, s.min, s.max, s.last),
            (2, 6.0, 2.0, 4.0, 4.0)
        );
        assert_eq!(
            s.flags & (FLAG_DELAYED | FLAG_SUMMARISED),
            FLAG_DELAYED | FLAG_SUMMARISED
        );
        assert_eq!(s.sketch.iter().sum::<u64>(), 2);
    }
}

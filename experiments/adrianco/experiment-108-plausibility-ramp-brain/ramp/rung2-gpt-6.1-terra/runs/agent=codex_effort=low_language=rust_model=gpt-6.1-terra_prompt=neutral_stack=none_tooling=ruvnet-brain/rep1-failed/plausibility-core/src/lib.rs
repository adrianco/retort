//! Dependency-free, bounded-state telemetry checks.
pub const MISSING: u16 = 1 << 0;
pub const ZEROED: u16 = 1 << 1;
pub const OVERFLOW: u16 = 1 << 2;
pub const CORRUPT: u16 = 1 << 3;
pub const OUT_OF_ORDER: u16 = 1 << 4;
pub const TOO_RAPID: u16 = 1 << 5;
pub const INFREQUENT: u16 = 1 << 6;
pub const DELAYED: u16 = 1 << 7;
pub const COORDINATION: u16 = 1 << 8;
pub const DEGRADATION: u16 = 1 << 9;
pub const UNCHECKED: u16 = 1 << 10;
pub const SUMMARISED: u16 = 1 << 11;
const HAZARDS: u16 = (1 << 10) - 1;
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
    pub fn new(flags: u16, lag_ms: u32, rung: u8, version: u16) -> Self {
        let flags = flags & 0x0fff;
        Self {
            confidence: 255u8.saturating_sub(((flags & HAZARDS).count_ones() * 32).min(255) as u8),
            action: if flags & HAZARDS != 0 { 1 } else { 0 },
            flags,
            suppressed: 0,
            lag_ms,
            format_version: 1,
            rung,
            threshold_version: version,
        }
    }
    pub fn to_bytes(self) -> [u8; 16] {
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
}
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub expected_ns: i64,
    pub stale_ns: i64,
    pub delay_ns: i64,
    pub window_ns: i64,
    pub budget: u32,
    pub global_budget: u32,
    pub min: f64,
    pub max: f64,
    pub max_step: f64,
    pub counter: bool,
    pub version: u16,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            expected_ns: 1_000_000_000,
            stale_ns: 3_000_000_000,
            delay_ns: 500_000_000,
            window_ns: 1_000_000_000,
            budget: 100,
            global_budget: 10000,
            min: -1e12,
            max: 1e12,
            max_step: 1e12,
            counter: false,
            version: 0,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub series: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub sequence: u64,
    pub value: f64,
}
#[derive(Clone, Copy)]
struct State {
    id: u64,
    event: i64,
    arrival: i64,
    seq: u64,
    value: f64,
    window: i64,
    count: u32,
    rung: u8,
    missing: bool,
}
pub struct Core {
    config: Config,
    states: Vec<State>,
    capacity: usize,
    global_window: i64,
    global_count: u32,
    pub overflowed_series: u64,
    cold: Option<(u16, i64)>,
}
impl Core {
    pub fn new(capacity: usize, config: Config) -> Self {
        assert!(
            config.window_ns > 0
                && config.expected_ns > 0
                && config.stale_ns > 0
                && config.budget > 0
        );
        Self {
            config,
            states: Vec::with_capacity(capacity),
            capacity,
            global_window: i64::MIN,
            global_count: 0,
            overflowed_series: 0,
            cold: None,
        }
    }
    pub fn set_cold(&mut self, flags: u16, valid_until_ns: i64) {
        self.cold = Some((
            flags & (ZEROED | CORRUPT | COORDINATION | DEGRADATION),
            valid_until_ns,
        ));
    }
    pub fn observe(&mut self, s: Sample) -> Verdict {
        let c = self.config;
        let w = s.arrival_ns.div_euclid(c.window_ns);
        if w != self.global_window {
            self.global_window = w;
            self.global_count = 0
        }
        self.global_count = self.global_count.saturating_add(1);
        let lag = s.arrival_ns.saturating_sub(s.event_ns).max(0);
        let lag_ms = (lag / 1_000_000).min(u32::MAX as i64) as u32;
        let mut flags = match self.cold {
            Some((f, t)) if s.arrival_ns <= t => f,
            _ => UNCHECKED,
        };
        if lag > c.delay_ns {
            flags |= DELAYED
        }
        if !s.value.is_finite() || s.value < c.min || s.value > c.max {
            flags |= CORRUPT
        }
        if self.global_count > c.global_budget {
            flags |= TOO_RAPID
        }
        let idx = self.states.iter().position(|x| x.id == s.series);
        let i = match idx {
            Some(i) => i,
            None => {
                if self.states.len() == self.capacity {
                    self.overflowed_series = self.overflowed_series.saturating_add(1);
                    return Verdict::new(flags | UNCHECKED, lag_ms, 0, c.version);
                }
                self.states.push(State {
                    id: s.series,
                    event: s.event_ns,
                    arrival: s.arrival_ns,
                    seq: s.sequence,
                    value: s.value,
                    window: w,
                    count: 0,
                    rung: 0,
                    missing: false,
                });
                self.states.len() - 1
            }
        };
        let st = &mut self.states[i];
        if idx.is_some() {
            if s.event_ns < st.event || s.sequence < st.seq {
                flags |= OUT_OF_ORDER
            }
            if s.arrival_ns.saturating_sub(st.arrival) > c.expected_ns.saturating_mul(2) {
                flags |= INFREQUENT
            }
            if c.counter && s.value < st.value {
                flags |= OVERFLOW
            }
            if s.value.is_finite()
                && st.value.is_finite()
                && (s.value - st.value).abs() > c.max_step
            {
                flags |= CORRUPT
            }
            st.event = st.event.max(s.event_ns);
            st.seq = st.seq.max(s.sequence);
            st.arrival = st.arrival.max(s.arrival_ns);
            st.value = s.value;
            st.missing = false;
        }
        if w != st.window {
            st.window = w;
            st.count = 0;
            st.rung = st.rung.saturating_sub(1)
        }
        st.count = st.count.saturating_add(1);
        let n = st.count as u64;
        let b = c.budget as u64;
        let target = if n > b * 16 {
            3
        } else if n > b * 4 {
            2
        } else if n > b {
            1
        } else {
            0
        };
        st.rung = st.rung.max(target);
        if n > b {
            flags |= TOO_RAPID
        }
        Verdict::new(flags, lag_ms, st.rung, c.version)
    }
    /// Emit each newly stale series once, without allocating; callback receives the deadline.
    pub fn tick(&mut self, now: i64, mut emit: impl FnMut(u64, i64, Verdict)) {
        for st in &mut self.states {
            let deadline = st.arrival.saturating_add(self.config.stale_ns);
            if !st.missing && now >= deadline {
                st.missing = true;
                emit(
                    st.id,
                    deadline,
                    Verdict::new(MISSING | UNCHECKED, 0, st.rung, self.config.version),
                );
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn s(t: i64, v: f64) -> Sample {
        Sample {
            series: 1,
            event_ns: t,
            arrival_ns: t,
            sequence: t.max(0) as u64,
            value: v,
        }
    }
    #[test]
    fn wire() {
        let v = Verdict::new(MISSING | UNCHECKED, 123, 2, 7);
        assert_eq!(
            v.to_bytes(),
            [223, 1, 1, 4, 0, 0, 0, 0, 123, 0, 0, 0, 1, 2, 7, 0]
        );
        assert_eq!(std::mem::size_of::<Verdict>(), 16);
    }
    #[test]
    fn checks_and_stale() {
        let mut c = Core::new(1, Config::default());
        assert_eq!(c.observe(s(0, 1.)).flags, UNCHECKED);
        assert_ne!(
            c.observe(s(3_000_000_000, f64::NAN)).flags & (INFREQUENT | CORRUPT),
            0
        );
        let mut n = 0;
        c.tick(6_000_000_000, |_, _, v| {
            n += 1;
            assert_ne!(v.flags & MISSING, 0)
        });
        c.tick(7_000_000_000, |_, _, _| n += 1);
        assert_eq!(n, 1);
        let mut other = s(1, 1.);
        other.series = 2;
        assert_ne!(c.observe(other).flags & UNCHECKED, 0);
        assert_eq!(c.overflowed_series, 1);
    }
    #[test]
    fn ladder() {
        let mut cfg = Config::default();
        cfg.budget = 1;
        let mut c = Core::new(1, cfg);
        for i in 0..17 {
            let v = c.observe(s(i, 1.));
            if i == 16 {
                assert_eq!(v.rung, 3)
            }
        }
        assert_eq!(c.observe(s(1_000_000_000, 1.)).rung, 2);
    }
}

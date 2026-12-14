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
#[repr(C)]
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
    /// Decode the fixed little-endian wire representation.
    pub fn from_bytes(b: [u8; 16]) -> Self {
        Self {
            confidence: b[0],
            action: b[1],
            flags: u16::from_le_bytes([b[2], b[3]]),
            suppressed: u32::from_le_bytes(b[4..8].try_into().unwrap()),
            lag_ms: u32::from_le_bytes(b[8..12].try_into().unwrap()),
            format_version: b[12],
            rung: b[13],
            threshold_version: u16::from_le_bytes([b[14], b[15]]),
        }
    }
    pub fn bytes(self) -> [u8; 16] {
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
fn confidence(f: u16) -> u8 {
    255u8.saturating_sub(((f & 1023).count_ones() * 32).min(255) as u8)
}
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub window_ns: i64,
    pub budget: u64,
    pub global_budget: u64,
    pub stale_ns: i64,
    pub infrequent_ns: i64,
    pub lag_ns: i64,
    pub min: f64,
    pub max: f64,
    pub max_step: f64,
    pub sample_keep: u64,
    pub threshold_version: u16,
    pub cold_flags: u16,
    pub cold_valid_until_ns: Option<i64>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            window_ns: 1_000_000_000,
            budget: 100,
            global_budget: 100_000,
            stale_ns: 10_000_000_000,
            infrequent_ns: 5_000_000_000,
            lag_ns: 1_000_000_000,
            min: -1e100,
            max: 1e100,
            max_step: 1e100,
            sample_keep: 10,
            threshold_version: 0,
            cold_flags: 0,
            cold_valid_until_ns: None,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub series: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub sequence: Option<u64>,
    pub value: f64,
    pub counter: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Record {
    pub series: u64,
    pub first_ns: i64,
    pub last_ns: i64,
    pub value: f64,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub verdict: Verdict,
    pub missing: bool,
}
#[derive(Clone, Copy)]
struct State {
    id: u64,
    last: Sample,
    window: i64,
    count: u64,
    rung: u8,
    stale: bool,
    pending: Option<Record>,
    sample_count: u64,
}
pub struct Core {
    config: Config,
    states: Vec<State>,
    index: Vec<Option<usize>>,
    cap: usize,
    global_start: Option<i64>,
    global_count: u64,
    pub rejected: u64,
}
impl Core {
    pub fn new(max_series: usize, config: Config) -> Self {
        Self {
            config,
            states: Vec::with_capacity(max_series),
            index: vec![None; max_series.saturating_mul(2).max(1).next_power_of_two()],
            cap: max_series,
            global_start: None,
            global_count: 0,
            rejected: 0,
        }
    }
    /// Calls `emit` at most twice. The caller controls output storage; this function allocates nothing.
    pub fn observe(&mut self, s: Sample, mut emit: impl FnMut(Record)) {
        let c = self.config;
        let win = c.window_ns.max(1);
        if self
            .global_start
            .is_none_or(|t| s.arrival_ns.saturating_sub(t) >= win)
        {
            self.global_start = Some(s.arrival_ns);
            self.global_count = 0;
        }
        self.global_count = self.global_count.saturating_add(1);
        // Open addressing keeps lookup bounded and avoids allocations on observe.
        let mut slot =
            (s.series.wrapping_mul(0x9e3779b97f4a7c15) as usize) & (self.index.len() - 1);
        while let Some(i) = self.index[slot] {
            if self.states[i].id == s.series {
                break;
            }
            slot = (slot + 1) & (self.index.len() - 1);
        }
        let idx = self.index[slot];
        if idx.is_none() && self.states.len() == self.cap {
            self.rejected = self.rejected.saturating_add(1);
            emit(record(s, UNCHECKED, 0, 0, c));
            return;
        }
        let is_new = idx.is_none();
        let i = idx.unwrap_or_else(|| {
            self.states.push(State {
                id: s.series,
                last: s,
                window: s.arrival_ns,
                count: 0,
                rung: 0,
                stale: false,
                pending: None,
                sample_count: 0,
            });
            let i = self.states.len() - 1;
            self.index[slot] = Some(i);
            i
        });
        let st = &mut self.states[i];
        let mut f = 0;
        if !s.value.is_finite() || s.value < c.min || s.value > c.max {
            f |= CORRUPT;
        }
        if !is_new {
            if s.counter && s.value < st.last.value {
                f |= OVERFLOW;
            }
            if (s.value - st.last.value).abs() > c.max_step {
                f |= CORRUPT;
            }
            if s.event_ns < st.last.event_ns
                || matches!((s.sequence,st.last.sequence),(Some(a),Some(b)) if a<b)
            {
                f |= OUT_OF_ORDER;
            }
            if s.arrival_ns.saturating_sub(st.last.arrival_ns) > c.infrequent_ns {
                f |= INFREQUENT;
            }
        }
        if s.arrival_ns.saturating_sub(s.event_ns) > c.lag_ns {
            f |= DELAYED;
        }
        if c.cold_valid_until_ns.is_some_and(|t| s.arrival_ns <= t) {
            f |= c.cold_flags & (ZEROED | CORRUPT | COORDINATION | DEGRADATION);
        } else {
            f |= UNCHECKED;
        }
        let new_window = s.arrival_ns.saturating_sub(st.window) >= win;
        if new_window {
            if let Some(p) = st.pending.take() {
                emit(p)
            }
            st.window = s.arrival_ns;
            st.count = 0;
            st.rung = st.rung.saturating_sub(1);
        }
        st.count = st.count.saturating_add(1);
        let target = if st.count <= c.budget {
            0
        } else if st.count <= c.budget.saturating_mul(4) {
            1
        } else if st.count <= c.budget.saturating_mul(16) {
            2
        } else {
            3
        };
        let old = st.rung;
        st.rung = st.rung.max(target);
        if st.rung != old {
            if let Some(p) = st.pending.take() {
                emit(p)
            }
            st.sample_count = 0;
        }
        if st.count > c.budget || self.global_count > c.global_budget {
            f |= TOO_RAPID;
        }
        st.last = s;
        st.stale = false;
        let mut r = record(s, f, st.rung, 0, c);
        match st.rung {
            0 => emit(r),
            1 | 2 => {
                let merge = st.pending.is_some_and(|p| {
                    p.verdict.suppressed < u32::MAX
                        && (st.rung == 2 || p.value.to_bits() == s.value.to_bits())
                });
                if !merge {
                    if let Some(p) = st.pending.take() {
                        emit(p)
                    }
                    st.pending = Some(r)
                } else {
                    let p = st.pending.as_mut().unwrap();
                    p.last_ns = s.arrival_ns;
                    p.sum += s.value;
                    p.min = p.min.min(s.value);
                    p.max = p.max.max(s.value);
                    p.value = s.value;
                    p.verdict.flags |= f | SUMMARISED;
                    p.verdict.suppressed += 1;
                    p.verdict.confidence = confidence(p.verdict.flags);
                    p.verdict.lag_ms = p.verdict.lag_ms.max(r.verdict.lag_ms);
                }
            }
            _ => {
                st.sample_count = st.sample_count.saturating_add(1);
                if st.sample_count % c.sample_keep.max(1) == 0 {
                    if let Some(p) = st.pending.take() {
                        r.verdict.suppressed = p.verdict.suppressed.saturating_add(1);
                        r.verdict.flags |= p.verdict.flags | SUMMARISED;
                        r.verdict.confidence = confidence(r.verdict.flags);
                    }
                    emit(r)
                } else if let Some(p) = st.pending.as_mut() {
                    if p.verdict.suppressed == u32::MAX {
                        emit(*p);
                        *p = r
                    } else {
                        p.verdict.suppressed += 1;
                        p.verdict.flags |= f | SUMMARISED;
                        p.verdict.confidence = confidence(p.verdict.flags);
                        p.last_ns = s.arrival_ns;
                    }
                } else {
                    st.pending = Some(r)
                }
            }
        }
    }
    pub fn tick(&mut self, now: i64, mut emit: impl FnMut(Record)) {
        let c = self.config;
        for st in &mut self.states {
            if !st.stale && now >= st.last.arrival_ns.saturating_add(c.stale_ns.max(0)) {
                let mut s = st.last;
                s.arrival_ns = st.last.arrival_ns.saturating_add(c.stale_ns.max(0));
                s.event_ns = s.arrival_ns;
                let mut r = record(s, MISSING | UNCHECKED, st.rung, 0, c);
                r.missing = true;
                emit(r);
                st.stale = true;
            }
        }
    }
    pub fn flush(&mut self, mut emit: impl FnMut(Record)) {
        for st in &mut self.states {
            if let Some(p) = st.pending.take() {
                emit(p)
            }
        }
    }
}
fn record(s: Sample, f: u16, rung: u8, suppressed: u32, c: Config) -> Record {
    let lag = (s.arrival_ns.saturating_sub(s.event_ns).max(0) as u64 / 1_000_000)
        .min(u32::MAX as u64) as u32;
    Record {
        series: s.series,
        first_ns: s.arrival_ns,
        last_ns: s.arrival_ns,
        value: s.value,
        sum: s.value,
        min: s.value,
        max: s.value,
        missing: false,
        verdict: Verdict {
            confidence: confidence(f),
            action: if rung == 0 {
                if f != 0 {
                    1
                } else {
                    0
                }
            } else {
                rung + 1
            },
            flags: f,
            suppressed,
            lag_ms: lag,
            format_version: 1,
            rung,
            threshold_version: c.threshold_version,
        },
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
            sequence: None,
            value: v,
            counter: false,
        }
    }
    #[test]
    fn layout_and_checks() {
        assert_eq!(std::mem::size_of::<Verdict>(), 16);
        let v = Verdict {
            confidence: 42,
            action: 3,
            flags: 0x345,
            suppressed: 0x12345678,
            lag_ms: 0xabcdef01,
            format_version: 1,
            rung: 2,
            threshold_version: 0x9876,
        };
        assert_eq!(Verdict::from_bytes(v.bytes()), v);
        assert_eq!(v.bytes()[4..8], [0x78, 0x56, 0x34, 0x12]);
        let mut core = Core::new(1, Config::default());
        let mut out = Vec::new();
        core.observe(s(0, 1.), |r| out.push(r));
        let mut x = s(6_000_000_000, f64::NAN);
        x.event_ns = -2;
        core.observe(x, |r| out.push(r));
        assert_eq!(
            out[1].verdict.flags & (CORRUPT | INFREQUENT | DELAYED | OUT_OF_ORDER),
            CORRUPT | INFREQUENT | DELAYED | OUT_OF_ORDER
        );
        assert_eq!(out[0].verdict.bytes().len(), 16);
    }
    #[test]
    fn accounting_and_stale() {
        let c = Config {
            budget: 1,
            sample_keep: 3,
            ..Config::default()
        };
        let mut core = Core::new(1, c);
        let mut out = Vec::new();
        for i in 0..40 {
            core.observe(s(i, 1.), |r| out.push(r));
        }
        core.flush(|r| out.push(r));
        assert_eq!(
            out.iter()
                .map(|r| 1 + r.verdict.suppressed as u64)
                .sum::<u64>(),
            40
        );
        core.tick(20_000_000_000, |r| out.push(r));
        core.tick(21_000_000_000, |r| out.push(r));
        assert_eq!(out.iter().filter(|r| r.missing).count(), 1);
    }
    #[test]
    fn capacity_overflow_and_local_hazards() {
        let config = Config {
            budget: 1,
            stale_ns: 10,
            infrequent_ns: 5,
            lag_ns: 3,
            ..Config::default()
        };
        let mut core = Core::new(1, config);
        let mut out = Vec::new();
        let mut first = s(0, 10.0);
        first.counter = true;
        core.observe(first, |r| out.push(r));
        let mut second = s(8, 1.0);
        second.counter = true;
        second.event_ns = -1;
        core.observe(second, |r| out.push(r));
        core.flush(|r| out.push(r));
        assert_eq!(
            out[1].verdict.flags & (OVERFLOW | OUT_OF_ORDER | INFREQUENT | DELAYED | TOO_RAPID),
            OVERFLOW | OUT_OF_ORDER | INFREQUENT | DELAYED | TOO_RAPID
        );
        let mut other = s(9, 1.0);
        other.series = 2;
        core.observe(other, |r| out.push(r));
        assert_ne!(out.last().unwrap().verdict.flags & UNCHECKED, 0);
        assert_eq!(core.rejected, 1);
        core.tick(18, |r| out.push(r));
        assert!(out.last().unwrap().missing);
    }
}

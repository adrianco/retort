//! Two-sided CUSUM drift detection behind the `Drift` trait (ADRs 10, 14).
//! Integer-only so results are reproducible.

pub trait Drift {
    fn observe(&mut self, x: i64);
    fn alarm(&self) -> bool;
    fn reset(&mut self);
}

/// Two-sided CUSUM with a learned baseline (mean of the first `baseline_n`
/// observations), slack `k` and threshold `h`. Sums are capped at `2h`, and
/// halved whenever an observation falls back inside the slack band, so an
/// alarm clears promptly once the drift stops.
#[derive(Clone, Debug, Default)]
pub struct Cusum {
    baseline_n: u32,
    seen: u32,
    acc: i64,
    mu: i64,
    k: i64,
    h: i64,
    hi: i64,
    lo: i64,
}

impl Cusum {
    pub fn new(baseline_n: u32, k: i64, h: i64) -> Self {
        Cusum { baseline_n: baseline_n.max(1), k, h, ..Default::default() }
    }
    pub fn baseline(&self) -> Option<i64> {
        (self.seen >= self.baseline_n).then_some(self.mu)
    }
    pub fn upper(&self) -> i64 {
        self.hi
    }
}

impl Drift for Cusum {
    fn observe(&mut self, x: i64) {
        if self.h == 0 {
            return;
        }
        if self.seen < self.baseline_n {
            self.acc = self.acc.saturating_add(x);
            self.seen += 1;
            if self.seen == self.baseline_n {
                self.mu = self.acc.div_euclid(self.baseline_n as i64);
            }
            return;
        }
        let d = x - self.mu;
        let cap = self.h.saturating_mul(2);
        if d > self.k {
            self.hi = (self.hi + d - self.k).min(cap);
        } else {
            self.hi /= 2;
        }
        if -d > self.k {
            self.lo = (self.lo - d - self.k).min(cap);
        } else {
            self.lo /= 2;
        }
    }
    fn alarm(&self) -> bool {
        self.h > 0 && (self.hi > self.h || self.lo > self.h)
    }
    fn reset(&mut self) {
        self.hi = 0;
        self.lo = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_up_and_down_shifts_and_ignores_noise() {
        let mut c = Cusum::new(5, 10, 100);
        for x in [100, 102, 98, 101, 99] {
            c.observe(x);
        }
        assert_eq!(c.baseline(), Some(100));
        for i in 0..100 {
            c.observe(100 + (i % 7) - 3);
        }
        assert!(!c.alarm());
        for _ in 0..5 {
            c.observe(150);
        }
        assert!(c.alarm());
        c.reset();
        for _ in 0..5 {
            c.observe(50);
        }
        assert!(c.alarm());
    }
}

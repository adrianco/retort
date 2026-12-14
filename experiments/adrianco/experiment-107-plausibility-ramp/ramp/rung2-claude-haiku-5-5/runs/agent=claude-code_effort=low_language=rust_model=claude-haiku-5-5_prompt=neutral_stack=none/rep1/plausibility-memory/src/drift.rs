//! Two-sided CUSUM drift detector (ADR 14, hazard 10), behind the `Drift` trait.

/// A drift detector fed one observation at a time.
pub trait Drift {
    /// Feed one observation. Returns true if an alarm is raised by this observation.
    fn update(&mut self, x: f64) -> bool;
    /// Whether an alarm is currently latched.
    fn alarmed(&self) -> bool;
}

/// Two-sided CUSUM around a baseline mean with slack `k` and threshold `h`.
/// Alarms latch until `reset`.
#[derive(Clone, Debug)]
pub struct Cusum {
    mean: f64,
    k: f64,
    h: f64,
    pos: f64,
    neg: f64,
    alarm: bool,
}

impl Cusum {
    pub fn new(mean: f64, k: f64, h: f64) -> Self {
        assert!(k >= 0.0 && h > 0.0, "CUSUM needs k >= 0 and h > 0");
        Cusum { mean, k, h, pos: 0.0, neg: 0.0, alarm: false }
    }

    pub fn reset(&mut self) {
        self.pos = 0.0;
        self.neg = 0.0;
        self.alarm = false;
    }
}

impl Drift for Cusum {
    fn update(&mut self, x: f64) -> bool {
        if !x.is_finite() {
            // Non-finite observations are a hot-path hazard, not drift evidence.
            return false;
        }
        self.pos = (self.pos + (x - self.mean) - self.k).max(0.0);
        self.neg = (self.neg + (self.mean - x) - self.k).max(0.0);
        let fired = !self.alarm && (self.pos > self.h || self.neg > self.h);
        if fired {
            self.alarm = true;
        }
        fired
    }

    fn alarmed(&self) -> bool {
        self.alarm
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_noise_does_not_alarm() {
        let mut c = Cusum::new(10.0, 0.5, 5.0);
        for i in 0..1000 {
            let x = 10.0 + if i % 2 == 0 { 0.3 } else { -0.3 };
            assert!(!c.update(x));
        }
        assert!(!c.alarmed());
    }

    #[test]
    fn upward_shift_alarms_once() {
        let mut c = Cusum::new(10.0, 0.5, 5.0);
        let mut fired = 0;
        for _ in 0..50 {
            if c.update(12.0) {
                fired += 1;
            }
        }
        assert_eq!(fired, 1);
        assert!(c.alarmed());
    }

    #[test]
    fn downward_shift_alarms_and_reset_clears() {
        let mut c = Cusum::new(10.0, 0.5, 5.0);
        for _ in 0..50 {
            c.update(8.0);
        }
        assert!(c.alarmed());
        c.reset();
        assert!(!c.alarmed());
    }

    #[test]
    fn non_finite_is_ignored() {
        let mut c = Cusum::new(0.0, 0.0, 1.0);
        assert!(!c.update(f64::NAN));
        assert!(!c.update(f64::INFINITY));
        assert!(!c.alarmed());
    }
}

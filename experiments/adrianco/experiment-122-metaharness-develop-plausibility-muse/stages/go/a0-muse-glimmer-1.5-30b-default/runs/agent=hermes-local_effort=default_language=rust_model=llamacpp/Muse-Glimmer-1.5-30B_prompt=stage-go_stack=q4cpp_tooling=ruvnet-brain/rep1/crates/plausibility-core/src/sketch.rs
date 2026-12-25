//! Bounded quantile sketch for summary records (ADR 5, DESIGN.md "Spike handling").
//!
//! A bucket is chosen from the float's bits: sign, the 11 exponent bits and the top 4
//! mantissa bits. That gives 16 buckets per octave, so the midpoint of a bucket is within
//! within 3.2 percent of any value in it (half a bucket at the lower edge of an octave). No logarithm is taken, so the mapping is exact
//! and the same in every language. The sketch holds at most 16 buckets; when a new bucket
//! is needed and the sketch is full, the two lowest-keyed buckets merge. Counts stay exact
//! and only quantile resolution at the low end is lost.

pub const SKETCH_BUCKETS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sketch {
    len: u8,
    keys: [u16; SKETCH_BUCKETS],
    counts: [u64; SKETCH_BUCKETS],
}

impl Default for Sketch {
    fn default() -> Self {
        Self::new()
    }
}

impl Sketch {
    pub const fn new() -> Sketch {
        Sketch {
            len: 0,
            keys: [0; SKETCH_BUCKETS],
            counts: [0; SKETCH_BUCKETS],
        }
    }

    /// Bucket key of a finite value. Non-finite values have no bucket.
    #[inline]
    pub fn key_of(v: f64) -> u16 {
        let bits = v.to_bits();
        let sign = (bits >> 63) as u16;
        let exp = ((bits >> 52) & 0x7ff) as u16;
        let mant = ((bits >> 48) & 0xf) as u16;
        if exp == 0 {
            // Zero and subnormals share one bucket per sign.
            sign << 15
        } else {
            (sign << 15) | (exp << 4) | mant
        }
    }

    /// Representative value of a bucket: the exact midpoint of its range.
    pub fn bucket_value(key: u16) -> f64 {
        let sign = u64::from(key >> 15);
        let exp = u64::from((key >> 4) & 0x7ff);
        let mant = u64::from(key & 0xf);
        if exp == 0 {
            return if sign == 1 { -0.0 } else { 0.0 };
        }
        f64::from_bits((sign << 63) | (exp << 52) | (mant << 48) | (1u64 << 47))
    }

    /// Adds `count` observations of `v`. Non-finite values are ignored.
    pub fn add(&mut self, v: f64, count: u64) {
        if !v.is_finite() {
            return;
        }
        let key = Self::key_of(v);
        let len = usize::from(self.len);
        // Existing bucket.
        for i in 0..len {
            if self.keys[i] == key {
                self.counts[i] = self.counts[i].saturating_add(count);
                return;
            }
        }
        if len < SKETCH_BUCKETS {
            // Insert in key order.
            let mut pos = len;
            while pos > 0 && self.keys[pos - 1] > key {
                self.keys[pos] = self.keys[pos - 1];
                self.counts[pos] = self.counts[pos - 1];
                pos -= 1;
            }
            self.keys[pos] = key;
            self.counts[pos] = count;
            self.len += 1;
            return;
        }
        // Full. Collapse the two lowest buckets, then insert.
        if key < self.keys[0] {
            // The new value is below everything: fold it into the lowest bucket.
            self.counts[0] = self.counts[0].saturating_add(count);
            return;
        }
        let merged = self.counts[0];
        self.counts[1] = self.counts[1].saturating_add(merged);
        // Shift left, dropping index 0.
        for i in 0..SKETCH_BUCKETS - 1 {
            self.keys[i] = self.keys[i + 1];
            self.counts[i] = self.counts[i + 1];
        }
        self.len -= 1;
        self.add(v, count);
    }

    /// Number of buckets in use.
    pub fn len(&self) -> usize {
        usize::from(self.len)
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Buckets in ascending key order as `(key, count)`.
    pub fn buckets(&self) -> impl Iterator<Item = (u16, u64)> + '_ {
        (0..self.len()).map(move |i| (self.keys[i], self.counts[i]))
    }

    /// Total count across buckets. Equals the number of finite values added.
    pub fn total(&self) -> u64 {
        self.buckets().fold(0u64, |a, (_, c)| a.saturating_add(c))
    }

    /// Value at rank `q` in `[0, 1]`, using the bucket midpoint. `None` when empty.
    pub fn quantile(&self, q: f64) -> Option<f64> {
        let total = self.total();
        if total == 0 {
            return None;
        }
        let q = if q.is_nan() { 0.0 } else { q.clamp(0.0, 1.0) };
        // Rank of the target observation, 1-based.
        let rank = ((q * total as f64).ceil() as u64).clamp(1, total);
        // Buckets sorted by value, not key: negative keys sort above positive ones.
        let mut ordered: Vec<(f64, u64)> = self
            .buckets()
            .map(|(k, c)| (Self::bucket_value(k), c))
            .collect();
        ordered.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut seen = 0u64;
        for (v, c) in ordered {
            seen = seen.saturating_add(c);
            if seen >= rank {
                return Some(v);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_midpoint_is_within_relative_error() {
        for &v in &[1.0f64, 3.7, 1234.5, 0.001, 9.9e12, 2.0f64.powi(-300)] {
            let rep = Sketch::bucket_value(Sketch::key_of(v));
            assert!(((rep - v) / v).abs() <= 0.032, "v={v} rep={rep}");
        }
        assert_eq!(Sketch::bucket_value(Sketch::key_of(-5.0)), -Sketch::bucket_value(Sketch::key_of(5.0)));
    }

    #[test]
    fn counts_are_exact_and_non_finite_values_are_ignored() {
        let mut s = Sketch::new();
        for i in 1..=1000u64 {
            s.add(i as f64, 1);
        }
        s.add(f64::NAN, 1);
        s.add(f64::INFINITY, 1);
        assert_eq!(s.total(), 1000);
        assert!(s.len() <= SKETCH_BUCKETS);
    }

    #[test]
    fn quantiles_track_a_uniform_spread_within_a_few_percent() {
        let mut s = Sketch::new();
        for i in 1..=10_000u64 {
            s.add(i as f64, 1);
        }
        let p50 = s.quantile(0.5).unwrap();
        let p99 = s.quantile(0.99).unwrap();
        assert!((p50 - 5000.0).abs() / 5000.0 < 0.05, "p50={p50}");
        assert!((p99 - 9900.0).abs() / 9900.0 < 0.05, "p99={p99}");
        assert!(Sketch::new().quantile(0.5).is_none());
    }

    #[test]
    fn collapse_keeps_the_total() {
        let mut s = Sketch::new();
        for e in 0..40 {
            s.add(2f64.powi(e), 3);
        }
        assert_eq!(s.total(), 120);
        assert_eq!(s.len(), SKETCH_BUCKETS);
    }
}

//! Bounded quantile sketch with bit-derived buckets (ADR 5).
//!
//! A bucket key is the top 17 bits of an IEEE binary64 (sign, exponent and
//! 5 mantissa bits), so the relative width of a bucket is at most 2^-5 (about
//! 3 percent). Keys are computed from bits only; no logarithm is used.
//! At most [`SKETCH_BINS`] buckets exist. When a new bucket would exceed that,
//! the value is added to the existing bucket with the nearest key (ties go to
//! the earliest bucket), so memory stays bounded and results stay deterministic.

pub const SKETCH_BINS: usize = 32;

const KEY_SHIFT: u32 = 47;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sketch {
    len: u8,
    keys: [u32; SKETCH_BINS],
    counts: [u32; SKETCH_BINS],
}

impl Default for Sketch {
    fn default() -> Self {
        Self::new()
    }
}

impl Sketch {
    pub const fn new() -> Self {
        Sketch { len: 0, keys: [0; SKETCH_BINS], counts: [0; SKETCH_BINS] }
    }

    /// Bucket key of a finite value.
    pub fn key_of(v: f64) -> u32 {
        (v.to_bits() >> KEY_SHIFT) as u32
    }

    /// Representative value of a bucket: the midpoint of the mantissa range.
    pub fn representative(key: u32) -> f64 {
        let mag = (key & 0xFFFF) as u64;
        let neg = key & 0x1_0000 != 0;
        let v = if mag == 0 { 0.0 } else { f64::from_bits((mag << KEY_SHIFT) | (1u64 << (KEY_SHIFT - 1))) };
        if neg {
            -v
        } else {
            v
        }
    }

    /// Insert a finite value. Non-finite values are ignored by the caller.
    pub fn insert(&mut self, v: f64) {
        if !v.is_finite() {
            return;
        }
        let k = Self::key_of(v);
        let n = self.len as usize;
        for i in 0..n {
            if self.keys[i] == k {
                self.counts[i] = self.counts[i].saturating_add(1);
                return;
            }
        }
        if n < SKETCH_BINS {
            self.keys[n] = k;
            self.counts[n] = 1;
            self.len += 1;
            return;
        }
        let mut best = 0usize;
        let mut best_d = u32::MAX;
        for (i, &key) in self.keys[..n].iter().enumerate() {
            let d = key.abs_diff(k);
            if d < best_d {
                best_d = d;
                best = i;
            }
        }
        self.counts[best] = self.counts[best].saturating_add(1);
    }

    /// Total number of values inserted (saturating per bucket).
    pub fn count(&self) -> u64 {
        self.counts[..self.len as usize].iter().map(|&c| c as u64).sum()
    }

    /// Buckets as `(key, count)` pairs in insertion order.
    pub fn bins(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        (0..self.len as usize).map(move |i| (self.keys[i], self.counts[i]))
    }

    /// Quantile `q` in [0, 1] as the representative of the bucket holding the
    /// ceil(q * count)-th smallest value. `None` when empty.
    pub fn quantile(&self, q: f64) -> Option<f64> {
        let n = self.len as usize;
        if n == 0 {
            return None;
        }
        let mut items: [(f64, u32); SKETCH_BINS] = [(0.0, 0); SKETCH_BINS];
        for i in 0..n {
            items[i] = (Self::representative(self.keys[i]), self.counts[i]);
        }
        items[..n].sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let total: u64 = items[..n].iter().map(|x| x.1 as u64).sum();
        let q = q.clamp(0.0, 1.0);
        let target = ((q * total as f64).ceil() as u64).max(1);
        let mut cum = 0u64;
        for &(rep, c) in &items[..n] {
            cum += c as u64;
            if cum >= target {
                return Some(rep);
            }
        }
        Some(items[n - 1].0)
    }
}

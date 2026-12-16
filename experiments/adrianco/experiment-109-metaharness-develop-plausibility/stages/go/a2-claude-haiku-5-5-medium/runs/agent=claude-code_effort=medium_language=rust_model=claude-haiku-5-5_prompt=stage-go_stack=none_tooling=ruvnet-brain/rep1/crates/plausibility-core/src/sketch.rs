//! Fixed-capacity, bit-indexed quantile sketch (ADR 5, SPEC.md 5.4).
//!
//! The bucket key of a finite non-zero value is derived from its IEEE bits:
//! `k = (exponent << 5 | top 5 mantissa bits) + 1`, negated for negative values;
//! zero (either sign) has key 0. Bucket width is 1/32 of an octave, about 3 percent.
//! NaN and infinities are not added. The sketch holds at most `SKETCH_SLOTS` buckets
//! in insertion order; when full, a new key's count is added to the slot whose key
//! is numerically closest (ties go to the lowest slot index).

pub const SKETCH_SLOTS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sketch {
    pub len: u8,
    pub keys: [i32; SKETCH_SLOTS],
    pub counts: [u32; SKETCH_SLOTS],
}

impl Default for Sketch {
    fn default() -> Self {
        Sketch { len: 0, keys: [0; SKETCH_SLOTS], counts: [0; SKETCH_SLOTS] }
    }
}

/// Bucket key, or None for NaN and infinities.
#[inline]
pub fn key(v: f64) -> Option<i32> {
    if !v.is_finite() {
        return None;
    }
    let bits = v.to_bits();
    let mag = bits & 0x7FFF_FFFF_FFFF_FFFF;
    if mag == 0 {
        return Some(0);
    }
    let exp = ((mag >> 52) & 0x7FF) as i32;
    let top = ((mag >> 47) & 0x1F) as i32;
    let k = ((exp << 5) | top) + 1;
    Some(if bits >> 63 == 1 { -k } else { k })
}

/// Lower bound of the bucket for a positive key (inverse of `key`, for display).
pub fn bucket_lower(k: i32) -> f64 {
    if k == 0 {
        return 0.0;
    }
    let m = (k.unsigned_abs() - 1) as u64;
    let v = f64::from_bits(m << 47);
    if k < 0 {
        -v
    } else {
        v
    }
}

impl Sketch {
    #[inline]
    pub fn add(&mut self, v: f64) {
        let Some(k) = key(v) else { return };
        let n = self.len as usize;
        for i in 0..n {
            if self.keys[i] == k {
                self.counts[i] = self.counts[i].saturating_add(1);
                return;
            }
        }
        if n < SKETCH_SLOTS {
            self.keys[n] = k;
            self.counts[n] = 1;
            self.len += 1;
            return;
        }
        let mut best = 0usize;
        let mut best_d = u64::MAX;
        for i in 0..n {
            let d = (self.keys[i] as i64 - k as i64).unsigned_abs();
            if d < best_d {
                best_d = d;
                best = i;
            }
        }
        self.counts[best] = self.counts[best].saturating_add(1);
    }

    pub fn total(&self) -> u64 {
        self.counts[..self.len as usize].iter().map(|&c| c as u64).sum()
    }

    pub fn iter(&self) -> impl Iterator<Item = (i32, u32)> + '_ {
        (0..self.len as usize).map(move |i| (self.keys[i], self.counts[i]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_monotone_and_close() {
        let mut prev = key(0.001).unwrap();
        let mut x = 0.001;
        while x < 1e6 {
            x *= 1.01;
            let k = key(x).unwrap();
            assert!(k >= prev);
            prev = k;
            let lo = bucket_lower(k);
            assert!(lo <= x && x < lo * (1.0 + 1.0 / 32.0) * 1.0000001, "{x} {lo}");
        }
        assert_eq!(key(0.0), Some(0));
        assert_eq!(key(-0.0), Some(0));
        assert_eq!(key(-2.0), Some(-key(2.0).unwrap()));
        assert_eq!(key(f64::NAN), None);
        assert_eq!(key(f64::INFINITY), None);
    }

    #[test]
    fn full_sketch_merges_into_nearest() {
        let mut s = Sketch::default();
        for i in 0..100 {
            s.add(2f64.powi(i - 50));
        }
        s.add(f64::NAN);
        assert_eq!(s.len as usize, SKETCH_SLOTS);
        assert_eq!(s.total(), 100);
    }
}

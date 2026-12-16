//! Fixed-size quantile sketch for summary windows (ADR 5, SPEC section 7.3).
//!
//! Buckets are taken from the IEEE 754 bit pattern: the sign, the 11 exponent
//! bits and the top 5 mantissa bits (17 bits in total), so a value's bucket
//! has a relative width of about 3 percent and no logarithm is computed.
//! The sketch has `SKETCH_SLOTS` slots; a value whose bucket does not fit is
//! counted in `unbucketed` instead, so no sample is lost from the accounting.

/// Number of bucket slots per summary window.
pub const SKETCH_SLOTS: usize = 32;

/// A sparse, fixed-capacity histogram over bit-derived buckets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sketch {
    len: u8,
    /// Values that arrived when every slot was taken by another bucket.
    pub unbucketed: u64,
    slots: [(u32, u32); SKETCH_SLOTS],
}

/// Bucket key of a finite value. Zero and negative zero share key 0.
pub fn bucket_key(v: f64) -> u32 {
    if v == 0.0 {
        0
    } else {
        (v.to_bits() >> 47) as u32
    }
}

impl Default for Sketch {
    fn default() -> Self {
        Self::new()
    }
}

impl Sketch {
    pub const fn new() -> Self {
        Sketch {
            len: 0,
            unbucketed: 0,
            slots: [(0, 0); SKETCH_SLOTS],
        }
    }

    /// Record one finite value. Non-finite values must not be added.
    pub fn add(&mut self, v: f64) {
        let key = bucket_key(v);
        let len = self.len as usize;
        for slot in self.slots[..len].iter_mut() {
            if slot.0 == key {
                slot.1 = slot.1.saturating_add(1);
                return;
            }
        }
        if len < SKETCH_SLOTS {
            self.slots[len] = (key, 1);
            self.len += 1;
        } else {
            self.unbucketed = self.unbucketed.saturating_add(1);
        }
    }

    /// The occupied `(bucket key, count)` pairs, in insertion order.
    pub fn buckets(&self) -> &[(u32, u32)] {
        &self.slots[..self.len as usize]
    }

    /// Total of bucketed counts plus unbucketed values.
    pub fn total(&self) -> u64 {
        self.buckets()
            .iter()
            .map(|(_, c)| u64::from(*c))
            .sum::<u64>()
            + self.unbucketed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_bucket_for_values_within_about_three_percent() {
        assert_eq!(bucket_key(40.0), bucket_key(40.5));
        assert_ne!(bucket_key(40.0), bucket_key(80.0));
        assert_eq!(bucket_key(0.0), bucket_key(-0.0));
        assert_ne!(bucket_key(1.0), bucket_key(-1.0));
    }

    #[test]
    fn counts_and_overflow_are_exact() {
        let mut s = Sketch::new();
        for i in 0..100 {
            s.add(1.0 + i as f64); // many octaves, so more than 32 buckets
        }
        assert_eq!(s.total(), 100);
        assert_eq!(s.buckets().len(), SKETCH_SLOTS);
        assert!(s.unbucketed > 0);
        s.add(1.0);
        assert_eq!(s.total(), 101);
    }
}

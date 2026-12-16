//! Bit-indexed quantile sketch (ADR 5): buckets come from the float's exponent
//! and top two mantissa bits, never from a logarithm. About 19% bucket width
//! (the lower bound is reported), coarse but deterministic and mergeable.
//!
//! Layout: bucket 0 = underflow (v < 2^-8, zero, negative); buckets 1..=128 =
//! exponents -8..=23 x 4 sub-buckets; bucket 129 = overflow (v >= 2^24).

pub const BUCKETS: usize = 130;
const EXP_LO: i64 = -8;
const EXP_HI: i64 = 23;

pub type Sketch = [u32; BUCKETS];

#[inline]
pub fn bucket_of(v: f64) -> usize {
    let bits = v.to_bits();
    if bits >> 63 != 0 {
        return 0; // negative (including -0.0)
    }
    let exp = ((bits >> 52) & 0x7FF) as i64 - 1023;
    if exp < EXP_LO {
        return 0;
    }
    if exp > EXP_HI {
        return BUCKETS - 1;
    }
    let sub = ((bits >> 50) & 0x3) as i64;
    (1 + (exp - EXP_LO) * 4 + sub) as usize
}

/// Representative value of a bucket: its lower bound (0.0 for underflow,
/// 2^24 for overflow).
pub fn bucket_value(b: usize) -> f64 {
    if b == 0 {
        return 0.0;
    }
    if b >= BUCKETS - 1 {
        return f64::from_bits(((EXP_HI + 1 + 1023) as u64) << 52);
    }
    let i = (b - 1) as i64;
    let exp = EXP_LO + i / 4;
    let sub = (i % 4) as u64;
    f64::from_bits((((exp + 1023) as u64) << 52) | (sub << 50))
}

/// Quantile `pct` (0..=100) of `n` observations: the bucket holding rank
/// floor(n*pct/100) clamped to n-1.
pub fn quantile(s: &Sketch, n: u64, pct: u64) -> f64 {
    if n == 0 {
        return 0.0;
    }
    let mut rank = n * pct / 100;
    if rank >= n {
        rank = n - 1;
    }
    let mut cum = 0u64;
    for (i, c) in s.iter().enumerate() {
        cum += *c as u64;
        if cum > rank {
            return bucket_value(i);
        }
    }
    bucket_value(BUCKETS - 1)
}

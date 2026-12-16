//! Bit-indexed quantile sketch (ADR 5): bucket from exponent + top 3 mantissa bits,
//! no logarithm. Covers magnitudes 2^-8 .. 2^40; values outside clamp to the end buckets.

const MANT_BITS: u32 = 3;
const EXP_MIN: i64 = -8;
const EXP_COUNT: i64 = 48;
pub const BUCKETS: usize = (EXP_COUNT as usize) << MANT_BITS;

/// Bucket of a positive finite value. Non-positive, NaN and tiny values go to bucket 0.
pub fn bucket_index(v: f64) -> usize {
    if !(v > 0.0) || !v.is_finite() {
        return if v == f64::INFINITY { BUCKETS - 1 } else { 0 };
    }
    let bits = v.to_bits();
    let e = ((bits >> 52) & 0x7FF) as i64 - 1023;
    if e < EXP_MIN {
        return 0;
    }
    if e >= EXP_MIN + EXP_COUNT {
        return BUCKETS - 1;
    }
    let m = ((bits >> (52 - MANT_BITS)) & ((1 << MANT_BITS) - 1)) as usize;
    (((e - EXP_MIN) as usize) << MANT_BITS) | m
}

/// Lower bound of a bucket (0.0 for bucket 0), built from bits only.
pub fn bucket_lower_bound(i: usize) -> f64 {
    if i == 0 {
        return 0.0;
    }
    let e = (i >> MANT_BITS) as i64 + EXP_MIN;
    let m = (i & ((1 << MANT_BITS) - 1)) as u64;
    f64::from_bits((((e + 1023) as u64) << 52) | (m << (52 - MANT_BITS)))
}

/// Value at quantile `num/den` of the counts (rank = ceil(total*num/den), min 1).
pub fn quantile(counts: &[u32], total: u64, num: u64, den: u64) -> f64 {
    if total == 0 {
        return f64::NAN;
    }
    let mut rank = (total * num + den - 1) / den;
    if rank == 0 {
        rank = 1;
    }
    let mut acc = 0u64;
    for (i, c) in counts.iter().enumerate() {
        acc += *c as u64;
        if acc >= rank {
            return bucket_lower_bound(i);
        }
    }
    bucket_lower_bound(counts.len() - 1)
}

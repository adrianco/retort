//! A fixed-size bucketed value sketch for summary records (SPEC.md section 5.3, ADR 5).
//!
//! Buckets are indexed from the float's exponent and top mantissa bits instead of a logarithm
//! (ADR 5): [`Sketch::bucket_of`] is pure integer and bit arithmetic, identical in every
//! implementation, with a worst-case relative bucket width of `2^-5` = 3.125% (about 3 percent,
//! as ADR 5 requires, like DDSketch's bit-based mappings).
//!
//! The sketch buckets by magnitude only: the sign bit is ignored, because the exact signed
//! statistics (`min`, `max`, `sum` and the last value) travel on the record alongside, and
//! negative values are separately flagged by the checks. Counts are saturating `u32`; sketches
//! merge elementwise. The clamped exponent window covers biased exponents 1014..=1045 (values
//! about 2^-9 to 2^23); smaller magnitudes clamp to bucket 0 and larger ones to bucket 1023,
//! DDSketch-style edge bins.

/// Mantissa bits kept per octave; the worst-case relative bucket width is `2^-SKETCH_MANT_BITS`.
pub const SKETCH_MANT_BITS: u32 = 5;
/// Buckets per octave of the exponent.
pub const SKETCH_PER_OCTAVE: u32 = 32;
/// Lowest biased exponent stored exactly (about 2^-9); smaller magnitudes clamp to bucket 0.
pub const SKETCH_EXP_LO: u32 = 1014;
/// Highest biased exponent stored exactly (about 2^23); larger magnitudes clamp to the top bucket.
pub const SKETCH_EXP_HI: u32 = 1045;
/// Total buckets: (SKETCH_EXP_HI - SKETCH_EXP_LO + 1) * SKETCH_PER_OCTAVE.
pub const SKETCH_BUCKETS: usize = 1024;

/// A fixed-size bucketed sketch of sample magnitudes, carried by summary records.
///
/// `Copy` and inline (no heap), so it can live inside [`crate::Record`] without breaking the
/// hot path's allocation-free guarantee.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sketch {
    /// Per-bucket sample counts, saturating at `u32::MAX`.
    pub counts: [u32; SKETCH_BUCKETS],
}

// `Default` cannot be derived here: arrays only implement `Default` up to length 32.
impl Default for Sketch {
    fn default() -> Self {
        Sketch {
            counts: [0; SKETCH_BUCKETS],
        }
    }
}

impl Sketch {
    /// The empty sketch (all counts zero).
    pub const ZERO: Sketch = Sketch {
        counts: [0; SKETCH_BUCKETS],
    };

    /// The bucket of a finite value, or `None` for a non-finite one (non-finite values are
    /// never aggregated, so they never enter a sketch).
    ///
    /// Pure integer and bit arithmetic (ADR 5): the biased exponent and the top
    /// [`SKETCH_MANT_BITS`] mantissa bits select the bucket; there is no logarithm and no
    /// floating-point arithmetic. The sign bit is ignored: the sketch buckets by magnitude,
    /// because the exact signed statistics travel on the record and negative values are
    /// flagged separately by the checks.
    pub fn bucket_of(v: f64) -> Option<u32> {
        if !v.is_finite() {
            return None;
        }
        let bits = v.to_bits();
        let magnitude = bits & 0x7FFF_FFFF_FFFF_FFFF;
        let exp = ((magnitude >> 52) & 0x7FF) as u32;
        let mant_top = ((magnitude & 0x000F_FFFF_FFFF_FFFF) >> 47) as u32;
        if exp < SKETCH_EXP_LO {
            Some(0)
        } else if exp > SKETCH_EXP_HI {
            Some((SKETCH_BUCKETS - 1) as u32)
        } else {
            Some(((exp - SKETCH_EXP_LO) << SKETCH_MANT_BITS) | mant_top)
        }
    }

    /// Counts one finite value; non-finite values are skipped. Saturating.
    pub fn add(&mut self, v: f64) {
        if let Some(i) = Self::bucket_of(v) {
            self.counts[i as usize] = self.counts[i as usize].saturating_add(1);
        }
    }

    /// Elementwise saturating merge (DDSketch-style mergeability).
    pub fn merge(&mut self, other: &Sketch) {
        for (a, b) in self.counts.iter_mut().zip(other.counts.iter()) {
            *a = a.saturating_add(*b);
        }
    }

    /// Total number of counted (finite) values.
    pub fn total(&self) -> u64 {
        self.counts.iter().map(|&c| c as u64).sum()
    }

    /// Whether no finite value has been counted.
    pub fn is_empty(&self) -> bool {
        self.total() == 0
    }

    /// Representative magnitude of a bucket: its lower bound.
    ///
    /// Bucket 0 represents 0.0 (and every magnitude clamped below the window). Other buckets
    /// reconstruct `2^(biased - 1023) * (1 + mant_top / 32)` from their index. The top bucket
    /// (1023) both represents exponent [`SKETCH_EXP_HI`] with mantissa top 31 and absorbs all
    /// larger magnitudes (clamped, like DDSketch edge bins), so its lower bound underestimates
    /// clamped values.
    pub fn bucket_value(&self, idx: usize) -> f64 {
        if idx == 0 {
            return 0.0;
        }
        let octave = (idx >> SKETCH_MANT_BITS) as u32;
        let mt = (idx & (SKETCH_PER_OCTAVE - 1) as usize) as u32;
        let biased = SKETCH_EXP_LO + octave;
        let base = f64::from_bits((biased as u64) << 52); // exactly 2^(biased - 1023)
        base * (1.0 + mt as f64 / SKETCH_PER_OCTAVE as f64)
    }

    /// Quantile estimate for `q` in `0.0..=1.0`: the lower bound of the bucket holding the
    /// `rank`-th smallest counted value, where `rank = max(1, ceil(total * q))`. `None` for an
    /// out-of-range `q` or an empty sketch.
    pub fn quantile(&self, q: f64) -> Option<f64> {
        if !(0.0..=1.0).contains(&q) {
            return None;
        }
        let total = self.total();
        if total == 0 {
            return None;
        }
        let rank = ((total as f64 * q).ceil() as u64).max(1);
        let mut cum = 0u64;
        for (i, &c) in self.counts.iter().enumerate() {
            cum += c as u64;
            if cum >= rank {
                return Some(self.bucket_value(i));
            }
        }
        None
    }
}

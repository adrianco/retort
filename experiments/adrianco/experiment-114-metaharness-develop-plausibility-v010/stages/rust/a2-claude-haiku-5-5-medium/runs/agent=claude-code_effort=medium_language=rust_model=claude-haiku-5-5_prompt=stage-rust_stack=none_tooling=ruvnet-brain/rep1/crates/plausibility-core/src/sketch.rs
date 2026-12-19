//! A fixed-capacity, mergeable bucket sketch for run and summary records (SPEC.md section 5.6,
//! ADR 5, ADR 6). Buckets are keyed on the value's own bits: the top 16 bits of the IEEE binary64
//! pattern, which are the sign, the 11 exponent bits and the top 4 mantissa bits. That gives 16
//! buckets per octave with no logarithm, as in DDSketch's bit-based mappings. The value of a bucket
//! is the midpoint of its interval, so for a finite normal value `v` in bucket `k`,
//! `|rep(k) - v| <= v / 32` (relative error at most 3.125 %).
//!
//! The sketch is plain data: `SKETCH_CAP` entries inline, no heap, no allocation per sample. When
//! a new bucket would exceed the capacity, its count is merged into the nearest existing bucket
//! (by key). Counts stay exact; only the position of a collapsed count is approximate, and the
//! error bound above holds for buckets that were never collapsed. Values whose exponent field is
//! zero (zeros and subnormals) are reported as zero.

/// Capacity of the sketch in buckets. Eight buckets cover a window of values spanning a few octaves.
pub const SKETCH_CAP: usize = 8;

/// A mergeable quantile sketch with at most `SKETCH_CAP` buckets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sketch {
    len: u8,
    /// Bucket keys (`bits >> 48`), sorted ascending as unsigned integers.
    keys: [u16; SKETCH_CAP],
    counts: [u64; SKETCH_CAP],
}

impl Sketch {
    /// The empty sketch.
    pub const EMPTY: Sketch = Sketch {
        len: 0,
        keys: [0; SKETCH_CAP],
        counts: [0; SKETCH_CAP],
    };

    /// The bucket key of a value: its sign, exponent and top four mantissa bits.
    pub fn key_of(v: f64) -> u16 {
        (v.to_bits() >> 48) as u16
    }

    /// The representative value of a bucket: the midpoint of its interval.
    pub fn value_of(key: u16) -> f64 {
        let exponent = (key >> 4) & 0x7FF;
        let negative = key & 0x8000 != 0;
        if exponent == 0 {
            return if negative { -0.0 } else { 0.0 };
        }
        // Bit 47 is the midpoint of the 48 low bits that the key does not cover.
        f64::from_bits(((key as u64) << 48) | (1u64 << 47))
    }

    /// Records one value. Non-finite values are ignored (they are never aggregated, SPEC 5.3).
    pub fn insert(&mut self, v: f64) {
        if v.is_finite() {
            self.add_key(Self::key_of(v), 1);
        }
    }

    /// Adds the buckets of `other` to this sketch. Merging is commutative and associative up to the
    /// collapse rule, and exact when neither sketch collapsed.
    pub fn merge(&mut self, other: &Sketch) {
        for (k, c) in other.buckets() {
            self.add_key(k, c);
        }
    }

    /// Total count of all buckets.
    pub fn count(&self) -> u64 {
        self.counts[..self.len as usize]
            .iter()
            .fold(0u64, |a, c| a.saturating_add(*c))
    }

    /// Number of buckets in use.
    pub fn len(&self) -> usize {
        self.len as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The buckets as `(key, count)` pairs, sorted by key.
    pub fn buckets(&self) -> impl Iterator<Item = (u16, u64)> + '_ {
        let n = self.len as usize;
        self.keys[..n]
            .iter()
            .copied()
            .zip(self.counts[..n].iter().copied())
    }

    /// The `q`-quantile (0 <= q <= 1) by nearest rank over the bucket representatives, or `None`
    /// when the sketch is empty.
    pub fn quantile(&self, q: f64) -> Option<f64> {
        let total = self.count();
        if total == 0 {
            return None;
        }
        let q = if q.is_nan() { 0.0 } else { q.clamp(0.0, 1.0) };
        let rank = ((q * total as f64).ceil() as u64).clamp(1, total);

        // Walk the buckets in value order, which is not key order for negative keys.
        let mut order: [(f64, u64); SKETCH_CAP] = [(0.0, 0); SKETCH_CAP];
        let n = self.len as usize;
        for (slot, (k, c)) in order.iter_mut().zip(self.buckets()) {
            *slot = (Self::value_of(k), c);
        }
        order[..n].sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut cum = 0u64;
        for (value, c) in &order[..n] {
            cum = cum.saturating_add(*c);
            if cum >= rank {
                return Some(*value);
            }
        }
        Some(order[n.saturating_sub(1)].0)
    }

    fn add_key(&mut self, key: u16, count: u64) {
        let n = self.len as usize;
        match self.keys[..n].binary_search(&key) {
            Ok(i) => self.counts[i] = self.counts[i].saturating_add(count),
            Err(pos) => {
                if n < SKETCH_CAP {
                    self.keys.copy_within(pos..n, pos + 1);
                    self.counts.copy_within(pos..n, pos + 1);
                    self.keys[pos] = key;
                    self.counts[pos] = count;
                    self.len += 1;
                } else {
                    // Full: collapse into the nearest existing bucket by key (SPEC 5.6).
                    let mut best = 0usize;
                    let mut best_d = u32::MAX;
                    for (i, k) in self.keys[..n].iter().enumerate() {
                        let d = (*k as i32 - key as i32).unsigned_abs();
                        if d < best_d {
                            best_d = d;
                            best = i;
                        }
                    }
                    self.counts[best] = self.counts[best].saturating_add(count);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_keys_are_the_top_sixteen_bits() {
        assert_eq!(Sketch::key_of(1.0), 0x3FF0);
        assert_eq!(Sketch::key_of(-1.0), 0xBFF0);
        assert_eq!(Sketch::key_of(0.0), 0);
        // 1.0 and 1.0625 share the mantissa bucket [1, 1.0625); 1.0625 starts the next one.
        assert_eq!(Sketch::key_of(1.0624), Sketch::key_of(1.0));
        assert_ne!(Sketch::key_of(1.0625), Sketch::key_of(1.0));
    }

    #[test]
    fn representative_is_within_three_percent() {
        let mut x = 0x1234_5678_9abc_def0u64;
        for _ in 0..200_000 {
            // xorshift over a wide range of magnitudes, both signs
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let mant = (x >> 12) as f64 / (1u64 << 52) as f64; // [0, 1)
            let exp = (x % 80) as i32 - 40;
            let sign = if x & (1 << 40) != 0 { -1.0 } else { 1.0 };
            let v = sign * (1.0 + mant) * 2f64.powi(exp);
            let rep = Sketch::value_of(Sketch::key_of(v));
            assert_eq!(rep.is_sign_negative(), v.is_sign_negative());
            assert!(
                (rep - v).abs() <= v.abs() / 32.0 * (1.0 + 1e-12),
                "v={v:e} rep={rep:e}"
            );
        }
    }

    #[test]
    fn quantiles_match_the_exact_order_statistic_within_error() {
        let mut values: Vec<f64> = (0..1000).map(|i| 1000.0 + (i as f64) * 0.1).collect();
        // a few values in a second octave keep it at more than one bucket
        values.extend([2600.0, 2700.0, 2900.0]);
        let mut s = Sketch::EMPTY;
        for v in &values {
            s.insert(*v);
        }
        assert_eq!(s.count(), values.len() as u64);
        assert!(s.len() <= SKETCH_CAP);
        let mut sorted = values.clone();
        sorted.sort_by(f64::total_cmp);
        for q in [0.0, 0.1, 0.5, 0.9, 0.99, 1.0] {
            let rank = ((q * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
            let exact = sorted[rank - 1];
            let got = s.quantile(q).unwrap();
            assert!(
                (got - exact).abs() <= exact.abs() / 32.0 + 1e-9,
                "q={q} exact={exact} got={got}"
            );
        }
    }

    #[test]
    fn merge_equals_inserting_everything_when_nothing_collapses() {
        let a_vals = [1.0, 1.5, 2.0, 3.0];
        let b_vals = [1.0, 8.0, -0.5];
        let mut a = Sketch::EMPTY;
        let mut b = Sketch::EMPTY;
        let mut all = Sketch::EMPTY;
        for v in a_vals {
            a.insert(v);
            all.insert(v);
        }
        for v in b_vals {
            b.insert(v);
            all.insert(v);
        }
        a.merge(&b);
        assert_eq!(a, all);
    }

    #[test]
    fn collapse_keeps_counts_exact_and_size_bounded() {
        let mut s = Sketch::EMPTY;
        // Ten distinct octaves: more buckets than the capacity.
        for e in 0..10 {
            s.insert(2f64.powi(e));
        }
        assert_eq!(s.len(), SKETCH_CAP);
        assert_eq!(s.count(), 10);
        assert!(s.quantile(0.0).is_some());
    }

    #[test]
    fn non_finite_values_are_ignored_and_empty_has_no_quantile() {
        let mut s = Sketch::EMPTY;
        s.insert(f64::NAN);
        s.insert(f64::INFINITY);
        assert!(s.is_empty());
        assert_eq!(s.quantile(0.5), None);
    }

    #[test]
    fn negative_quantiles_follow_value_order() {
        let mut s = Sketch::EMPTY;
        for v in [-100.0, -10.0, -1.0, 5.0] {
            s.insert(v);
        }
        assert!(s.quantile(0.0).unwrap() < -90.0);
        assert!(s.quantile(0.5).unwrap() < 0.0);
        assert!(s.quantile(1.0).unwrap() > 4.0);
    }
}

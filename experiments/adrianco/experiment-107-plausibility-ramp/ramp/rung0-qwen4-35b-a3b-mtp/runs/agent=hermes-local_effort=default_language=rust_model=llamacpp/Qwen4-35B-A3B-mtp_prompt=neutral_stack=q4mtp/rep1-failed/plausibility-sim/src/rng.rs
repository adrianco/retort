//! The simulator's own PRNG (ADR 12): SplitMix64 seeding of xoshiro256**,
//! implemented in-crate so the generated streams never change with a
//! dependency upgrade. This is deliberately a self-contained copy (not a
//! re-export of `plausibility-util`) — the simulator's byte stream is a
//! specification artefact and must not drift.
//!
//! All noise is derived through integer code paths (`next_u64`, `below`,
//! `range_i64`) and converted to `f64` exactly once, so the stream is
//! identical on every platform (IEEE-754 binary64 conversion is exact).

#[derive(Debug, Clone)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        SplitMix64 { state: seed }
    }
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
}

#[derive(Debug, Clone)]
pub struct Rng {
    s: [u64; 4],
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut sm = SplitMix64::new(seed);
        Rng {
            s: [sm.next_u64(), sm.next_u64(), sm.next_u64(), sm.next_u64()],
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        let result = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }

    /// Uniform in `[0, n)`; modulo bias is irrelevant for noise (documented).
    pub fn below(&mut self, n: u64) -> u64 {
        if n <= 1 {
            return 0;
        }
        self.next_u64() % n
    }

    /// Uniform integer in `[lo, hi]` inclusive; empty range yields `lo`.
    pub fn range_i64(&mut self, lo: i64, hi: i64) -> i64 {
        if hi <= lo {
            return lo;
        }
        let span = (hi - lo) as u64;
        lo + (self.next_u64() % (span + 1)) as i64
    }

    /// Uniform double in `[0, 1)` with a 53-bit mantissa.
    pub fn f64_01(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }

    /// Approximate standard normal (Irwin–Hall sum of six uniforms, shifted).
    pub fn gauss(&mut self) -> f64 {
        let mut s = 0.0;
        for _ in 0..6 {
            s += self.f64_01();
        }
        s - 3.0
    }

    pub fn bernoulli(&mut self, p_num: u64, p_den: u64) -> bool {
        if p_den == 0 {
            return false;
        }
        self.below(p_den) < p_num
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix_seed_zero() {
        let mut sm = SplitMix64::new(0);
        assert_eq!(sm.next_u64(), 0xE220A8397B1DCDAF);
    }

    #[test]
    fn deterministic_same_seed() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..10_000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn different_seeds_differ() {
        let mut a = Rng::new(1);
        let mut b = Rng::new(2);
        let mut same = 0;
        for _ in 0..1000 {
            if a.next_u64() == b.next_u64() {
                same += 1;
            }
        }
        assert!(same < 5);
    }

    #[test]
    fn ranges_respected() {
        let mut r = Rng::new(7);
        for _ in 0..10_000 {
            assert!(r.below(10) < 10);
            let f = r.f64_01();
            assert!((0.0..1.0).contains(&f));
            let i = r.range_i64(-5, 5);
            assert!((-5..=5).contains(&i));
        }
        assert_eq!(r.below(0), 0);
        assert_eq!(r.below(1), 0);
    }

    #[test]
    fn gauss_centred() {
        let mut r = Rng::new(99);
        let mut sum = 0.0;
        let n = 50_000;
        for _ in 0..n {
            sum += r.gauss();
        }
        assert!((sum / n as f64).abs() < 0.02);
    }
}

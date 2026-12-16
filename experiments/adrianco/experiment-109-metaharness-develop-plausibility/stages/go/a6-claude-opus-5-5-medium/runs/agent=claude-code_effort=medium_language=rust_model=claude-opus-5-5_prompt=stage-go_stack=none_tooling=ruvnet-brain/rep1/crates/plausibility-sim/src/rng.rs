//! SplitMix64 seeding xoshiro256** (ADR 12). Implemented here so streams never change
//! with a dependency upgrade.

pub struct SplitMix64(pub u64);

impl SplitMix64 {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[derive(Clone)]
pub struct Rng {
    s: [u64; 4],
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut sm = SplitMix64(seed);
        Rng { s: [sm.next(), sm.next(), sm.next(), sm.next()] }
    }

    pub fn next_u64(&mut self) -> u64 {
        let s = &mut self.s;
        let result = s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        result
    }

    /// Uniform in [0, n) for n > 0 (Lemire-free modulo; bias is irrelevant here but
    /// the definition is fixed so streams are stable).
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 {
            0
        } else {
            self.next_u64() % n
        }
    }

    /// Uniform in [-1, 1): 53 random bits, one exact multiply and subtract.
    pub fn unit(&mut self) -> f64 {
        let x = (self.next_u64() >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0);
        x * 2.0 - 1.0
    }

    /// Independent stream for a sub-component.
    pub fn fork(&mut self, salt: u64) -> Rng {
        Rng::new(self.next_u64() ^ salt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_values() {
        // xoshiro256** reference: seeded via SplitMix64(0)
        let mut sm = SplitMix64(0);
        assert_eq!(sm.next(), 0xe220a8397b1dcdaf);
        let mut r = Rng::new(42);
        let a: Vec<u64> = (0..3).map(|_| r.next_u64()).collect();
        let mut r2 = Rng::new(42);
        let b: Vec<u64> = (0..3).map(|_| r2.next_u64()).collect();
        assert_eq!(a, b);
        for _ in 0..1000 {
            let u = r.unit();
            assert!((-1.0..1.0).contains(&u));
        }
    }
}

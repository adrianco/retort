//! SplitMix64 seeding xoshiro256** (ADR 12). Implemented here so streams never
//! change with a dependency upgrade.
#[derive(Clone, Debug)]
pub struct Rng { s: [u64; 4] }

pub fn splitmix64(x: &mut u64) -> u64 {
    *x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut x = seed;
        Rng { s: [splitmix64(&mut x), splitmix64(&mut x), splitmix64(&mut x), splitmix64(&mut x)] }
    }
    pub fn next_u64(&mut self) -> u64 {
        let r = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0]; self.s[3] ^= self.s[1]; self.s[1] ^= self.s[2]; self.s[0] ^= self.s[3];
        self.s[2] ^= t; self.s[3] = self.s[3].rotate_left(45);
        r
    }
    /// Uniform in [0, n) by modulo (SPEC.md §10). n = 0 gives 0.
    pub fn below(&mut self, n: u64) -> u64 { if n == 0 { 0 } else { self.next_u64() % n } }
    /// Uniform integer in [lo, hi].
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 { lo + self.below((hi - lo + 1) as u64) as i64 }
    /// Approximate normal noise as an integer: sum of 4 uniforms in [-r, r], /4 scaled.
    pub fn noise(&mut self, r: i64) -> i64 { (0..4).map(|_| self.range(-r, r)).sum::<i64>() / 2 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_known_values() {
        let mut x = 0u64;
        assert_eq!(splitmix64(&mut x), 0xE220A8397B1DCDAF);
        let mut a = Rng::new(7); let mut b = Rng::new(7);
        for _ in 0..1000 { assert_eq!(a.next_u64(), b.next_u64()); }
        let mut c = Rng::new(8);
        assert_ne!(Rng::new(7).next_u64(), c.next_u64());
    }
    #[test]
    fn range_bounds() {
        let mut r = Rng::new(1);
        for _ in 0..10000 { let v = r.range(-3, 3); assert!((-3..=3).contains(&v)); }
    }
}

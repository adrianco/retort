use plausibility_core::wheel::{Wheel, GRANULARITY_NS, SLOTS};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// The wheel must fire exactly the entries a brute-force scan would fire, at
/// the same times, for any sequence of inserts, removes and advances.
#[test]
fn matches_brute_force_reference() {
    for seed in 1..40u64 {
        let n = 64usize;
        let mut w = Wheel::new(n);
        let mut model: Vec<Option<i64>> = vec![None; n];
        let mut rng = Rng(seed * 7919 + 1);
        let mut now = 0i64;
        for _ in 0..2000 {
            match rng.next() % 4 {
                0 | 1 => {
                    let id = (rng.next() % n as u64) as u32;
                    let span = match rng.next() % 3 {
                        0 => (rng.next() % (3 * GRANULARITY_NS as u64)) as i64,
                        1 => (rng.next() % (SLOTS as u64 * 3 * GRANULARITY_NS as u64)) as i64,
                        _ => (rng.next() % 1_000_000_000) as i64,
                    };
                    let due = now + span - 1_000_000;
                    w.insert(id, due);
                    model[id as usize] = Some(due);
                }
                2 => {
                    let id = (rng.next() % n as u64) as u32;
                    w.remove(id);
                    model[id as usize] = None;
                }
                _ => {
                    now += (rng.next() % (2 * GRANULARITY_NS as u64 * 5)) as i64;
                    let mut fired = Vec::new();
                    w.advance(now, |id, due| fired.push((id, due)));
                    let mut expect = Vec::new();
                    for (id, slot) in model.iter_mut().enumerate() {
                        if let Some(d) = *slot {
                            if d <= now {
                                expect.push((id as u32, d));
                                *slot = None;
                            }
                        }
                    }
                    fired.sort();
                    expect.sort();
                    assert_eq!(fired, expect, "seed {seed} now {now}");
                }
            }
            assert_eq!(w.len(), model.iter().filter(|m| m.is_some()).count());
        }
    }
}

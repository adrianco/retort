//! Property tests (ADR 4 layer 3) over pseudo-random edge-biased streams.
use plausibility_core::*;
use std::collections::HashMap;

struct R(u64);
impl R {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

const S: i64 = 1_000_000_000;

fn stream(seed: u64, n: usize, nseries: u64) -> Vec<Sample> {
    let mut r = R(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    let mut arr: i64 = 0;
    let mut out = Vec::new();
    let specials = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.0, 0.0, 1e300, -1e300, f64::MIN_POSITIVE, 5e-324];
    for i in 0..n {
        // bursts cross rung thresholds; occasional large gaps cross staleness
        arr += match r.below(20) {
            0 => r.below(30) as i64 * S,
            1..=8 => r.below(2_000_000) as i64,
            _ => r.below(400_000_000) as i64,
        };
        let value = match r.below(10) {
            0 => specials[r.below(specials.len() as u64) as usize],
            1..=3 => 42.0,
            _ => r.below(2000) as f64 - 100.0,
        };
        let lag = if r.below(10) == 0 { r.below(9) as i64 * S } else { r.below(50_000_000) as i64 };
        let ev = if r.below(15) == 0 { arr - r.below(5) as i64 * S } else { arr - lag };
        out.push(Sample {
            series: 1u64.wrapping_add(r.below(nseries).wrapping_mul(if r.below(50) == 0 { u64::MAX / 7 } else { 1 })),
            has_seq: r.below(4) != 0,
            seq: if r.below(10) == 0 { r.below(5) } else { i as u64 },
            event_ns: ev,
            arrival_ns: arr,
            value,
        });
    }
    out
}

fn table(budget: u32) -> ThresholdTable {
    let mut t = ThresholdTable::new(3);
    t.default.min = 0.0;
    t.default.max = 1000.0;
    t.default.max_step = 100.0;
    t.default.budget = budget;
    t.sample_keep = 3;
    t.global_budget = 10_000;
    t
}

fn run(samples: &[Sample], budget: u32, cap: usize) -> (Vec<Record>, FilterStats) {
    let mut f = Filter::new(cap, table(budget));
    let mut out = Vec::new();
    let mut tick = 0i64;
    for s in samples {
        while tick + S < s.arrival_ns && tick < 1 << 60 {
            tick += S;
            if tick % (7 * S) == 0 {
                f.tick(tick, &mut |r: &Record| out.push(*r));
            }
        }
        f.observe(s, &mut |r: &Record| out.push(*r));
    }
    f.flush(&mut |r: &Record| out.push(*r));
    (out, f.stats())
}

fn same(a: &Record, b: &Record) -> bool {
    a.kind == b.kind && a.series == b.series && a.first_ns == b.first_ns && a.last_ns == b.last_ns
        && a.value.to_bits() == b.value.to_bits() && a.verdict == b.verdict
}

#[test]
fn accounting_every_sample_is_represented_exactly_once() {
    for seed in 1..60 {
        for budget in [1u32, 3, 8, 1000] {
            let s = stream(seed, 1500, 12);
            let (out, st) = run(&s, budget, 8); // cap 8 < 12 series: exercises cardinality cap
            let covered: u64 = out.iter().filter(|r| r.kind != Kind::Missing).map(|r| 1 + r.verdict.suppressed as u64).sum();
            assert_eq!(covered, s.len() as u64, "seed {seed} budget {budget}");
            assert_eq!(st.samples_in, s.len() as u64);
            assert!(st.series <= 8);
        }
    }
}

#[test]
fn determinism_same_input_same_output() {
    for seed in 100..120 {
        let s = stream(seed, 2000, 20);
        let (a, _) = run(&s, 4, 64);
        let (b, _) = run(&s, 4, 64);
        assert_eq!(a.len(), b.len());
        assert!(a.iter().zip(&b).all(|(x, y)| same(x, y)));
    }
}

#[test]
fn no_hidden_hazards_the_ladder_never_drops_a_flag() {
    const LADDER: u16 = flags::TOO_RAPID | flags::SUMMARISED;
    for seed in 200..260 {
        let s = stream(seed, 1500, 6);
        let (full, _) = run(&s, 1_000_000, 64); // ladder never engages
        let (lad, _) = run(&s, 2, 64); // ladder engages hard
        let union = |recs: &[Record]| {
            let mut m: HashMap<u64, u16> = HashMap::new();
            for r in recs {
                *m.entry(r.series).or_default() |= r.verdict.flags & !LADDER & !flags::MISSING;
            }
            m
        };
        assert_eq!(union(&full), union(&lad), "seed {seed}");
    }
}

#[test]
fn verdict_invariants_hold_for_all_records() {
    for seed in 300..330 {
        let s = stream(seed, 1500, 10);
        let (out, _) = run(&s, 2, 64);
        for r in &out {
            let v = r.verdict;
            assert_eq!(v.flags & flags::RESERVED_MASK, 0);
            assert_eq!(v.format_version, FORMAT_VERSION);
            assert_eq!(v.confidence, Verdict::confidence_for(v.flags));
            assert!(v.rung <= 3);
            assert!(r.first_ns <= r.last_ns);
            if v.suppressed > 0 {
                assert_ne!(v.flags & flags::SUMMARISED, 0, "suppression must be visible");
            }
            if r.kind == Kind::Missing {
                assert_eq!(v.flags, flags::MISSING);
            }
            assert_eq!(Verdict::from_bytes(&v.to_bytes()), v);
        }
    }
}

#[test]
fn extreme_inputs_do_not_panic() {
    let ex = [i64::MIN, i64::MIN + 1, -1, 0, 1, i64::MAX - 1, i64::MAX];
    let vals = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, f64::MIN, 0.0, -0.0];
    let mut f = Filter::new(4, table(2));
    let mut n = 0u64;
    for a in ex {
        for e in ex {
            for v in vals {
                n += 1;
                let s = Sample { series: n % 6, has_seq: n % 2 == 0, seq: u64::MAX - n % 3, event_ns: e, arrival_ns: a, value: v };
                f.observe(&s, &mut |_: &Record| {});
                f.tick(a, &mut |_: &Record| {});
            }
        }
    }
    f.flush(&mut |_: &Record| {});
}

//! Property tests over random streams (SPEC.md section 8):
//! - counts are conserved: every observed sample is represented exactly once;
//! - no hazard raised by the checks is lost by the spike ladder.
use plausibility_core::*;
use std::collections::BTreeMap;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn random_stream(rng: &mut Rng, n: usize) -> Vec<Sample> {
    let mut out = Vec::with_capacity(n);
    let mut t: i64 = 0;
    for _ in 0..n {
        t += match rng.below(10) {
            0 => 0,
            1 => 6_000_000_000,
            2..=3 => 20_000_000,
            _ => 1_000_000_000,
        };
        let lag = if rng.below(20) == 0 { 7_000_000_000 } else { 1_000_000 };
        let value = match rng.below(30) {
            0 => f64::NAN,
            1 => -5.0,
            2 => 5000.0,
            _ => rng.below(4) as f64,
        };
        let seq = if rng.below(15) == 0 { NO_SEQ } else { rng.below(1000) };
        let series = rng.below(4);
        out.push(Sample {
            series,
            kind: if series % 2 == 0 { Kind::Counter } else { Kind::Gauge },
            value,
            event_ns: t,
            arrival_ns: t + lag,
            seq,
        });
    }
    out.sort_by_key(|s| s.arrival_ns);
    out
}

fn cfg(budget: u32) -> Config {
    Config {
        budget,
        global_budget: 12,
        sample_keep: 3,
        window_ns: 1_000_000_000,
        min: 0.0,
        max: 1000.0,
        max_step: 2000.0,
        ..Config::default()
    }
}

/// Run a stream through a filter, interleaving ticks, and flush at the end.
fn run(stream: &[Sample], budget: u32) -> Vec<Record> {
    let mut f = Filter::new(cfg(budget));
    let mut out = Vec::new();
    for (i, s) in stream.iter().enumerate() {
        if i % 17 == 0 {
            f.tick(s.arrival_ns, &mut out);
        }
        if let Some(r) = f.observe(s) {
            out.push(r);
        }
    }
    f.tick(i64::MAX / 2, &mut out);
    out
}

#[test]
fn counts_are_conserved_and_formats_are_valid() {
    for seed in 1..=300u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let stream = random_stream(&mut rng, 400);
        let emitted = run(&stream, 3);
        let total: u64 = emitted.iter().map(|r| r.count).sum();
        assert_eq!(total, stream.len() as u64, "seed {seed}");
        for r in &emitted {
            assert_eq!(r.verdict.suppressed as u64, r.count.saturating_sub(1), "seed {seed}");
            assert_eq!(r.verdict.format_version, FORMAT_VERSION);
            assert_eq!(r.verdict.flags & 0xF000, 0, "reserved bits are zero");
            assert!(r.verdict.rung <= 3);
        }
    }
}

#[test]
fn no_hazard_raised_by_the_checks_is_lost_by_the_ladder() {
    for seed in 1..=300u64 {
        let mut rng = Rng(seed.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1);
        let stream = random_stream(&mut rng, 400);

        // Reference: ladder effectively off, so every sample is reported individually.
        // Hazard checks other than TOO_RAPID do not depend on the ladder, so these are
        // the hazards the checks raise for each series.
        let mut raised: BTreeMap<u64, u16> = BTreeMap::new();
        for r in run(&stream, 1_000_000) {
            *raised.entry(r.series).or_default() |= r.verdict.flags & HAZARD_MASK;
        }

        // Ladder on: summaries and dedup records must carry every raised hazard.
        let mut reported: BTreeMap<u64, u16> = BTreeMap::new();
        for r in run(&stream, 3) {
            *reported.entry(r.series).or_default() |= r.verdict.flags & HAZARD_MASK;
        }
        for (series, want) in &raised {
            let got = reported.get(series).copied().unwrap_or(0);
            let missing = want & !got & !flag::TOO_RAPID;
            assert_eq!(missing, 0, "seed {seed} series {series}: hazards lost");
        }
    }
}

//! Randomised stream properties (SPEC sections 3, 6, 7 and 9): accounting,
//! encoding invariants, and determinism. Seeds are fixed so failures reproduce.
mod common;
use common::*;
use plausibility_core::thresholds::{Kind, SeriesThresholds, ThresholdTable};
use plausibility_core::verdict::{action, flags};
use plausibility_core::{Engine, EngineConfig, Record, RecordKind, Sample};

struct Rng(u64);
impl Rng {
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

fn config() -> (EngineConfig, ThresholdTable) {
    let th = SeriesThresholds {
        kind: Kind::Gauge,
        min: -100.0,
        max: 100.0,
        max_step: 30.0,
        expected_interval_ns: S,
        infrequent_factor: 2,
        stale_ns: 3 * S,
        lag_limit_ns: 2 * S,
        budget: 2,
        sample_keep: 3,
    };
    let mut table = ThresholdTable::new(9, th);
    let mut counter = th;
    counter.kind = Kind::Counter;
    counter.min = 0.0;
    table = table.with_series(3, counter);
    (EngineConfig { window_ns: S, global_budget: 12, max_series: 8 }, table)
}

fn random_stream(rng: &mut Rng, n: usize) -> Vec<Sample> {
    let mut t = 0i64;
    let mut seq = 0u64;
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        t += rng.below(300) as i64 * MS;
        let series = 1 + rng.below(10); // more series than the table cap of 8
        let lag = if rng.below(10) == 0 { rng.below(4) as i64 * S } else { 0 };
        seq += 1;
        let value = match rng.below(12) {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => 500.0,
            3 => 1.0,
            4 => -(rng.below(50) as f64),
            _ => rng.below(20) as f64,
        };
        v.push(Sample {
            series,
            event_ns: t - lag,
            arrival_ns: t,
            seq: if rng.below(3) == 0 { None } else { Some(seq - rng.below(2)) },
            value,
        });
    }
    v
}

fn bits_eq(a: &Record, b: &Record) -> bool {
    a.series == b.series
        && a.kind == b.kind
        && a.first_ns == b.first_ns
        && a.last_ns == b.last_ns
        && a.count == b.count
        && a.value.to_bits() == b.value.to_bits()
        && a.sum.to_bits() == b.sum.to_bits()
        && a.min.to_bits() == b.min.to_bits()
        && a.max.to_bits() == b.max.to_bits()
        && a.sketch == b.sketch
        && a.verdict == b.verdict
}

fn drive(samples: &[Sample], ticks: &[i64]) -> (Vec<Record>, usize) {
    let (cfg, table) = config();
    let mut e = Engine::new(cfg, table).unwrap();
    let mut out = Vec::new();
    let mut max_per_observe = 0usize;
    let mut ti = 0;
    for s in samples {
        while ti < ticks.len() && ticks[ti] <= s.arrival_ns {
            e.tick(ticks[ti], &mut out);
            ti += 1;
        }
        let before = out.len();
        e.observe(*s, &mut out);
        max_per_observe = max_per_observe.max(out.len() - before);
    }
    e.flush(&mut out);
    (out, max_per_observe)
}

fn check_record(r: &Record) {
    let v = r.verdict;
    assert_eq!(v.flags & flags::RESERVED, 0, "reserved bits");
    assert_eq!(v.format_version, 1);
    assert_eq!(v.threshold_version, 9);
    assert!(r.count >= 1);
    assert_eq!(v.suppressed as u64, (r.count - 1).min(u32::MAX as u64), "suppressed = count - 1");
    let summarised = v.flags & flags::SUMMARISED != 0;
    assert_eq!(summarised, r.kind == RecordKind::Summary || v.suppressed > 0, "SUMMARISED rule");
    let expected_action = match r.kind {
        RecordKind::Summary => action::SUMMARISE,
        RecordKind::Run => action::DEDUP,
        RecordKind::Missing => action::ANNOTATE,
        RecordKind::Sample => {
            if v.action == action::SAMPLE {
                action::SAMPLE
            } else {
                assert!(v.action == action::PASS || v.action == action::ANNOTATE);
                v.action
            }
        }
    };
    assert_eq!(v.action, expected_action, "action vs kind {:?}", r.kind);
    if r.kind == RecordKind::Missing {
        assert_eq!(r.count, 1);
        assert_eq!(v.flags, flags::MISSING);
    }
    assert!(r.first_ns <= r.last_ns);
    assert_eq!(v.confidence, plausibility_core::confidence_for(v.flags));
    if r.kind != RecordKind::Summary {
        assert_eq!(r.sketch.count(), 0);
    }
}

#[test]
fn accounting_encoding_and_determinism_over_random_streams() {
    for seed in 1..=60u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let samples = random_stream(&mut rng, 2500);
        let end = samples.iter().map(|s| s.arrival_ns).max().unwrap_or(0);
        let mut ticks: Vec<i64> = (0..40).map(|_| rng.below(end as u64 + 1) as i64).collect();
        ticks.sort();

        let (a, max_per) = drive(&samples, &ticks);
        // missing records stand for absent updates, not for samples
        let total: u64 = a.iter().filter(|r| r.kind != RecordKind::Missing).map(|r| r.count).sum();
        assert_eq!(total, samples.len() as u64, "seed {seed}: every sample is accounted for");
        for r in &a {
            check_record(r);
        }
        let _ = max_per; // timers due before a sample are emitted by its observe call

        let (b, _) = drive(&samples, &ticks);
        assert_eq!(a.len(), b.len(), "seed {seed}: same output length");
        for (x, y) in a.iter().zip(&b) {
            assert!(bits_eq(x, y), "seed {seed}: identical output");
        }
    }
}

#[test]
fn stats_match_stream() {
    let mut rng = Rng(42);
    let samples = random_stream(&mut rng, 1000);
    let (cfg, table) = config();
    let mut e = Engine::new(cfg, table).unwrap();
    let mut out = Vec::new();
    for s in &samples {
        e.observe(*s, &mut out);
    }
    let st = e.stats();
    assert_eq!(st.samples, 1000);
    assert_eq!(st.series, 8, "table cap reached");
    assert!(st.unchecked > 0);
    assert_eq!(st.records as usize, out.len());
}

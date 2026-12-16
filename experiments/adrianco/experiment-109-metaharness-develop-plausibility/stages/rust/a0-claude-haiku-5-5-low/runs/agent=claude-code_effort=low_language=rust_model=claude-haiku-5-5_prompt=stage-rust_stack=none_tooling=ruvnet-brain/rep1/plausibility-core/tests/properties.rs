//! Property tests on seeded random streams (ADR 4, property layer). Each test
//! runs many streams drawn from a fixed-seed generator biased towards edge
//! cases: NaN and infinities, sign flips, counter wraps, sequence gaps,
//! bursts that cross rung thresholds, timestamps near the i64 limits and a
//! series table at its cap.

use plausibility_core::record::Record;
use plausibility_core::table::{Table, Thresholds};
use plausibility_core::verdict::{flag, Action, Verdict};
use plausibility_core::{Engine, Sample};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // SplitMix64: fixed, portable, no dependencies.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

#[derive(Clone, Copy, Debug)]
enum Ev {
    Sample(Sample),
    Tick(i64),
}

fn thresholds() -> Thresholds {
    Thresholds {
        expected_interval_ns: 1_000_000_000,
        min: 0.0,
        max: 1000.0,
        max_step: 200.0,
        monotonic: false,
        max_lag_ns: 2_000_000_000,
    }
}

fn gen_stream(rng: &mut Rng, n: usize, series_count: u64) -> Vec<Ev> {
    let mut out = Vec::with_capacity(n);
    let mut arrival: i64 = rng.below(1_000_000_000) as i64;
    let mut event: i64 = arrival;
    let mut seq: Vec<u64> = vec![0; (series_count + 1) as usize];
    let mut last_value: Vec<f64> = vec![100.0; (series_count + 1) as usize];
    for _ in 0..n {
        if rng.chance(8) {
            arrival += rng.below(4_000_000_000) as i64;
            out.push(Ev::Tick(arrival));
            continue;
        }
        // Bursts: many arrivals in a short span to cross rung thresholds.
        let step = if rng.chance(10) {
            rng.below(2_000_000)
        } else {
            rng.below(1_500_000_000)
        };
        arrival += step as i64;
        event += rng.below(1_200_000_000) as i64 - 100_000_000; // may step backwards
        if rng.chance(3) {
            event -= rng.below(5_000_000_000) as i64; // late event
        }
        let series = 1 + rng.below(series_count);
        let s = series as usize;
        let seq_val = if rng.chance(2) {
            None
        } else if rng.chance(3) {
            Some(seq[s].wrapping_sub(rng.below(3))) // sequence back or repeated
        } else {
            seq[s] += 1 + if rng.chance(5) { rng.below(4) } else { 0 };
            Some(seq[s])
        };
        let value = match rng.below(40) {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => f64::NEG_INFINITY,
            3 => -5.0,
            4 => 1e300,
            5 => -0.0,
            6 => 5000.0,
            7 => last_value[s] + 500.0,       // large step
            8 => (rng.below(1 << 10)) as f64, // counter wrap-like
            _ => {
                let v = (last_value[s] + (rng.below(21) as f64) - 10.0).clamp(0.0, 1000.0);
                last_value[s] = v;
                v
            }
        };
        out.push(Ev::Sample(Sample {
            series,
            event_ns: event,
            arrival_ns: arrival.max(event - 3_000_000_000),
            seq: seq_val,
            value,
        }));
    }
    out
}

fn table(budget: u64, global: u64, series_count: u64) -> Table {
    let mut t = Table::new(3, thresholds());
    t.budget = budget;
    t.global_budget = global;
    t.window_ns = 1_000_000_000;
    t.sample_keep = 4;
    for id in 1..=series_count {
        if id % 2 == 0 {
            t.set_series(
                id,
                Thresholds {
                    monotonic: true,
                    ..thresholds()
                },
            );
        }
    }
    t
}

/// Run a stream; returns the records of each sample (in order) and of ticks.
struct Run {
    per_sample: Vec<Vec<Record>>,
    all: Vec<Record>,
}

fn run(engine: &mut Engine, events: &[Ev]) -> Run {
    let mut per_sample = Vec::new();
    let mut all = Vec::new();
    for ev in events {
        let mut local = Vec::new();
        match ev {
            Ev::Sample(s) => {
                engine.observe(s, &mut |r: &Record| local.push(*r));
                all.extend(local.iter().copied());
                per_sample.push(local);
            }
            Ev::Tick(now) => {
                engine.tick(*now, &mut |r: &Record| all.push(*r));
            }
        }
    }
    engine.finish(&mut |r: &Record| all.push(*r));
    Run { per_sample, all }
}

fn same_record(a: &Record, b: &Record) -> bool {
    a.series == b.series
        && a.action == b.action
        && a.rung == b.rung
        && a.first_ns == b.first_ns
        && a.last_ns == b.last_ns
        && a.count == b.count
        && a.value.to_bits() == b.value.to_bits()
        && a.verdict == b.verdict
        && match (a.summary, b.summary) {
            (None, None) => true,
            (Some(x), Some(y)) => {
                x.finite == y.finite
                    && x.sum.to_bits() == y.sum.to_bits()
                    && x.min.to_bits() == y.min.to_bits()
                    && x.max.to_bits() == y.max.to_bits()
                    && x.sketch == y.sketch
            }
            _ => false,
        }
}

const SERIES: u64 = 6;

#[test]
fn accounting_conserves_every_sample() {
    let mut rng = Rng(0xC0FFEE);
    for _ in 0..300 {
        let n = 50 + rng.below(400) as usize;
        let events = gen_stream(&mut rng, n, SERIES);
        let budget = 1 + rng.below(6);
        let cap = if rng.chance(20) { 3 } else { 64 };
        let mut e = Engine::new(cap, table(budget, 1 + rng.below(30), SERIES)).unwrap();
        let r = run(&mut e, &events);
        for series in 1..=SERIES {
            let samples = events
                .iter()
                .filter(|ev| matches!(ev, Ev::Sample(s) if s.series == series))
                .count() as u64;
            let represented: u64 = r
                .all
                .iter()
                .filter(|x| x.series == series && x.action != Action::Annotate)
                .map(|x| x.count)
                .sum();
            assert_eq!(
                represented, samples,
                "series {series}: every sample is counted exactly once"
            );
        }
        assert_eq!(
            e.stats().samples as usize,
            events
                .iter()
                .filter(|ev| matches!(ev, Ev::Sample(_)))
                .count()
        );
    }
}

#[test]
fn ladder_never_hides_a_hazard() {
    // Engine A never escalates, so its per-sample records carry exactly the
    // check flags of each sample. Engine B escalates. Every hazard that A
    // reports must be present in some record of B that covers the same arrival.
    let mut rng = Rng(0xFACADE);
    let mask = flag::HAZARDS & !flag::TOO_RAPID & !flag::MISSING;
    let mut checked = 0u64;
    let mut ladder_records = 0u64;
    for _ in 0..300 {
        let n = 50 + rng.below(400) as usize;
        let events = gen_stream(&mut rng, n, SERIES);
        let mut a = Engine::new(64, table(u64::MAX, u64::MAX, SERIES)).unwrap();
        let ra = run(&mut a, &events);
        let mut b = Engine::new(64, table(1 + rng.below(4), 1 + rng.below(20), SERIES)).unwrap();
        let rb = run(&mut b, &events);

        let mut sample_iter = events.iter().filter_map(|ev| {
            if let Ev::Sample(s) = ev {
                Some(*s)
            } else {
                None
            }
        });
        for per in &ra.per_sample {
            let s = sample_iter.next().expect("one sample per record group");
            assert_eq!(per.len(), 1, "rung 0 emits exactly one record per sample");
            let need = per[0].verdict.flags & mask;
            if need == 0 {
                continue;
            }
            let mut have = 0u16;
            for r in &rb.all {
                if r.series == s.series && r.first_ns <= s.arrival_ns && s.arrival_ns <= r.last_ns {
                    have |= r.verdict.flags;
                }
            }
            assert_eq!(
                have & need,
                need,
                "sample {s:?} hazards {need:#06x} not carried by any covering record"
            );
            checked += 1;
        }
        ladder_records += rb
            .all
            .iter()
            .filter(|r| r.action != Action::Pass && r.action != Action::Annotate)
            .count() as u64;
    }
    // The test must have teeth: hazards were present and the ladder was exercised.
    assert!(checked > 1_000, "only {checked} hazard checks");
    assert!(
        ladder_records > 1_000,
        "only {ladder_records} ladder records"
    );
}

#[test]
fn verdicts_round_trip_through_the_wire_form() {
    let mut rng = Rng(7);
    for _ in 0..50 {
        let events = gen_stream(&mut rng, 300, SERIES);
        let mut e = Engine::new(64, table(2, 10, SERIES)).unwrap();
        for rec in run(&mut e, &events).all {
            assert_eq!(
                Verdict::from_bytes(&rec.verdict.to_bytes()),
                Ok(rec.verdict)
            );
            assert_eq!(rec.verdict.flags & !flag::DEFINED, 0);
            assert_eq!(
                rec.verdict.suppressed as u64,
                rec.count.saturating_sub(1).min(u32::MAX as u64)
            );
        }
    }
}

#[test]
fn identical_input_gives_identical_records() {
    let mut rng = Rng(99);
    for _ in 0..40 {
        let events = gen_stream(&mut rng, 400, SERIES);
        let mut e1 = Engine::new(64, table(3, 15, SERIES)).unwrap();
        let mut e2 = Engine::new(64, table(3, 15, SERIES)).unwrap();
        let r1 = run(&mut e1, &events).all;
        let r2 = run(&mut e2, &events).all;
        assert_eq!(r1.len(), r2.len());
        assert!(r1.iter().zip(&r2).all(|(a, b)| same_record(a, b)));
    }
}

#[test]
fn extreme_timestamps_and_values_never_panic() {
    let extremes = [i64::MIN, i64::MIN + 1, -1, 0, 1, i64::MAX - 1, i64::MAX];
    let values = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::MAX,
        f64::MIN,
        -0.0,
        0.0,
        1e-320,
    ];
    let mut rng = Rng(3);
    for _ in 0..200 {
        let mut e = Engine::new(4, table(1 + rng.below(3), 2, 3)).unwrap();
        let mut sink = |_: &Record| {};
        for _ in 0..40 {
            let s = Sample {
                series: 1 + rng.below(3),
                event_ns: extremes[rng.below(7) as usize],
                arrival_ns: extremes[rng.below(7) as usize],
                seq: if rng.chance(50) {
                    Some(rng.next())
                } else {
                    None
                },
                value: values[rng.below(8) as usize],
            };
            e.observe(&s, &mut sink);
            if rng.chance(20) {
                e.tick(extremes[rng.below(7) as usize], &mut sink);
            }
        }
        e.finish(&mut sink);
    }
}

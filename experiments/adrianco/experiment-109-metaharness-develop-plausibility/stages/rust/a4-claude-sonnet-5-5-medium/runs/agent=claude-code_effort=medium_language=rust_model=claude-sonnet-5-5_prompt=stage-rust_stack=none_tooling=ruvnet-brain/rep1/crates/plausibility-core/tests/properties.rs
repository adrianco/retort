//! Property tests (hand-rolled PRNG, no dependencies) for the invariants the Lean
//! model will prove (ADR 9): accounting, no hidden hazards, fail-open, determinism,
//! bounded state, reserved bits zero, wire round-trip.
use plausibility_core::flags as F;
use plausibility_core::table::{Kind, SeriesPatch, TablePatch, SEC};
use plausibility_core::wire::{format_record, format_sample, parse_event, parse_record, replay, Event};
use plausibility_core::*;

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

const T0: i64 = 1_800_000_000 * SEC;

/// An edge-biased random stream: bursts, gaps, wraps, NaN, seq gaps and replays.
fn gen_stream(seed: u64, n: usize, nseries: u64) -> Vec<Sample> {
    let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    let mut t = T0;
    let mut out = Vec::with_capacity(n);
    let mut seq = vec![0u64; nseries as usize];
    for _ in 0..n {
        t += match r.below(10) {
            0 => r.below(8 * SEC as u64) as i64,
            1..=5 => r.below(2000) as i64,
            _ => r.below(SEC as u64 / 2) as i64,
        };
        let id = r.below(nseries);
        seq[id as usize] += 1 + if r.below(20) == 0 { r.below(5) } else { 0 };
        let mut q = seq[id as usize];
        if r.below(25) == 0 {
            q = q.saturating_sub(r.below(4));
        }
        let value = match r.below(12) {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => -(r.below(100) as f64),
            3 => 1e300,
            4 => (r.below(4)) as f64,
            _ => (q * 3 + r.below(5)) as f64,
        };
        let lag = if r.below(15) == 0 { r.below(5 * SEC as u64) as i64 } else { r.below(20_000_000) as i64 };
        out.push(Sample {
            series: id * 0x1_0000_0001 + 7,
            seq: if r.below(10) == 0 { None } else { Some(q) },
            event_ns: t - lag,
            arrival_ns: t,
            value,
        });
    }
    out
}

fn run(stream: &[Sample], cap: usize, budget: u32) -> (Vec<Record>, Vec<Verdict>, Stats) {
    let mut c = Core::new(Params { max_series: cap, sketch_pool: 3 });
    c.set_table(&TablePatch {
        version: Some(3),
        sample_keep: Some(3),
        global_budget: Some(50),
        defaults: SeriesPatch { budget: Some(budget), kind: Some(Kind::Counter), min: Some(0.0), ..Default::default() },
        ..Default::default()
    });
    let mut recs = Vec::new();
    let mut vs = Vec::new();
    let mut tick_at = 0i64;
    for s in stream {
        vs.push(c.observe(s, &mut |r| recs.push(*r)));
        if s.arrival_ns - tick_at > SEC {
            tick_at = s.arrival_ns;
            c.tick(s.arrival_ns, &mut |r| recs.push(*r));
        }
    }
    c.flush(&mut |r| recs.push(*r));
    let st = c.stats();
    (recs, vs, st)
}

#[test]
fn accounting_every_sample_is_represented_exactly_once() {
    for seed in 0..60 {
        let stream = gen_stream(seed, 3000, 1 + seed % 9);
        let (recs, vs, st) = run(&stream, 1000, 1 + (seed % 4) as u32);
        let total: u64 = recs.iter().filter(|r| r.kind != RecKind::Missing).map(|r| r.count as u64).sum();
        assert_eq!(total, stream.len() as u64, "seed {seed}");
        assert_eq!(vs.len(), stream.len());
        for r in &recs {
            assert_eq!(r.count, r.verdict.suppressed + 1);
            assert_eq!(r.verdict.flags & F::RESERVED_MASK, 0);
            assert_eq!(r.verdict.confidence, verdict::confidence_for(r.verdict.flags));
            assert_eq!(r.verdict.format_version, 1);
            assert_eq!(r.verdict.threshold_version, 3);
            assert_eq!(r.verdict.suppressed > 0, r.verdict.flags & F::SUMMARISED != 0, "SUMMARISED iff suppressed");
        }
        assert_eq!(st.untracked, 0);
    }
}

#[test]
fn no_hazard_is_hidden_by_suppression() {
    // Every hazard flag raised on an individual verdict appears in some output
    // record of the same series at or after it (OR-ed into runs, summaries, drops).
    for seed in 100..140 {
        let stream = gen_stream(seed, 2000, 4);
        let (recs, vs, _) = run(&stream, 1000, 1);
        let mut by_series: std::collections::HashMap<u64, u16> = Default::default();
        for r in &recs {
            *by_series.entry(r.series).or_default() |= r.verdict.flags;
        }
        let mut raised: std::collections::HashMap<u64, u16> = Default::default();
        for (s, v) in stream.iter().zip(&vs) {
            *raised.entry(s.series).or_default() |= v.flags & F::HAZARD_MASK;
        }
        for (id, fl) in raised {
            assert_eq!(fl & !by_series[&id], 0, "seed {seed} series {id}: hazard hidden");
        }
    }
}

#[test]
fn deterministic_and_bounded_state_with_fail_open_at_the_cap() {
    let stream = gen_stream(4242, 5000, 50);
    let (a, va, sa) = run(&stream, 8, 2);
    let (b, vb, sb) = run(&stream, 8, 2);
    assert_eq!(a.len(), b.len());
    assert!(a.iter().zip(&b).all(|(x, y)| x.same(y)));
    assert_eq!(va, vb);
    assert_eq!(sa, sb);
    assert_eq!(sa.series, 8, "state never exceeds the cap");
    assert!(sa.untracked > 0);
    // fail open: every untracked sample still produced a record with UNCHECKED
    let total: u64 = a.iter().filter(|r| r.kind != RecKind::Missing).map(|r| r.count as u64).sum();
    assert_eq!(total, stream.len() as u64);
    let unchecked = a.iter().filter(|r| r.verdict.flags & F::UNCHECKED != 0).count() as u64;
    assert_eq!(unchecked, sa.untracked);
}

#[test]
fn wire_round_trips_records_and_samples_bit_exactly() {
    let stream = gen_stream(7, 1500, 5);
    let (recs, _, _) = run(&stream, 100, 1);
    for r in &recs {
        let line = format_record(r);
        let back = parse_record(&line).unwrap_or_else(|e| panic!("{e}: {line}"));
        assert!(r.same(&back), "{line}");
    }
    for s in &stream {
        match parse_event(&format_sample(s)).unwrap() {
            Event::Sample(b) => {
                assert_eq!((b.series, b.seq, b.event_ns, b.arrival_ns), (s.series, s.seq, s.event_ns, s.arrival_ns));
                assert!(b.value.to_bits() == s.value.to_bits() || (b.value.is_nan() && s.value.is_nan()));
            }
            e => panic!("{e:?}"),
        }
    }
}

#[test]
fn replay_of_jsonl_matches_direct_use() {
    let text = "\
{\"t\":\"table\",\"version\":2,\"window_ns\":1000000000,\"budget\":2}
{\"t\":\"series\",\"series\":\"9007199254740993\",\"kind\":\"counter\",\"min\":0}
{\"t\":\"sample\",\"series\":\"9007199254740993\",\"seq\":1,\"event_ns\":10,\"arrival_ns\":20,\"value\":5}
{\"t\":\"sample\",\"series\":\"9007199254740993\",\"seq\":2,\"event_ns\":1000000010,\"arrival_ns\":1000000020,\"value\":\"NaN\"}
{\"t\":\"tick\",\"now_ns\":9000000000}
";
    let recs = replay(text, Params { max_series: 10, sketch_pool: 1 }).unwrap();
    assert_eq!(recs.len(), 3);
    assert_eq!(recs[0].series, 9007199254740993);
    assert_eq!(recs[0].verdict.threshold_version, 2);
    assert!(recs[1].verdict.flags & F::CORRUPTED != 0);
    assert_eq!(recs[2].kind, RecKind::Missing);
}

//! Property tests over random edge-biased streams (ADR 4 layer 3).
use plausibility_core::*;
use plausibility_sim::fuzz::stream;

fn run(cfg: &Config, ev: &[(bool, Sample, i64)]) -> (Vec<Record>, Core) {
    let mut c = Core::new(cfg.clone());
    let mut out = vec![];
    for (tick, s, now) in ev {
        if *tick {
            c.tick(*now, |r| out.push(*r));
        } else {
            c.observe(s, |r| out.push(*r));
        }
    }
    c.flush(|r| out.push(*r));
    (out, c)
}

#[test]
fn accounting_never_loses_a_sample() {
    for seed in 0..300 {
        let (cfg, ev) = stream(seed, 400);
        let (out, c) = run(&cfg, &ev);
        let accounted: u64 = out.iter().filter(|r| r.kind != Kind::Missing).map(|r| 1 + r.verdict.suppressed as u64).sum();
        assert_eq!(accounted, c.counters.samples_in, "seed {}", seed);
        assert!(c.series_count() <= cfg.max_series);
    }
}

#[test]
fn deterministic_replay() {
    for seed in 0..50 {
        let (cfg, ev) = stream(seed, 300);
        let a: Vec<[u8; 16]> = run(&cfg, &ev).0.iter().map(|r| r.verdict.to_bytes()).collect();
        let b: Vec<[u8; 16]> = run(&cfg, &ev).0.iter().map(|r| r.verdict.to_bytes()).collect();
        assert_eq!(a, b);
    }
}

#[test]
fn no_hidden_hazards_under_the_ladder() {
    // Hazard flags (other than TOO_RAPID, which the ladder itself governs) seen
    // with an unlimited budget must all still appear when the ladder reduces output.
    let mask = flags::HAZARD_MASK & !flags::TOO_RAPID;
    for seed in 0..300 {
        let (cfg, ev) = stream(seed, 400);
        let wide = Config { budget: u32::MAX / 32, global_budget: u32::MAX, ..cfg.clone() };
        let union = |out: &[Record]| out.iter().filter(|r| r.kind != Kind::Missing).fold(0u16, |m, r| m | (r.verdict.flags & mask));
        let (a, _) = run(&cfg, &ev);
        let (b, _) = run(&wide, &ev);
        assert_eq!(union(&a), union(&b), "seed {}", seed);
    }
}

#[test]
fn reserved_bits_zero_and_version_one() {
    for seed in 0..100 {
        let (cfg, ev) = stream(seed, 300);
        for r in run(&cfg, &ev).0 {
            assert_eq!(r.verdict.flags & flags::RESERVED_MASK, 0);
            assert_eq!(r.verdict.format_version, 1);
            assert_eq!(r.verdict.confidence, confidence(r.verdict.flags));
        }
    }
}

#[test]
fn simulator_scenarios_run_end_to_end() {
    use plausibility_sim::{io, scenario, score, sim};
    let sc = scenario::parse("name=\"x\"\nseed=5\nduration_s=60\n[[inject]]\nhazard=\"missing\"\nseries=\"api.a.requests\"\nstart_s=20\nend_s=40\n").unwrap();
    let g = sim::generate(&sc);
    let out = io::run_stream(&(g.input.join("\n") + "\n")).unwrap();
    let truth: Vec<String> = g.truth.iter().map(|t| t.to_json()).collect();
    let s = score::score(&score::parse_truth(&truth.join("\n")).unwrap(), &score::parse_records(&out).unwrap());
    assert_eq!(s.per_hazard[0].detected, 1);
    assert_eq!(s.fp_flagged, 0);
}

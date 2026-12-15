use super::*;
use plausibility_io::{run_stream, compare, write_input};

fn scen(h: &str, series: u64) -> Scenario {
    Scenario::parse(&format!("name = \"{h}\"\nseed = 3\nduration_s = 40\n[[injection]]\nhazard = \"{h}\"\nseries = [{series}]\nstart_s = 15\nend_s = 25\n")).unwrap()
}

#[test]
fn deterministic_from_seed() {
    let s = scen("delayed", 1001);
    let a = simulate(&s); let b = simulate(&s);
    let la: Vec<String> = a.inputs.iter().map(write_input).collect();
    let lb: Vec<String> = b.inputs.iter().map(write_input).collect();
    assert_eq!(la, lb);
    let mut s2 = s.clone(); s2.seed = 4;
    let lc: Vec<String> = simulate(&s2).inputs.iter().map(write_input).collect();
    assert_ne!(la, lc);
}

#[test]
fn replay_reproduces_outputs() {
    for h in ["too_rapid", "zeroed", "corrupted"] {
        let r = simulate(&scen(h, if h == "zeroed" { 1102 } else { 1002 }));
        compare(&r.outputs, &run_stream(&r.inputs)).unwrap();
    }
}

#[test]
fn clean_run_has_low_false_positives() {
    let s = Scenario::parse("name = \"clean\"\nseed = 1\nduration_s = 60\n").unwrap();
    let r = simulate(&s);
    let sc = score::score(&r.ground_truth, &r.outputs, &r.intervals);
    assert!(sc.fp_total > 1500);
    assert!(sc.fp_rate() < 0.01, "{}", sc.table());
}

#[test]
fn every_single_hazard_detected() {
    let targets = [("missing", 1001), ("zeroed", 1102), ("overflow", 2001), ("corrupted", 1002), ("out_of_order", 3002), ("too_rapid", 1002),
                   ("infrequent", 2102), ("delayed", 3201), ("coordination", 1101), ("degradation", 2202)];
    for (h, id) in targets {
        let mut s = scen(h, id);
        if h == "degradation" { s.duration_ns = 90 * SEC; s.injections[0].start_ns = 20 * SEC; s.injections[0].end_ns = 80 * SEC; }
        let r = simulate(&s);
        let sc = score::score(&r.ground_truth, &r.outputs, &r.intervals);
        let hz = sc.get(Hazard::from_name(h).unwrap());
        assert_eq!(hz.detected, 1, "{h} not detected\n{}", sc.table());
        assert!(sc.fp_rate() < 0.02, "{h}: {}", sc.table());
    }
}

#[test]
fn burst_reaches_every_rung() {
    let r = simulate(&scen("too_rapid", 1002));
    for rung in ["pass", "dedup", "summarise", "sample"] {
        assert!(r.outputs.iter().any(|o| o.series == 1002 && o.verdict.rung.name() == rung), "rung {rung}");
    }
    // Accounting: every delivered sample is represented exactly once.
    let delivered = r.inputs.iter().filter(|i| matches!(i, Input::Sample(_))).count() as u64;
    let represented: u64 = r.outputs.iter().filter(|o| o.kind != plausibility_core::Kind::Missing).map(|o| 1 + o.verdict.suppressed as u64).sum();
    assert_eq!(delivered, represented);
}

#[test]
fn scorer_rules() {
    use plausibility_core::*;
    let inj = Injection { hazard: Hazard::Delayed, series: vec![1], start_ns: 10 * SEC, end_ns: 20 * SEC, derived: false, magnitude: 0 };
    let mk = |series, t, f: u16, kind| Output { series, kind, time_ns: t, first_ns: t - SEC, last_ns: t, value: 0.0, count: 1, sum: 0.0, min: 0.0, max: 0.0,
        verdict: Verdict { confidence: confidence(f), action: Action::Pass, flags: f, suppressed: 1, lag_ms: 0, format_version: 1, rung: Rung::Pass, threshold_version: 0 } };
    let outs = vec![mk(1, 22 * SEC, flags::DELAYED, Kind::Sample), mk(2, 5 * SEC, flags::DELAYED, Kind::Sample), mk(2, 6 * SEC, 0, Kind::Sample), mk(1, 30 * SEC, flags::DELAYED, Kind::Sample)];
    let sc = score::score(&[inj], &outs, &[(1, SEC), (2, SEC)]);
    assert_eq!(sc.get(Hazard::Delayed).detected, 1);
    assert_eq!(sc.get(Hazard::Delayed).ttd_ns, vec![12 * SEC]);
    assert_eq!((sc.fp_flagged, sc.fp_total), (4, 6)); // suppressed=1 -> weight 2 each; record at 30s is outside grace
}

#[test]
fn diffgen_streams_replay_deterministically() {
    for seed in 0..200 {
        let s = diffgen::stream(seed, 300);
        let a = run_stream(&s);
        let b = run_stream(&s);
        compare(&a, &b).unwrap();
        let text: String = s.iter().map(|i| write_input(i) + "\n").collect();
        let back = plausibility_io::parse_inputs(&text).unwrap();
        compare(&a, &run_stream(&back)).unwrap();
    }
}

mod common;
use common::*;
use plausibility_core::verdict::{action, flags};
use plausibility_core::{RecordKind, Sample};

fn budgeted(budget: u32, keep: u32) -> plausibility_core::SeriesThresholds {
    let mut th = gauge();
    th.budget = budget;
    th.sample_keep = keep;
    th.stale_ns = 0;
    th.max = 1e9;
    th
}

fn in_window(series: u64, w: i64, k: i64, n: i64, value: impl Fn(i64) -> f64) -> Vec<Sample> {
    (0..n).map(|i| sample(series, w * S + k * MS + i * MS, value(i))).collect()
}

#[test]
fn rung_one_collapses_identical_run_and_reports_suppression() {
    let mut e = engine_with(budgeted(10, 1));
    let samples = in_window(1, 0, 0, 15, |_| 5.0);
    let first = run(&mut e, &samples);
    let out = flushed(&mut e, first);
    // first 10 are judged one by one; 11..15 collapse into one run
    let runs: Vec<_> = out.iter().filter(|r| r.kind == RecordKind::Run).collect();
    assert_eq!(runs.len(), 1);
    let r = runs[0];
    assert_eq!(r.count, 5);
    assert_eq!(r.verdict.suppressed, 4);
    assert_eq!(r.verdict.action, action::DEDUP);
    assert_eq!(r.verdict.rung, 1);
    assert!(r.verdict.flags & flags::SUMMARISED != 0);
    assert!(r.verdict.flags & flags::TOO_RAPID != 0);
    assert_eq!(total_count(&out), 15);
}

#[test]
fn rung_two_summary_is_exact_for_count_sum_min_max() {
    let mut e = engine_with(budgeted(2, 1));
    // counts 1..=8 are rung 0 or 1; counts 9..=12 are rung 2
    let samples = in_window(1, 0, 0, 12, |i| (i + 1) as f64);
    let first = run(&mut e, &samples);
    let out = flushed(&mut e, first);
    let summaries: Vec<_> = out.iter().filter(|r| r.kind == RecordKind::Summary).collect();
    assert_eq!(summaries.len(), 1);
    let s = summaries[0];
    assert_eq!(s.count, 4);
    assert_eq!(s.sum, 9.0 + 10.0 + 11.0 + 12.0);
    assert_eq!((s.min, s.max, s.value), (9.0, 12.0, 12.0));
    assert_eq!(s.verdict.action, action::SUMMARISE);
    assert_eq!(s.verdict.rung, 2);
    assert_eq!(s.sketch.count(), 4);
    assert_eq!(total_count(&out), 12);
}

#[test]
fn rung_three_keeps_one_in_n_and_reports_dropped() {
    let mut e = engine_with(budgeted(1, 4));
    let samples = in_window(1, 0, 0, 40, |i| i as f64);
    let out = run(&mut e, &samples);
    let kept: Vec<_> = out.iter().filter(|r| r.verdict.action == action::SAMPLE).collect();
    // arrivals 1..=16 are judged at rungs 0 to 2; arrivals 17..=40 (24 of them) are sampled
    assert_eq!(kept.len(), 6, "keeps arrivals 17, 21, 25, 29, 33, 37");
    for r in &kept[1..] {
        assert_eq!(r.count, 4, "each kept record stands for itself plus three dropped");
        assert_eq!(r.verdict.suppressed, 3);
        assert!(r.verdict.flags & flags::SUMMARISED != 0);
    }
    let out = flushed(&mut e, out);
    assert_eq!(total_count(&out), 40, "every sample is accounted for after flush");
}

#[test]
fn escalation_is_immediate_and_deescalation_is_one_rung_per_window() {
    let mut e = engine_with(budgeted(1, 1));
    // window 0: 40 arrivals, so rung 3 from the 17th
    let mut out = run(&mut e, &in_window(1, 0, 0, 40, |i| i as f64 * 0.5));
    // then one arrival in each of windows 1 to 4, closing each window at its end
    for w in 1..=4 {
        e.observe(sample(1, w * S + 500 * MS, 1000.0 + w as f64), &mut out);
        e.tick((w + 1) * S, &mut out);
    }
    // the rung of each window is the rung of the record for its single arrival
    let mut rung_of_window = [255u8; 5];
    for r in out.iter().filter(|r| r.first_ns >= S) {
        rung_of_window[(r.first_ns / S) as usize] = r.verdict.rung;
    }
    assert_eq!(&rung_of_window[1..], &[3, 2, 1, 0], "one rung down per quiet window");
}

#[test]
fn rung_reports_accounting_across_random_bursts() {
    let mut e = engine_with(budgeted(3, 5));
    let mut samples = Vec::new();
    let mut t = 0i64;
    let mut x = 12345u64;
    for _ in 0..3000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        t += (x % 40) as i64 * MS;
        samples.push(sample(1 + (x % 3), t, (x % 7) as f64));
    }
    let out = run(&mut e, &samples);
    let out = flushed(&mut e, out);
    assert_eq!(total_count(&out), samples.len() as u64);
    assert_eq!(e.stats().samples, samples.len() as u64);
}

#[test]
fn rung_one_run_breaks_on_a_different_value() {
    let mut e = engine_with(budgeted(10, 1));
    let mut values: Vec<f64> = (1..=10).map(|v| v as f64).collect(); // rung 0
    values.extend([20.0, 20.0, 21.0, 21.0]); // arrivals 11..=14 are at rung 1
    let samples: Vec<Sample> = values.iter().enumerate().map(|(i, &v)| sample(1, i as i64 * MS, v)).collect();
    let first = run(&mut e, &samples);
    let out = flushed(&mut e, first);
    let runs: Vec<(f64, u64)> = out
        .iter()
        .filter(|r| r.kind == RecordKind::Run)
        .map(|r| (r.value, r.count))
        .collect();
    assert_eq!(runs, vec![(20.0, 2), (21.0, 2)], "identical values only");
    assert_eq!(total_count(&out), 14);
}

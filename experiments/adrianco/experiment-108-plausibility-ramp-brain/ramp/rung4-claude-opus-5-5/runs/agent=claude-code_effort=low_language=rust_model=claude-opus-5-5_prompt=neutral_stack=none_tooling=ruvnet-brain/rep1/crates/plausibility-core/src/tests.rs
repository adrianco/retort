extern crate std;
use super::*;
use std::vec::Vec;

const S: i64 = 1_000_000_000;

fn smp(series: u64, seq: u64, t: i64, v: f64) -> Sample {
    Sample { series, seq, event_ns: t, arrival_ns: t + 10_000_000, value: v, kind: ValueKind::Gauge }
}

fn run(f: &mut Filter, samples: &[Sample]) -> Vec<Record> {
    let mut out = Vec::new();
    for s in samples {
        f.observe(s, |r| out.push(*r));
    }
    out
}

fn steady(n: u64) -> Vec<Sample> {
    (1..=n).map(|i| smp(1, i, i as i64 * S, 10.0 + (i % 3) as f64)).collect()
}

#[test]
fn verdict_roundtrip_and_size() {
    let v = Verdict {
        confidence: 200,
        action: Action::Summarise,
        flags: DELAYED | SUMMARISED,
        suppressed: 0xDEADBEEF,
        lag_ms: 1234,
        format_version: 1,
        rung: 2,
        threshold_version: 7,
    };
    let b = v.to_bytes();
    assert_eq!(b.len(), 16);
    assert_eq!(b[0], 200);
    assert_eq!(b[1], 3);
    assert_eq!(Verdict::from_bytes(&b), Some(v));
    let mut bad = b;
    bad[3] |= 0x10; // reserved bit 12
    assert_eq!(Verdict::from_bytes(&bad), None);
}

#[test]
fn confidence_penalties() {
    assert_eq!(confidence(0), 255);
    assert_eq!(confidence(SUMMARISED), 255);
    assert_eq!(confidence(UNCHECKED), 239);
    assert_eq!(confidence(MISSING), 0);
    assert_eq!(confidence(CORRUPTED | OVERFLOWED), 0);
    assert_eq!(confidence(TOO_RAPID | DELAYED), 255 - 32 - 64);
}

#[test]
fn clean_stream_passes() {
    let mut f = Filter::new(Config { cold_enabled: true, ..Config::default() });
    let out = run(&mut f, &steady(20));
    assert_eq!(out.len(), 20);
    // cold enabled but no table -> unchecked
    assert!(out.iter().all(|r| r.verdict.flags == UNCHECKED && r.verdict.action == Action::Pass));
}

#[test]
fn detects_value_hazards() {
    let mut f = Filter::new(Config::default());
    let mut s = steady(5);
    s.push(smp(1, 6, 6 * S, f64::NAN));
    s.push(smp(1, 7, 7 * S, f64::INFINITY));
    s.push(smp(1, 8, 8 * S, 5e13));
    s.push(Sample { kind: ValueKind::Counter, ..smp(2, 1, S, 100.0) });
    s.push(Sample { kind: ValueKind::Counter, ..smp(2, 2, 2 * S, 50.0) });
    let out = run(&mut f, &s);
    assert!(out[5].verdict.flags & CORRUPTED != 0);
    assert!(out[6].verdict.flags & OVERFLOWED != 0);
    assert!(out[7].verdict.flags & CORRUPTED != 0);
    assert!(out[8].verdict.flags & HAZARD_MASK == 0);
    assert!(out[9].verdict.flags & OVERFLOWED != 0);
}

#[test]
fn detects_out_of_order_and_delay_and_infrequent() {
    let mut f = Filter::new(Config::default());
    let mut s = steady(10);
    s.push(smp(1, 9, 9 * S + 500_000_000, 1.0)); // seq behind
    let mut late = smp(1, 11, 11 * S, 1.0);
    late.arrival_ns += 3 * S;
    s.push(late);
    s.push(smp(1, 12, 20 * S, 1.0)); // long gap
    let out = run(&mut f, &s);
    assert!(out[10].verdict.flags & OUT_OF_ORDER != 0);
    assert!(out[11].verdict.flags & DELAYED != 0);
    assert!(out[12].verdict.flags & INFREQUENT != 0);
    assert!(out[..10].iter().all(|r| r.verdict.flags & HAZARD_MASK == 0));
}

#[test]
fn missing_reported_once_by_tick() {
    let mut f = Filter::new(Config::default());
    run(&mut f, &steady(5));
    let mut out = Vec::new();
    f.tick(6 * S, |r| out.push(*r));
    assert!(out.is_empty());
    f.tick(9 * S, |r| out.push(*r));
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].kind, RecordKind::Missing);
    assert_eq!(out[0].verdict.confidence, 0);
    f.tick(10 * S, |r| out.push(*r));
    assert_eq!(out.len(), 1);
}

#[test]
fn ladder_accounts_for_every_sample() {
    let cfg = Config::default();
    let mut f = Filter::new(cfg);
    // 300 samples in one window: escalates through all rungs.
    let s: Vec<Sample> = (0..300).map(|i| smp(1, i + 1, i as i64 * 1_000_000, (i / 10) as f64)).collect();
    let mut out = run(&mut f, &s);
    f.flush(|r| out.push(*r));
    let total: u64 = out.iter().map(|r| r.count as u64).sum();
    assert_eq!(total, 300);
    assert!(out.iter().all(|r| r.count == r.verdict.suppressed + 1));
    let rungs: Vec<u8> = out.iter().map(|r| r.verdict.rung).collect();
    for r in 0..4 {
        assert!(rungs.contains(&r), "rung {r} missing");
    }
    // summarised records are flagged and too-rapid is never hidden
    for r in &out {
        if r.kind != RecordKind::Sample || r.count > 1 {
            assert!(r.verdict.flags & SUMMARISED != 0);
        }
        if r.verdict.rung > 0 {
            assert!(r.verdict.flags & TOO_RAPID != 0);
        }
    }
    // de-escalation at most one rung per window
    let mut out2 = Vec::new();
    f.observe(&smp(1, 1000, S + 500_000_000, 1.0), |r| out2.push(*r));
    assert!(out2.is_empty());
    f.flush(|r| out2.push(*r));
    assert_eq!(out2[0].verdict.rung, RUNG_SUMMARISE);
}

#[test]
fn cardinality_cap_fails_open() {
    let mut f = Filter::new(Config { max_series: 2, ..Config::default() });
    let s: Vec<Sample> = (0..5).map(|i| smp(100 + i, 1, S, 1.0)).collect();
    let out = run(&mut f, &s);
    assert_eq!(out.len(), 5);
    assert_eq!(f.stats().unchecked_over_cap, 3);
    assert!(out[2..].iter().all(|r| r.verdict.flags & UNCHECKED != 0));
}

#[test]
fn cold_flags_apply_and_expire() {
    let mut f = Filter::new(Config { cold_enabled: true, ..Config::default() });
    f.apply_cold(1, ZEROED | MISSING, 3 * S);
    let out = run(&mut f, &[smp(1, 1, S, 0.0), smp(1, 2, 4 * S, 0.0)]);
    assert_eq!(out[0].verdict.flags, ZEROED); // MISSING masked: not a cold flag
    assert_eq!(out[1].verdict.flags & (ZEROED | UNCHECKED), UNCHECKED);
}

#[test]
fn deterministic() {
    let s = steady(50);
    let a = run(&mut Filter::new(Config::default()), &s);
    let b = run(&mut Filter::new(Config::default()), &s);
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x.verdict, y.verdict);
    }
}

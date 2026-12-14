//! Cold-path hazards and threshold tables (SPEC.md section 13, ADR 8).

use plausibility_core::{action, flags, Config, Filter, Record, Sample, SeriesSpec, ThresholdTable};

const S: i64 = 1_000_000_000;

fn cold_spec() -> SeriesSpec {
    SeriesSpec {
        expected_interval_ns: S,
        cold: true,
        ..SeriesSpec::default()
    }
}

fn sample(series: u64, t_s: i64) -> Sample {
    Sample {
        series,
        event_ns: t_s * S,
        arrival_ns: t_s * S,
        seq: None,
        value: 1.0,
    }
}

fn observe_all(f: &mut Filter, samples: &[Sample]) -> Vec<Record> {
    let mut out = Vec::new();
    for s in samples {
        f.observe(s, &mut |r| out.push(r));
    }
    f.drain(&mut |r| out.push(r));
    out
}

#[test]
fn cold_series_without_table_is_unchecked_never_passed() {
    let mut f = Filter::new(Config::default()).unwrap();
    f.register(1, cold_spec());
    let recs = observe_all(&mut f, &[sample(1, 1), sample(1, 2)]);
    assert!(!recs.is_empty());
    for r in &recs {
        assert_ne!(r.verdict.flags & flags::UNCHECKED, 0, "must be UNCHECKED");
        assert!(r.verdict.confidence < 255);
    }
}

#[test]
fn non_cold_series_is_unaffected_without_table() {
    let mut f = Filter::new(Config::default()).unwrap();
    f.register(
        1,
        SeriesSpec {
            expected_interval_ns: S,
            ..SeriesSpec::default()
        },
    );
    let recs = observe_all(&mut f, &[sample(1, 1), sample(1, 2)]);
    assert!(recs.iter().all(|r| r.verdict.flags == 0));
    assert!(recs.iter().all(|r| r.verdict.confidence == 255));
}

#[test]
fn valid_table_stamps_version_and_cold_flags() {
    let mut f = Filter::new(Config::default()).unwrap();
    f.register(1, cold_spec());
    f.register(2, cold_spec());
    f.install_table(&ThresholdTable {
        version: 7,
        valid_until_ns: 100 * S,
        cold_flags: vec![(1, flags::COORDINATION), (2, flags::DEGRADATION)],
    });
    let recs = observe_all(&mut f, &[sample(1, 1), sample(2, 1)]);
    let r1 = recs.iter().find(|r| r.series == 1).unwrap();
    let r2 = recs.iter().find(|r| r.series == 2).unwrap();
    assert_ne!(r1.verdict.flags & flags::COORDINATION, 0);
    assert_eq!(r1.verdict.flags & flags::UNCHECKED, 0);
    assert_ne!(r2.verdict.flags & flags::DEGRADATION, 0);
    assert_eq!(r1.verdict.threshold_version, 7);
    assert_eq!(r2.verdict.threshold_version, 7);
}

#[test]
fn expired_table_makes_cold_series_unchecked() {
    let mut f = Filter::new(Config::default()).unwrap();
    f.register(1, cold_spec());
    f.install_table(&ThresholdTable {
        version: 2,
        valid_until_ns: 5 * S,
        cold_flags: vec![(1, flags::COORDINATION)],
    });
    let recs = observe_all(&mut f, &[sample(1, 5), sample(1, 6)]);
    let fresh = recs.iter().find(|r| r.end_ns == 5 * S).unwrap();
    let stale = recs.iter().find(|r| r.end_ns == 6 * S).unwrap();
    assert_eq!(fresh.verdict.flags & flags::UNCHECKED, 0);
    assert_ne!(stale.verdict.flags & flags::UNCHECKED, 0);
    assert_eq!(stale.verdict.flags & flags::COORDINATION, 0);
}

#[test]
fn installing_a_table_replaces_the_previous_one_as_a_whole() {
    let mut f = Filter::new(Config::default()).unwrap();
    f.register(1, cold_spec());
    f.install_table(&ThresholdTable {
        version: 1,
        valid_until_ns: 100 * S,
        cold_flags: vec![(1, flags::ZEROED)],
    });
    f.install_table(&ThresholdTable {
        version: 2,
        valid_until_ns: 100 * S,
        cold_flags: vec![],
    });
    let recs = observe_all(&mut f, &[sample(1, 1)]);
    assert_eq!(recs[0].verdict.flags & flags::ZEROED, 0);
    assert_eq!(recs[0].verdict.threshold_version, 2);
    f.clear_table();
    let recs = observe_all(&mut f, &[sample(1, 2)]);
    assert_ne!(recs[0].verdict.flags & flags::UNCHECKED, 0);
    assert_eq!(recs[0].verdict.action, action::PASS);
}

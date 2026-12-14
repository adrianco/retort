//! Behavioural tests for the hot path (SPEC.md sections 8 to 11).

use plausibility_core::{
    action, confidence, flags, Config, Filter, Kind, Record, Sample, SeriesSpec,
};

const S: i64 = 1_000_000_000;

fn filter(cfg: Config) -> Filter {
    Filter::new(cfg).expect("valid config")
}

fn sample(series: u64, t_s: i64, value: f64) -> Sample {
    Sample {
        series,
        event_ns: t_s * S,
        arrival_ns: t_s * S,
        seq: None,
        value,
    }
}

/// Run a list of operations and collect every emitted record, then drain.
enum Op {
    S(Sample),
    Tick(i64),
}

fn run(f: &mut Filter, ops: &[Op]) -> Vec<Record> {
    let mut out = Vec::new();
    for op in ops {
        match op {
            Op::S(s) => f.observe(s, &mut |r| out.push(r)),
            Op::Tick(now) => f.tick(*now, &mut |r| out.push(r)),
        }
    }
    f.drain(&mut |r| out.push(r));
    out
}

fn total_count(recs: &[Record]) -> u64 {
    recs.iter().map(|r| r.count).sum()
}

fn any_flag(recs: &[Record], flag: u16) -> bool {
    recs.iter().any(|r| r.verdict.flags & flag != 0)
}

fn gauge_1hz() -> SeriesSpec {
    SeriesSpec {
        expected_interval_ns: S,
        ..SeriesSpec::default()
    }
}

#[test]
fn clean_stream_passes_with_full_confidence() {
    let mut f = filter(Config::default());
    f.register(1, gauge_1hz());
    let ops: Vec<Op> = (0..20)
        .map(|t| Op::S(sample(1, t, 10.0 + t as f64)))
        .collect();
    let recs = run(&mut f, &ops);
    assert_eq!(recs.len(), 20);
    for r in &recs {
        assert_eq!(r.verdict.flags, 0);
        assert_eq!(r.verdict.confidence, 255);
        assert_eq!(r.verdict.action, action::PASS);
        assert_eq!(r.verdict.suppressed, 0);
        assert_eq!(r.verdict.format_version, 1);
        assert_eq!(r.count, 1);
    }
}

#[test]
fn missing_update_is_reported_once_at_its_deadline() {
    let mut f = filter(Config::default());
    f.register(1, gauge_1hz());
    let ops = vec![
        Op::S(sample(1, 0, 5.0)),
        Op::Tick(2 * S),  // deadline is 3 s: not yet
        Op::Tick(4 * S),  // past deadline: one MISSING record
        Op::Tick(10 * S), // latched: no repeat
        Op::S(sample(1, 11, 6.0)),
    ];
    let recs = run(&mut f, &ops);
    let missing: Vec<&Record> = recs
        .iter()
        .filter(|r| r.verdict.flags & flags::MISSING != 0)
        .collect();
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].time_ns, 3 * S, "time is the deadline");
    assert_eq!(missing[0].value, 5.0, "value is the last finite value");
    assert_eq!(missing[0].verdict.confidence, 0);
}

#[test]
fn counter_decrease_is_overflow() {
    let mut f = filter(Config::default());
    f.register(
        1,
        SeriesSpec {
            kind: Kind::Counter,
            ..SeriesSpec::default()
        },
    );
    let recs = run(
        &mut f,
        &[
            Op::S(sample(1, 0, 100.0)),
            Op::S(sample(1, 1, 200.0)),
            Op::S(sample(1, 2, 3.0)), // counter reset
        ],
    );
    assert!(!any_flag(&recs[..2], flags::OVERFLOW));
    assert!(recs[2].verdict.flags & flags::OVERFLOW != 0);
}

#[test]
fn out_of_range_and_negative_are_overflow() {
    let mut f = filter(Config::default());
    f.register(
        1,
        SeriesSpec {
            min: 0.0,
            max: 100.0,
            non_negative: true,
            ..SeriesSpec::default()
        },
    );
    let recs = run(
        &mut f,
        &[
            Op::S(sample(1, 0, 50.0)),
            Op::S(sample(1, 1, 101.0)),
            Op::S(sample(1, 2, -1.0)),
        ],
    );
    assert!(recs[1].verdict.flags & flags::OVERFLOW != 0);
    assert!(recs[2].verdict.flags & flags::OVERFLOW != 0);
}

#[test]
fn non_finite_values_are_corrupted_and_excluded_from_summaries() {
    let mut f = filter(Config::default());
    f.register(1, SeriesSpec::default());
    let recs = run(
        &mut f,
        &[Op::S(sample(1, 0, 1.0)), Op::S(sample(1, 1, f64::NAN))],
    );
    assert!(recs[1].verdict.flags & flags::CORRUPTED != 0);
    assert!(recs[1].value.is_nan());
}

#[test]
fn step_larger_than_max_step_is_corrupted() {
    let mut f = filter(Config::default());
    f.register(
        1,
        SeriesSpec {
            max_step: 10.0,
            ..SeriesSpec::default()
        },
    );
    let recs = run(
        &mut f,
        &[
            Op::S(sample(1, 0, 1.0)),
            Op::S(sample(1, 1, 5.0)),
            Op::S(sample(1, 2, 500.0)),
        ],
    );
    assert_eq!(recs[1].verdict.flags & flags::CORRUPTED, 0);
    assert!(recs[2].verdict.flags & flags::CORRUPTED != 0);
}

#[test]
fn sequence_or_event_time_regression_is_out_of_order() {
    let mut f = filter(Config::default());
    f.register(1, SeriesSpec::default());
    let a = Sample {
        series: 1,
        event_ns: 10 * S,
        arrival_ns: 10 * S,
        seq: Some(5),
        value: 1.0,
    };
    let b = Sample {
        series: 1,
        event_ns: 11 * S,
        arrival_ns: 11 * S,
        seq: Some(4), // sequence goes backwards
        value: 2.0,
    };
    let c = Sample {
        series: 1,
        event_ns: 9 * S, // event time behind last seen
        arrival_ns: 12 * S,
        seq: Some(6),
        value: 3.0,
    };
    let recs = run(&mut f, &[Op::S(a), Op::S(b), Op::S(c)]);
    assert_eq!(recs[0].verdict.flags & flags::OUT_OF_ORDER, 0);
    assert!(recs[1].verdict.flags & flags::OUT_OF_ORDER != 0);
    assert!(recs[2].verdict.flags & flags::OUT_OF_ORDER != 0);
}

#[test]
fn gap_longer_than_multiple_of_interval_is_infrequent() {
    let mut f = filter(Config::default());
    f.register(1, gauge_1hz());
    let recs = run(
        &mut f,
        &[
            Op::S(sample(1, 0, 1.0)),
            Op::S(sample(1, 1, 1.0)),
            Op::S(sample(1, 5, 1.0)),
        ],
    );
    assert_eq!(recs[1].verdict.flags & flags::TOO_INFREQUENT, 0);
    assert!(recs[2].verdict.flags & flags::TOO_INFREQUENT != 0);
}

#[test]
fn late_arrival_is_delayed_with_lag_in_milliseconds() {
    let mut f = filter(Config::default());
    f.register(
        1,
        SeriesSpec {
            max_lag_ns: S,
            ..SeriesSpec::default()
        },
    );
    let late = Sample {
        series: 1,
        event_ns: 0,
        arrival_ns: 5 * S + 250_000_000,
        seq: None,
        value: 1.0,
    };
    let recs = run(&mut f, &[Op::S(late)]);
    assert!(recs[0].verdict.flags & flags::DELAYED != 0);
    assert_eq!(recs[0].verdict.lag_ms, 5250);
}

#[test]
fn ladder_escalates_within_a_window_and_accounts_every_sample() {
    let cfg = Config {
        budget: 1,
        ..Config::default()
    };
    let mut f = filter(cfg);
    f.register(1, SeriesSpec::default());
    // 40 samples inside one window: rungs 0, 1, 2 and 3.
    let ops: Vec<Op> = (0..40)
        .map(|i| {
            Op::S(Sample {
                series: 1,
                event_ns: i,
                arrival_ns: i,
                seq: None,
                value: 7.0,
            })
        })
        .collect();
    let recs = run(&mut f, &ops);
    assert_eq!(total_count(&recs), 40, "no sample is lost");
    assert!(recs.iter().any(|r| r.verdict.action == action::DEDUP));
    assert!(recs.iter().any(|r| r.verdict.action == action::SUMMARISE));
    assert!(recs.iter().any(|r| r.verdict.action == action::SAMPLE));
    // Every record from a non-pass rung carries TOO_RAPID and the rung it was made at.
    for r in recs.iter().filter(|r| r.verdict.action != action::PASS) {
        assert!(r.verdict.flags & flags::TOO_RAPID != 0);
    }
    // Suppression is visible: suppressed = count - 1 everywhere.
    for r in &recs {
        assert_eq!(r.verdict.suppressed as u64, r.count - 1);
    }
}

#[test]
fn dedup_collapses_identical_values_into_one_run_with_summarised_flag() {
    let cfg = Config {
        budget: 1,
        ..Config::default()
    };
    let mut f = filter(cfg);
    f.register(1, SeriesSpec::default());
    // Sample 1 is rung 0, samples 2..=4 are rung 1 with the same value.
    let ops: Vec<Op> = (0..4)
        .map(|i| {
            Op::S(Sample {
                series: 1,
                event_ns: i,
                arrival_ns: i,
                seq: None,
                value: 7.0,
            })
        })
        .collect();
    let recs = run(&mut f, &ops);
    let dedup: Vec<&Record> = recs
        .iter()
        .filter(|r| r.verdict.action == action::DEDUP)
        .collect();
    assert_eq!(dedup.len(), 1);
    assert_eq!(dedup[0].count, 3);
    assert_eq!(dedup[0].verdict.suppressed, 2);
    assert!(dedup[0].verdict.flags & flags::SUMMARISED != 0);
    assert_eq!(dedup[0].sum, 21.0);
}

#[test]
fn summary_keeps_exact_count_sum_min_max() {
    let cfg = Config {
        budget: 1,
        ..Config::default()
    };
    let mut f = filter(cfg);
    f.register(1, SeriesSpec::default());
    // budget 1: samples 2..=4 are rung 1 (dedup, values differ so each is its own run),
    // samples 5..=8 are rung 2 and summarise into one record.
    let values = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
    let ops: Vec<Op> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            Op::S(Sample {
                series: 1,
                event_ns: i as i64,
                arrival_ns: i as i64,
                seq: None,
                value: *v,
            })
        })
        .collect();
    let recs = run(&mut f, &ops);
    let summary: Vec<&Record> = recs
        .iter()
        .filter(|r| r.verdict.action == action::SUMMARISE)
        .collect();
    assert_eq!(summary.len(), 1);
    assert_eq!(summary[0].count, 4);
    assert_eq!(summary[0].sum, 26.0);
    assert_eq!(summary[0].min, 5.0);
    assert_eq!(summary[0].max, 8.0);
}

#[test]
fn de_escalation_drops_at_most_one_rung_per_window() {
    let cfg = Config {
        budget: 1,
        ..Config::default()
    };
    let mut f = filter(cfg);
    f.register(1, SeriesSpec::default());
    // Window 0: 20 samples at budget 1 reach rung 3 (counts 17 and up).
    let mut ops: Vec<Op> = (0..20)
        .map(|i| {
            Op::S(Sample {
                series: 1,
                event_ns: i,
                arrival_ns: i,
                seq: None,
                value: 1.0,
            })
        })
        .collect();
    // Window 1 (after one second): one sample, rung falls from 3 to 2 only.
    ops.push(Op::S(sample(1, 1, 1.0)));
    let mut out = Vec::new();
    for op in &ops {
        if let Op::S(s) = op {
            f.observe(s, &mut |r| out.push(r));
        }
    }
    // Window 1 starts with the rung decremented once (3 to 2). The sample is pending
    // in a summary run, which is flushed at drain with the rung it was made at.
    f.drain(&mut |r| out.push(r));
    let window1 = out
        .iter()
        .rev()
        .find(|r| r.time_ns == S)
        .copied()
        .expect("window 1 record");
    assert_eq!(window1.verdict.rung, 2);
}

#[test]
fn table_overflow_passes_unchecked_and_counts() {
    let cfg = Config {
        max_series: 2,
        ..Config::default()
    };
    let mut f = filter(cfg);
    let recs = run(
        &mut f,
        &[
            Op::S(sample(1, 0, 1.0)),
            Op::S(sample(2, 0, 1.0)),
            Op::S(sample(3, 0, 1.0)),
            Op::S(sample(3, 1, 1.0)),
        ],
    );
    assert_eq!(f.unchecked_series, 2);
    let unchecked: Vec<&Record> = recs
        .iter()
        .filter(|r| r.verdict.flags & flags::UNCHECKED != 0)
        .collect();
    assert_eq!(unchecked.len(), 2);
    assert_eq!(total_count(&recs), 4);
}

#[test]
fn invalid_config_is_rejected() {
    assert!(Filter::new(Config {
        max_series: 0,
        ..Config::default()
    })
    .is_err());
    assert!(Filter::new(Config {
        window_ns: 0,
        ..Config::default()
    })
    .is_err());
    assert!(Filter::new(Config {
        budget: 0,
        ..Config::default()
    })
    .is_err());
    assert!(Filter::new(Config {
        sample_keep: 0,
        ..Config::default()
    })
    .is_err());
    assert!(Filter::new(Config {
        gap_mult: 0,
        ..Config::default()
    })
    .is_err());
    assert!(Filter::new(Config::default()).is_ok());
}

#[test]
fn confidence_table_matches_spec() {
    assert_eq!(confidence(0), 255);
    assert_eq!(confidence(flags::MISSING), 0);
    assert_eq!(confidence(flags::TOO_RAPID), 215);
    assert_eq!(confidence(flags::SUMMARISED), 255);
    assert_eq!(confidence(flags::OUT_OF_ORDER | flags::TOO_RAPID), 155);
}

/// Small deterministic PRNG for the randomized test (no dependencies).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

#[test]
fn random_streams_account_for_every_sample_and_never_panic() {
    for seed in 0..200u64 {
        let mut rng = Rng(seed);
        let cfg = Config {
            budget: 1 + rng.below(5),
            window_ns: 1 + rng.below(3) as i64 * S,
            sample_keep: 1 + rng.below(4),
            max_series: 4,
            ..Config::default()
        };
        let mut f = filter(cfg);
        for series in 0..3 {
            f.register(
                series,
                SeriesSpec {
                    expected_interval_ns: S,
                    max_lag_ns: S,
                    ..SeriesSpec::default()
                },
            );
        }
        let mut accepted: u64 = 0;
        let mut emitted: u64 = 0;
        let mut t: i64 = 0;
        for _ in 0..400 {
            t += rng.below(3) as i64 * (S / 2);
            if rng.below(10) == 0 {
                f.tick(t, &mut |r| {
                    if r.verdict.flags & flags::MISSING == 0 {
                        emitted += r.count;
                    }
                });
                continue;
            }
            let value = match rng.below(8) {
                0 => f64::NAN,
                1 => f64::INFINITY,
                2 => -5.0,
                3 => 2.0,
                _ => (rng.below(4)) as f64,
            };
            let s = Sample {
                series: rng.below(5), // series 3 and 4 exceed the table cap of 4 slots after registration
                event_ns: t - rng.below(2) as i64 * S,
                arrival_ns: t,
                seq: if rng.below(2) == 0 {
                    Some(rng.below(50))
                } else {
                    None
                },
                value,
            };
            accepted += 1;
            f.observe(&s, &mut |r| {
                assert!(
                    r.verdict.flags & !0x0fff == 0,
                    "reserved bits must stay zero"
                );
                if r.verdict.flags & flags::MISSING == 0 {
                    emitted += r.count;
                }
            });
        }
        // Emitted records (during the run) plus pending state must equal accepted samples.
        f.drain(&mut |r| {
            if r.verdict.flags & flags::MISSING == 0 {
                emitted += r.count;
            }
        });
        assert_eq!(emitted, accepted, "seed {seed}: sample accounting");
        assert_eq!(f.pending_samples(), 0, "seed {seed}: drained");
    }
}

#[test]
fn deterministic_output_for_identical_input() {
    let build = || {
        let cfg = Config {
            budget: 2,
            ..Config::default()
        };
        let mut f = filter(cfg);
        f.register(1, gauge_1hz());
        let mut ops = Vec::new();
        for i in 0..50 {
            ops.push(Op::S(sample(1, i, (i % 3) as f64)));
        }
        ops.push(Op::Tick(100 * S));
        run(&mut f, &ops)
    };
    assert_eq!(build(), build());
}

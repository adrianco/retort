use plausibility_core::*;

fn s(series: u64, event_ns: i64, arrival_ns: i64, value: f64) -> Sample {
    Sample {
        series,
        event_ns,
        arrival_ns,
        seq: None,
        value,
        version: None,
    }
}
fn table(json: &str) -> ThresholdTable {
    table_from_json(json).unwrap()
}
fn default_filter(max: usize) -> Filter {
    Filter::new(max, ThresholdTable::default())
}

#[test]
fn verdict_byte_layout_and_penalties() {
    let v = Verdict::new(Action::Annotate, 8 | 1, 3, 42, 1, 7);
    assert_eq!(v.confidence, 255 - 30 - 40);
    let b = v.to_bytes();
    assert_eq!(b[0], 185);
    assert_eq!(b[1], 1);
    assert_eq!(u16::from_le_bytes([b[2], b[3]]), 9);
    assert_eq!(u32::from_le_bytes([b[4], b[5], b[6], b[7]]), 3);
    assert_eq!(u32::from_le_bytes([b[8], b[9], b[10], b[11]]), 42);
    assert_eq!(b[12], 1);
    assert_eq!(b[13], 1);
    assert_eq!(u16::from_le_bytes([b[14], b[15]]), 7);
    assert_eq!(Verdict::from_bytes(&b), Some(v));
    assert_eq!(
        penalty(0x03FF),
        40 + 35 + 35 + 30 + 25 + 20 + 25 + 20 + 30 + 35
    );
    assert_eq!(confidence_for_flags(1024 | 2048), 255);
}

#[test]
fn clean_stream_no_flags() {
    let mut f = default_filter(10);
    for i in 0..5i64 {
        let out = f.observe(&s(1, i * 1_000_000_000, i * 1_000_000_000, 1.0 + i as f64));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].flags, 0);
        assert_eq!(out[0].action, Action::Pass);
    }
}

#[test]
fn check_corrupt_range_and_nan() {
    let mut f = Filter::new(
        10,
        table(
            r#"{"version":1,"cold_enabled":false,"defaults":{"max_value":10},"per_series":[],"clusters":{}}"#,
        ),
    );
    let out = f.observe(&s(1, 0, 0, 11.0));
    assert!(out[0].flags & 8 != 0);
    let mut f2 = default_filter(10);
    let out = f2.observe(&s(1, 0, 0, f64::INFINITY));
    assert!(out[0].flags & 8 != 0);
}

#[test]
fn check_overflow_counter_and_max_step() {
    let mut f = Filter::new(
        10,
        table(
            r#"{"version":1,"cold_enabled":false,"defaults":{"is_counter":true,"max_step":1},"per_series":[],"clusters":{}}"#,
        ),
    );
    f.observe(&s(1, 0, 0, 10.0));
    let out = f.observe(&s(1, 1_000_000_000, 1_000_000_000, 5.0));
    assert!(out[0].flags & 4 != 0, "overflow, flags={}", out[0].flags);
    assert!(out[0].flags & 8 != 0, "max_step, flags={}", out[0].flags);
}

#[test]
fn check_out_of_order_seq_and_event() {
    let mut f = default_filter(10);
    f.observe(&Sample {
        series: 1,
        event_ns: 100,
        arrival_ns: 100,
        seq: Some(5),
        value: 1.0,
        version: None,
    });
    let out = f.observe(&Sample {
        series: 1,
        event_ns: 50,
        arrival_ns: 150,
        seq: Some(5),
        value: 1.0,
        version: None,
    });
    assert!(out[0].flags & 16 != 0);
}

#[test]
fn check_infrequent_and_delayed() {
    let mut f = default_filter(10);
    f.observe(&s(1, 0, 0, 1.0));
    let out = f.observe(&s(1, 10_000_000_000, 10_000_000_000, 1.0));
    assert!(out.iter().any(|r| r.flags & 64 != 0), "infrequent flags={:?}", out.iter().map(|r| r.flags).collect::<Vec<_>>());
    let mut f2 = default_filter(10);
    f2.observe(&s(1, 0, 0, 1.0));
    let out = f2.observe(&s(1, 1_000_000_000, 1_000_000_000 + 1_000_000_000, 1.0));
    assert!(out[0].flags & 128 != 0, "delayed flags={}", out[0].flags);
}

#[test]
fn missing_via_tick() {
    let mut f = default_filter(10);
    f.observe(&s(1, 0, 0, 1.0));
    let out = f.tick(3_000_000_000);
    assert_eq!(out.len(), 1);
    assert!(out[0].flags & 1 != 0);
    assert!(matches!(out[0].kind, RecordKind::Value(None)));
    assert_eq!(record_to_json(&out[0]).contains("\"value\":null"), true);
    assert_eq!(f.tick(4_000_000_000).len(), 0, "missing fires once");
}

#[test]
fn ladder_dedup_run_flush() {
    let mut f = Filter::new(
        10,
        table(
            r#"{"version":1,"cold_enabled":false,"defaults":{"budget":2,"window_ns":100000000000},"per_series":[],"clusters":{}}"#,
        ),
    );
    let mut all = Vec::new();
    for i in 0..5i64 {
        all.extend(f.observe(&s(1, i * 1_000_000_000, i * 1_000_000_000, 7.0)));
    }
    all.extend(f.flush());
    let dedup: Vec<_> = all.iter().filter(|r| r.action == Action::Dedup).collect();
    assert_eq!(dedup.len(), 1);
    assert_eq!(dedup[0].suppressed, 2);
    assert!(dedup[0].flags & 2048 != 0);
    if let RecordKind::Dedup { value, run } = &dedup[0].kind {
        assert_eq!(*value, 7.0);
        assert_eq!(run.count, 3);
    }
}

#[test]
fn summarise_counts_sum_sketch() {
    let mut f = Filter::new(
        10,
        table(
            r#"{"version":1,"cold_enabled":false,"defaults":{"budget":1,"window_ns":100000000000},"per_series":[],"clusters":{}}"#,
        ),
    );
    for i in 0..6i64 {
        f.observe(&s(1, i * 1_000_000_000, i * 1_000_000_000, (i + 1) as f64));
    }
    let flushed = f.flush();
    let sum_rec = flushed
        .iter()
        .find(|r| r.action == Action::Summarise)
        .expect("summary record");
    if let RecordKind::Summary(sum) = &sum_rec.kind {
        // Samples 1-2 rung0, 3-4 rung1 dedup singles, 5-6 rung2 summary.
        assert_eq!(sum.count, 2);
        assert_eq!(sum.sum, 11.0);
        assert_eq!(sum.min, 5.0);
        assert_eq!(sum.max, 6.0);
        assert_eq!(sum.last, 6.0);
        assert_eq!(sum.sketch.len(), 2048);
        assert!(sum.sketch.iter().sum::<u32>() >= 2);
    } else {
        panic!("expected summary kind");
    }
}

#[test]
fn sample_rung_suppressed_accounting() {
    let mut f = Filter::new(
        10,
        table(
            r#"{"version":1,"cold_enabled":false,"defaults":{"budget":1,"window_ns":100000000000,"sample_keep":4},"per_series":[],"clusters":{}}"#,
        ),
    );
    let mut samples = Vec::new();
    for i in 0..20i64 {
        samples.extend(f.observe(&s(1, i * 1_000_000_000, i * 1_000_000_000, (i + 1) as f64)));
    }
    let kept: Vec<_> = samples.iter().filter(|r| r.action == Action::Sample).collect();
    assert_eq!(kept.len(), 1, "rung3 keeps every 4th; 17..20 => only 20 kept");
    assert_eq!(kept[0].suppressed, 3);
}

#[test]
fn global_too_rapid() {
    let mut f = Filter::new(
        100,
        table(
            r#"{"version":1,"cold_enabled":false,"defaults":{"budget":1000,"global_budget":2},"per_series":[],"clusters":{}}"#,
        ),
    );
    f.observe(&s(1, 0, 0, 1.0));
    f.observe(&s(2, 0, 0, 1.0));
    let out = f.observe(&s(3, 0, 0, 1.0));
    assert!(out[0].flags & 32 != 0, "flags={}", out[0].flags);
}

#[test]
fn cap_unchecked() {
    let mut f = Filter::new(1, ThresholdTable::default());
    f.observe(&s(1, 0, 0, 1.0));
    let out = f.observe(&s(2, 0, 0, 1.0));
    assert_eq!(out[0].action, Action::Pass);
    assert!(out[0].flags & 1024 != 0);
    assert_eq!(f.stats().new_series_unchecked, 1);
    let mut f0 = Filter::new(0, ThresholdTable::default());
    let out = f0.observe(&s(1, 0, 0, 1.0));
    assert!(out[0].flags & 1024 != 0);
}

#[test]
fn clusters_rep_and_lazy_retire() {
    let mut f = default_filter(10);
    f.observe(&s(2, 0, 0, 1.0));
    f.publish(table(r#"{"version":2,"cold_enabled":false,"defaults":{},"per_series":[],"clusters":{"1":5,"2":5}}"#));
    // Now rep(2)=1: lazy-retire clears slot 2, then creates slot under rep 1.
    let out = f.observe(&s(2, 1_000_000_000, 1_000_000_000, 1.0));
    assert!(!out.is_empty());
    assert_eq!(out.last().unwrap().series, 2);
}

#[test]
fn cold_flags_and_expiry() {
    let mut f = Filter::new(
        10,
        table(
            r#"{"version":1,"cold_enabled":true,"defaults":{},"per_series":[{"series":"1","config":{"cold_flags":8,"cold_valid_until_ns":1000}}],"clusters":{}}"#,
        ),
    );
    let out = f.observe(&s(1, 0, 500, 1.0));
    assert!(out[0].flags & 8 != 0, "cold CORRUPT flags={}", out[0].flags);
    let out = f.observe(&s(1, 1_000_000_000, 2000, 1.0));
    assert!(
        out[0].flags & 1024 != 0,
        "expired => UNCHECKED flags={}",
        out[0].flags
    );
    assert!(out[0].flags & 8 == 0);
}

#[test]
fn process_line_tick_publish_and_malformed() {
    let mut f = default_filter(10);
    let mut out = Vec::new();
    assert!(f.process_line(r#"{"type":"publish","table":{"version":9,"cold_enabled":false,"defaults":{},"per_series":[],"clusters":{}}}"#, &mut out).is_ok());
    assert_eq!(f.process_line(r#"{"type":"sample","series":"9007199254740993","event_ns":0,"arrival_ns":0,"seq":null,"value":"NaN","version":null}"#, &mut out).unwrap(), 1);
    assert_eq!(out[0].threshold_version, 9);
    assert!(f
        .process_line(r#"{"type":"tick","now_ns":100}"#, &mut out)
        .is_ok());
    assert!(f.process_line("{not json", &mut out).is_err());
    assert!(f.process_line(r#"{"type":"bogus"}"#, &mut out).is_err());
    assert!(f.process_line("", &mut out).is_err());
}

#[test]
fn determinism() {
    let lines = [
        r#"{"type":"sample","series":"1","event_ns":0,"arrival_ns":0,"seq":1,"value":1.5,"version":null}"#,
        r#"{"type":"sample","series":"1","event_ns":1000000000,"arrival_ns":1000000000,"seq":2,"value":2.5,"version":null}"#,
        r#"{"type":"tick","now_ns":4000000000}"#,
    ];
    let run = || {
        let mut f = default_filter(10);
        let mut out = Vec::new();
        for l in lines {
            f.process_line(l, &mut out).unwrap();
        }
        out.iter()
            .map(|r| record_to_json(r))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(run(), run());
}

#[test]
fn record_round_trip_inf_and_summary() {
    let r = Record::value_record(
        9007199254740993,
        1,
        2,
        Action::Annotate,
        8,
        0,
        0,
        0,
        3,
        Some(f64::INFINITY),
    );
    assert!(record_to_json(&r).contains("\"+Inf\""));
    let back = record_from_json(&record_to_json(&r)).unwrap();
    assert!(matches!(back.kind, RecordKind::Value(Some(v)) if v.is_infinite()));
    let mut f = Filter::new(
        10,
        table(
            r#"{"version":1,"cold_enabled":false,"defaults":{"budget":1,"window_ns":100000000000},"per_series":[],"clusters":{}}"#,
        ),
    );
    for i in 0..6i64 {
        f.observe(&s(1, i * 1_000_000_000, i * 1_000_000_000, (i + 1) as f64));
    }
    let flushed = f.flush();
    for rec in &flushed {
        let back = record_from_json(&record_to_json(rec)).unwrap();
        assert_eq!(back.action, rec.action);
        assert_eq!(back.flags, rec.flags);
    }
}

#[test]
fn ten_k_observes_completes() {
    let mut f = Filter::new(1000, ThresholdTable::default());
    let mut count = 0usize;
    for i in 0..10_000i64 {
        count += f
            .observe(&s((i % 1000) as u64 + 1, i * 1_000_000, i * 1_000_000, 1.0))
            .len();
    }
    assert!(count > 0);
}

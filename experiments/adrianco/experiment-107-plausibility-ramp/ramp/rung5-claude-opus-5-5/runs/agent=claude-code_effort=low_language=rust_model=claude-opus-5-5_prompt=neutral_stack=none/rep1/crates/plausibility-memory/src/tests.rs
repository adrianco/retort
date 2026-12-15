use super::*;
use plausibility_core::{Action, Rung, Verdict};

fn meta(id: u64, service: u32, zone: u32, metric: u32, counter: bool) -> SeriesMeta {
    SeriesMeta { id, service, zone, metric, counter, version: "1.0".into(), canary_value: None, interval_ns: 1_000_000_000 }
}
fn topo() -> DeclaredTopology {
    let mut v = vec![];
    for s in 1..=2u32 { for z in 0..3u32 { v.push(meta((s * 1000 + z * 100 + 1) as u64, s, z, 1, true)); v.push(meta((s * 1000 + z * 100 + 2) as u64, s, z, 2, false)); } }
    let mut c = meta(9001, 9, 0, 1, false); c.canary_value = Some(42.0); v.push(c);
    DeclaredTopology::new(v, vec![1, 2])
}
fn out(series: u64, t: i64, v: f64, lag: u32) -> Output {
    Output { series, kind: Kind::Sample, time_ns: t, first_ns: t, last_ns: t, value: v, count: 1, sum: v, min: v, max: v,
        verdict: Verdict { confidence: 255, action: Action::Pass, flags: 0, suppressed: 0, lag_ms: lag, format_version: 1, rung: Rung::Pass, threshold_version: 0 } }
}
fn flags_of(t: &ThresholdTable, id: u64) -> u16 { t.entries.iter().find(|e| e.series == id).unwrap().flags }

fn batch(sec: i64, zero_gauge: Option<u64>, fraud_scale: f64, lag_extra: u32, canary: f64) -> Vec<Output> {
    let s = 1_000_000_000i64;
    let mut b = vec![];
    for z in 0..3u64 {
        b.push(out(1001 + z * 100, sec * s, 100.0 * sec as f64, 20 + lag_extra));
        b.push(out(2001 + z * 100, sec * s, 100.0 * fraud_scale * sec as f64, 20));
        for svc in [1u64, 2] { let id = svc * 1000 + z * 100 + 2; b.push(out(id, sec * s, if Some(id) == zero_gauge { 0.0 } else { 50.0 }, 20)); }
    }
    b.push(out(9001, sec * s, canary, 20));
    b
}

#[test]
fn clean_batches_publish_no_flags() {
    let mut c = ColdPath::new(topo(), ColdConfig::default());
    for sec in 0..30 { c.ingest(&batch(sec, None, 1.0, 0, 42.0)); let t = c.publish(sec * 1_000_000_000); assert!(t.entries.iter().all(|e| e.flags == 0), "sec {sec}: {:?}", t); assert_eq!(t.version, sec as u16 + 1); }
}

#[test]
fn zeroed_gauge_detected() {
    let mut c = ColdPath::new(topo(), ColdConfig::default());
    for sec in 0..3 { c.ingest(&batch(sec, None, 1.0, 0, 42.0)); c.publish(0); }
    c.ingest(&batch(3, Some(1102), 1.0, 0, 42.0));
    let t = c.publish(3);
    assert_eq!(flags_of(&t, 1102), flags::ZEROED);
    assert_eq!(flags_of(&t, 1002), 0);
}

#[test]
fn redundancy_detected() {
    let mut c = ColdPath::new(topo(), ColdConfig::default());
    for sec in 0..5 { c.ingest(&batch(sec, None, if sec >= 3 { 0.2 } else { 1.0 }, 0, 42.0)); }
    let t = c.publish(5);
    assert!(flags_of(&t, 2001) & flags::CORRUPTED != 0);
}

#[test]
fn coordination_detected() {
    let mut c = ColdPath::new(topo(), ColdConfig::default());
    c.set_version(1101, "2.0");
    c.ingest(&batch(0, None, 1.0, 0, 42.0));
    let t = c.publish(0);
    assert_eq!(flags_of(&t, 1101), flags::COORDINATION);
    assert_eq!(flags_of(&t, 1001), 0);
}

#[test]
fn drift_and_canary_detected() {
    let mut c = ColdPath::new(topo(), ColdConfig::default());
    for sec in 0..12 { c.ingest(&batch(sec, None, 1.0, 0, 42.0)); c.publish(sec); }
    let mut fired = false;
    for sec in 12..40 { c.ingest(&batch(sec, None, 1.0, ((sec - 12) * 40) as u32, 42.0)); if flags_of(&c.publish(sec), 1001) & flags::DEGRADATION != 0 { fired = true; } }
    assert!(fired);
    c.ingest(&batch(40, None, 1.0, 0, 41.0));
    assert!(flags_of(&c.publish(40), 9001) & flags::DEGRADATION != 0);
}

#[test]
fn unseen_series_keep_previous_flags_and_feedback_bounds() {
    let mut c = ColdPath::new(topo(), ColdConfig::default());
    c.set_version(1101, "2.0");
    c.ingest(&batch(0, None, 1.0, 0, 42.0));
    c.publish(0);
    c.ingest(&[]);
    assert_eq!(flags_of(&c.publish(1), 1101), flags::COORDINATION);
    for _ in 0..3 { c.feedback.record(1101, flags::COORDINATION, false); }
    c.ingest(&batch(2, None, 1.0, 0, 42.0));
    assert_eq!(flags_of(&c.publish(2), 1101), 0);
    c.feedback.record(1101, flags::COORDINATION, true);
    c.ingest(&batch(3, None, 1.0, 0, 42.0));
    assert_eq!(flags_of(&c.publish(3), 1101), flags::COORDINATION);
}

#[test]
fn drain_mines_templates() {
    let mut d = drain::Drain::new(0.5);
    let (a, n1) = d.add("connection to host 10.0.0.1 failed after 30 ms");
    let (b, n2) = d.add("connection to host 10.0.0.7 failed after 12 ms");
    let (c, n3) = d.add("user login ok");
    assert!(n1 && !n2 && n3);
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_eq!(d.templates[a as usize].count, 2);
    assert_eq!(d.templates[a as usize].tokens.join(" "), "connection to host <*> failed after <*> ms");
}

#[test]
fn clustering_merges_near_duplicates() {
    use cluster::*;
    let mut c = FlatClusterer::new(0.8);
    let a = c.assign(&embed_tokens("timeout calling payment service zone a"));
    let b = c.assign(&embed_tokens("timeout calling payment service zone b"));
    let x = c.assign(&embed_tokens("disk full on node"));
    assert_eq!(a, b);
    assert_ne!(a, x);
}

#[test]
fn state_memory_recall() {
    use state::*;
    let mut m = StateMemory::new(1_000_000_000);
    let healthy = embed_window(&[(vec![10.0, 11.0, 12.0], 0), (vec![5.0, 5.0, 6.0], 0)]);
    let incident = embed_window(&[(vec![0.0, 50.0, 200.0], 7), (vec![5.0, 5.0, 6.0], 3)]);
    m.remember(healthy, Label::Healthy, 0);
    m.remember(incident, Label::Incident("zone failure".into()), 0);
    let probe = embed_window(&[(vec![1.0, 45.0, 180.0], 6), (vec![5.0, 5.0, 6.0], 2)]);
    assert_eq!(m.recall(&probe, 0).unwrap().0, &Label::Incident("zone failure".into()));
}

#[test]
fn ring_drops_oldest_and_counts() {
    let r = ring::BatchRing::new(2);
    r.push(vec![1]); r.push(vec![2]); r.push(vec![3]);
    assert_eq!(r.dropped(), 1);
    assert_eq!(r.pop(), Some(vec![2]));
}

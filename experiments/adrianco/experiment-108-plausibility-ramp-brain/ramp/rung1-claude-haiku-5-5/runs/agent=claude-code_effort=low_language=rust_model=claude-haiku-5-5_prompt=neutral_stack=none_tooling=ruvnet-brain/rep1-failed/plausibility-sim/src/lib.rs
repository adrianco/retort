//! Deterministic simulator, ground truth and scorer for the Plausibility filter
//! (DESIGN.md "Simulator", ADR 12). Generates a stream of samples for four signals,
//! injects one hazard per scenario, records ground truth, runs `plausibility-core` over the
//! stream, and scores the verdicts (SPEC.md section 12).
//!
//! Scenarios are defined in code (`scenarios()`), not in TOML files: version 1 avoids a
//! parser dependency. The scenario set is the ten single-hazard scenarios plus a clean run.

pub mod rng;

use plausibility_core::{Config, Filter, Kind, Record, Sample, NO_SEQ};
use rng::Rng;
use std::fmt::Write as _;

const SEC: i64 = 1_000_000_000;
const MS: i64 = 1_000_000;

/// Signal indices, and the series id the filter sees (index + 1).
pub const SIGNALS: [(&str, Kind); 4] = [
    ("api.requests", Kind::Counter),
    ("api.latency_ms", Kind::Gauge),
    ("zone.a.queue", Kind::Gauge),
    ("payments.errors", Kind::Counter),
];
pub const LATENCY: usize = 1;
pub const QUEUE: usize = 2;
pub const REQUESTS: usize = 0;

pub const HAZARD_NAMES: [&str; 10] = [
    "missing",
    "zeroed",
    "overflowed",
    "corrupted",
    "out_of_order",
    "too_rapid",
    "too_infrequent",
    "delayed",
    "coordination",
    "degradation",
];

/// Hazard number (1..=10) to filter flag bit.
pub fn hazard_flag(h: u8) -> u16 {
    1 << (h - 1)
}

/// Hazards that the version 1 hot path cannot detect (cold path, ADR 8).
pub fn is_cold_hazard(h: u8) -> bool {
    matches!(h, 2 | 9 | 10)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Injection {
    /// Hazard number, 1..=10 as in DESIGN.md's table.
    pub hazard: u8,
    pub signal: usize,
    pub start_ns: i64,
    pub end_ns: i64,
}

#[derive(Clone, Debug)]
pub struct Scenario {
    pub name: &'static str,
    pub description: &'static str,
    pub duration_ns: i64,
    pub seed: u64,
    pub injections: Vec<Injection>,
}

/// One item of the input stream, in arrival order.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Sample(Sample),
    Tick(i64),
}

/// A ground-truth entry, written in the ground-truth log.
pub fn ground_truth_line(scn: &str, inj: &Injection) -> String {
    format!(
        "{{\"scenario\":\"{}\",\"hazard\":{},\"name\":\"{}\",\"signal\":\"{}\",\"start_ns\":{},\"end_ns\":{}}}",
        scn,
        inj.hazard,
        HAZARD_NAMES[(inj.hazard - 1) as usize],
        SIGNALS[inj.signal].0,
        inj.start_ns,
        inj.end_ns
    )
}

fn in_window(t: i64, inj: &Injection) -> bool {
    t >= inj.start_ns && t < inj.end_ns
}

/// Generate the arrival-ordered event stream for a scenario. Deterministic from `seed`.
pub fn generate(scn: &Scenario) -> Vec<Event> {
    let mut rng = Rng::new(scn.seed);
    let mut samples: Vec<Sample> = Vec::new();
    for (sig_idx, (_, kind)) in SIGNALS.iter().enumerate() {
        let series = sig_idx as u64 + 1;
        let injs: Vec<&Injection> = scn.injections.iter().filter(|i| i.signal == sig_idx).collect();
        let mut cum: f64 = 0.0;
        let n_base = scn.duration_ns / SEC;
        for k in 0..n_base {
            let nominal = k * SEC;
            let event = nominal + (rng.below(20) as i64) * MS;
            let mut lag = 20 * MS + (rng.below(30) as i64) * MS;
            // Base value for this interval, drawn before any injection so that the stream
            // without injections is the same as with an injection elsewhere.
            let base = match sig_idx {
                0 => {
                    cum += (40 + rng.below(21)) as f64;
                    cum
                }
                1 => 100.0 + (rng.unit() * 20.0 - 10.0),
                2 => 5.0 + rng.below(4) as f64,
                _ => {
                    cum += rng.below(3) as f64;
                    cum
                }
            };
            let mut value = base;
            let mut drop = false;
            let mut extra_burst = false;
            for inj in &injs {
                if !in_window(event, inj) {
                    continue;
                }
                match inj.hazard {
                    1 => drop = true,
                    2 => value = 0.0,
                    3 => value += 1e15,
                    4 => value = f64::NAN,
                    5 => {
                        if rng.chance(1, 2) {
                            lag += 2_500 * MS;
                        }
                    }
                    6 => extra_burst = true,
                    7 => {
                        if k % 3 != 0 {
                            drop = true;
                        }
                    }
                    8 => lag += 8 * SEC,
                    9 => value *= 2.0,
                    10 => value += (event - inj.start_ns) as f64 / SEC as f64 * 0.5,
                    _ => {}
                }
            }
            if !drop {
                samples.push(Sample {
                    series,
                    kind: *kind,
                    value,
                    event_ns: event,
                    arrival_ns: event + lag,
                    seq: k as u64,
                });
            }
            if extra_burst {
                // 300 extra samples in the second, without sequence numbers.
                for j in 0..300i64 {
                    let e = nominal + 500 * MS + j * 2 * MS;
                    samples.push(Sample {
                        series,
                        kind: *kind,
                        value,
                        event_ns: e,
                        arrival_ns: e + 20 * MS,
                        seq: NO_SEQ,
                    });
                }
            }
        }
    }
    // Arrival order; ticks after samples with the same timestamp.
    let mut keyed: Vec<(i64, u8, usize, Event)> = Vec::with_capacity(samples.len());
    for (i, s) in samples.into_iter().enumerate() {
        keyed.push((s.arrival_ns, 0, i, Event::Sample(s)));
    }
    let end = scn.duration_ns;
    let mut t = SEC;
    let mut n = 0usize;
    while t <= end {
        keyed.push((t, 1, n, Event::Tick(t)));
        t += SEC;
        n += 1;
    }
    keyed.sort_by(|a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)));
    keyed.into_iter().map(|(_, _, _, e)| e).collect()
}

/// Filter configuration used by every scenario: the defaults, with bounds for the
/// simulated value ranges.
pub fn sim_config() -> Config {
    Config { min: 0.0, max: 1e12, ..Config::default() }
}

/// Run the core over an event stream. Returns every emitted record, in order.
pub fn run_filter(events: &[Event], cfg: Config) -> Vec<Record> {
    let mut f = Filter::new(cfg);
    let mut out = Vec::new();
    let mut tick_out = Vec::new();
    for e in events {
        match e {
            Event::Sample(s) => {
                if let Some(r) = f.observe(s) {
                    out.push(r);
                }
            }
            Event::Tick(now) => {
                tick_out.clear();
                f.tick(*now, &mut tick_out);
                out.append(&mut tick_out);
            }
        }
    }
    out
}

pub fn scenarios() -> Vec<Scenario> {
    let duration = 120 * SEC;
    let win = |h: u8, signal: usize| Injection { hazard: h, signal, start_ns: 40 * SEC, end_ns: 80 * SEC };
    let mk = |name: &'static str, description: &'static str, injections: Vec<Injection>| Scenario {
        name,
        description,
        duration_ns: duration,
        seed: 42,
        injections,
    };
    vec![
        mk("clean", "No injections: measures the false-positive rate", vec![]),
        mk("missing", "Hazard 1: a signal stops updating for 40 s", vec![win(1, LATENCY)]),
        mk("zeroed", "Hazard 2: a gauge reads zero (cold path only)", vec![win(2, QUEUE)]),
        mk("overflowed", "Hazard 3: a gauge jumps far beyond its range", vec![win(3, LATENCY)]),
        mk("corrupted", "Hazard 4: a gauge reports NaN", vec![win(4, LATENCY)]),
        mk("out_of_order", "Hazard 5: half the samples arrive 2.5 s late", vec![win(5, LATENCY)]),
        mk("too_rapid", "Hazard 6: 300 extra samples per second on a counter", vec![win(6, REQUESTS)]),
        mk("too_infrequent", "Hazard 7: a signal updates every 3 s instead of 1 s", vec![win(7, LATENCY)]),
        mk("delayed", "Hazard 8: samples arrive 8 s after their event time", vec![win(8, LATENCY)]),
        mk("coordination", "Hazard 9: a gauge is scaled by a version mismatch (cold path only)", vec![win(9, QUEUE)]),
        mk("degradation", "Hazard 10: a gauge drifts slowly upward (cold path only)", vec![win(10, QUEUE)]),
    ]
}

pub fn find_scenario(name: &str) -> Option<Scenario> {
    scenarios().into_iter().find(|s| s.name == name)
}

/// Per-hazard score.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HazardScore {
    pub injections: u32,
    pub detected: u32,
    pub ttd_ns_sum: i64,
}

/// Result of scoring one scenario.
#[derive(Clone, Debug, PartialEq)]
pub struct Score {
    pub scenario: &'static str,
    pub per_hazard: [HazardScore; 10],
    pub eligible_samples: u64,
    pub flagged_samples: u64,
}

impl Score {
    pub fn false_positive_rate(&self) -> f64 {
        if self.eligible_samples == 0 {
            0.0
        } else {
            self.flagged_samples as f64 / self.eligible_samples as f64
        }
    }
}

fn record_time_span(r: &Record) -> (i64, i64) {
    (r.first_ns, r.last_ns)
}

/// Score a scenario: compare the records emitted for the stream with the ground truth.
/// Detection and grace rules follow SPEC.md section 12.
pub fn score(scn: &Scenario, records: &[Record]) -> Score {
    let grace = 3 * SEC; // three times the largest expected interval (1 s for all signals)
    let mut per_hazard: [HazardScore; 10] = Default::default();

    for inj in &scn.injections {
        let hs = &mut per_hazard[(inj.hazard - 1) as usize];
        hs.injections += 1;
        let series = inj.signal as u64 + 1;
        let bit = hazard_flag(inj.hazard);
        let first_hit = records
            .iter()
            .filter(|r| r.series == series && r.verdict.flags & bit != 0)
            .filter(|r| {
                let (first, last) = record_time_span(r);
                first < inj.end_ns + grace && last >= inj.start_ns
            })
            .map(|r| record_time_span(r).0)
            .min();
        if let Some(t) = first_hit {
            hs.detected += 1;
            hs.ttd_ns_sum += (t - inj.start_ns).max(0);
        }
    }

    // False positives: records on series with no active injection. An injection is
    // active from its start to its end, plus grace, plus the delay it adds: a delayed
    // sample's effect is seen that much later (SPEC.md section 12).
    let active = |series: u64, first: i64, last: i64| {
        scn.injections.iter().any(|inj| {
            let tail = if inj.hazard == 8 { 8 * SEC } else { 0 };
            inj.signal as u64 + 1 == series && first < inj.end_ns + grace + tail && last >= inj.start_ns
        })
    };
    let mut eligible = 0u64;
    let mut flagged = 0u64;
    for r in records {
        let (first, last) = record_time_span(r);
        if active(r.series, first, last) {
            continue;
        }
        // A MISSING record stands for one sample in scoring (SPEC.md section 12).
        let n = if r.count == 0 { 1 } else { r.count };
        eligible += n;
        if r.verdict.flags & plausibility_core::HAZARD_MASK != 0 {
            flagged += n;
        }
    }
    Score {
        scenario: scn.name,
        per_hazard,
        eligible_samples: eligible,
        flagged_samples: flagged,
    }
}

/// Render a scoreboard as text.
pub fn scoreboard(scores: &[Score]) -> String {
    let mut s = String::new();
    writeln!(s, "{:<16} {:<15} {:>9} {:>12} {:>10}", "scenario", "hazard", "detected", "time-to-det", "FP rate").unwrap();
    for sc in scores {
        for (i, hs) in sc.per_hazard.iter().enumerate() {
            if hs.injections == 0 {
                continue;
            }
            let ttd = if hs.detected > 0 {
                format!("{:.0} ms", hs.ttd_ns_sum as f64 / hs.detected as f64 / MS as f64)
            } else {
                "-".to_string()
            };
            let note = if is_cold_hazard((i + 1) as u8) { " (cold)" } else { "" };
            writeln!(
                s,
                "{:<16} {:<15} {:>4}/{:<4} {:>12} {:>9.4}%{}",
                sc.scenario,
                HAZARD_NAMES[i],
                hs.detected,
                hs.injections,
                ttd,
                sc.false_positive_rate() * 100.0,
                note
            )
            .unwrap();
        }
        if sc.per_hazard.iter().all(|h| h.injections == 0) {
            writeln!(
                s,
                "{:<16} {:<15} {:>9} {:>12} {:>9.4}%",
                sc.scenario,
                "(no injection)",
                "-",
                "-",
                sc.false_positive_rate() * 100.0
            )
            .unwrap();
        }
    }
    s
}

/// JSON Lines float encoding (ADR 4): a number, or "NaN", "+Inf", "-Inf".
pub fn jf(v: f64) -> String {
    if v.is_nan() {
        "\"NaN\"".to_string()
    } else if v == f64::INFINITY {
        "\"+Inf\"".to_string()
    } else if v == f64::NEG_INFINITY {
        "\"-Inf\"".to_string()
    } else {
        format!("{:?}", v)
    }
}

pub fn input_line(e: &Event) -> String {
    match e {
        Event::Tick(now) => format!("{{\"op\":\"tick\",\"now_ns\":{}}}", now),
        Event::Sample(s) => {
            let seq = if s.seq == NO_SEQ { "null".to_string() } else { s.seq.to_string() };
            let kind = match s.kind {
                Kind::Gauge => "gauge",
                Kind::Counter => "counter",
            };
            format!(
                "{{\"op\":\"sample\",\"series\":\"{}\",\"kind\":\"{}\",\"value\":{},\"event_ns\":{},\"arrival_ns\":{},\"seq\":{}}}",
                s.series,
                kind,
                jf(s.value),
                s.event_ns,
                s.arrival_ns,
                seq
            )
        }
    }
}

pub fn expected_line(r: &Record) -> String {
    format!(
        "{{\"series\":\"{}\",\"action\":{},\"flags\":{},\"confidence\":{},\"suppressed\":{},\"lag_ms\":{},\"rung\":{},\"threshold_version\":{},\"count\":{},\"sum\":{},\"min\":{},\"max\":{},\"last\":{},\"first_ns\":{},\"last_ns\":{}}}",
        r.series,
        r.verdict.action,
        r.verdict.flags,
        r.verdict.confidence,
        r.verdict.suppressed,
        r.verdict.lag_ms,
        r.verdict.rung,
        r.verdict.threshold_version,
        r.count,
        jf(r.sum),
        jf(r.min),
        jf(r.max),
        jf(r.last),
        r.first_ns,
        r.last_ns
    )
}

/// Write `input.jsonl`, `expected.jsonl` and `ground_truth.jsonl` for one scenario into `dir`.
pub fn write_corpus(scn: &Scenario, dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let events = generate(scn);
    let records = run_filter(&events, sim_config());
    let mut input = String::new();
    for e in &events {
        input.push_str(&input_line(e));
        input.push('\n');
    }
    let mut expected = String::new();
    for r in &records {
        expected.push_str(&expected_line(r));
        expected.push('\n');
    }
    let mut truth = String::new();
    for inj in &scn.injections {
        truth.push_str(&ground_truth_line(scn.name, inj));
        truth.push('\n');
    }
    std::fs::write(dir.join("input.jsonl"), input)?;
    std::fs::write(dir.join("expected.jsonl"), expected)?;
    std::fs::write(dir.join("ground_truth.jsonl"), truth)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_scn(name: &str) -> Score {
        let scn = find_scenario(name).unwrap();
        let events = generate(&scn);
        let records = run_filter(&events, sim_config());
        score(&scn, &records)
    }

    #[test]
    fn generation_is_deterministic() {
        let scn = find_scenario("too_rapid").unwrap();
        assert_eq!(generate(&scn), generate(&scn));
        let a = run_filter(&generate(&scn), sim_config());
        let b = run_filter(&generate(&scn), sim_config());
        assert_eq!(a, b);
    }

    #[test]
    fn clean_run_has_zero_false_positives() {
        let s = run_scn("clean");
        assert_eq!(s.flagged_samples, 0);
        assert!(s.eligible_samples > 400, "clean run should have samples");
    }

    #[test]
    fn hot_path_hazards_are_detected_in_their_scenarios() {
        for name in ["missing", "overflowed", "corrupted", "out_of_order", "too_rapid", "too_infrequent", "delayed"] {
            let s = run_scn(name);
            let h = s.per_hazard.iter().position(|h| h.injections > 0).unwrap();
            let hs = &s.per_hazard[h];
            assert_eq!(hs.detected, hs.injections, "{name} must be detected at 100 percent in this scenario");
            assert!(s.false_positive_rate() < 0.001, "{name}: false positives on uninjected series");
        }
    }

    #[test]
    fn cold_hazards_are_reported_as_undetected_on_the_hot_path() {
        for name in ["zeroed", "coordination", "degradation"] {
            let s = run_scn(name);
            let h = s.per_hazard.iter().position(|h| h.injections > 0).unwrap();
            assert_eq!(s.per_hazard[h].detected, 0, "{name}: cold hazard must not be claimed by the hot path");
        }
    }

    #[test]
    fn every_scenario_has_ground_truth_and_scores_without_panicking() {
        let scores: Vec<Score> = scenarios().iter().map(|s| score(s, &run_filter(&generate(s), sim_config()))).collect();
        let board = scoreboard(&scores);
        assert!(board.contains("too_rapid"));
        assert_eq!(scenarios().len(), 11);
    }
}

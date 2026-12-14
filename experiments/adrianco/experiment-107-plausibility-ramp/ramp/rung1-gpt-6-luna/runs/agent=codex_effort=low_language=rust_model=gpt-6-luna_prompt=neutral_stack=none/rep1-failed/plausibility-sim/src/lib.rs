use plausibility_core::{
    Config, Core, Sample, Verdict, FLAG_CORRUPTED, FLAG_DELAYED, FLAG_INFREQUENT,
    FLAG_OUT_OF_ORDER, FLAG_OVERFLOWED, FLAG_TOO_RAPID,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hazard {
    Missing,
    Zeroed,
    Overflowed,
    Corrupted,
    OutOfOrder,
    TooRapid,
    Infrequent,
    Delayed,
    Coordination,
    Degradation,
}
impl Hazard {
    pub const ALL: [Hazard; 10] = [
        Self::Missing,
        Self::Zeroed,
        Self::Overflowed,
        Self::Corrupted,
        Self::OutOfOrder,
        Self::TooRapid,
        Self::Infrequent,
        Self::Delayed,
        Self::Coordination,
        Self::Degradation,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Zeroed => "zeroed",
            Self::Overflowed => "overflowed",
            Self::Corrupted => "corrupted",
            Self::OutOfOrder => "out_of_order",
            Self::TooRapid => "too_rapid",
            Self::Infrequent => "infrequent",
            Self::Delayed => "delayed",
            Self::Coordination => "coordination",
            Self::Degradation => "degradation",
        }
    }
    pub fn flag(self) -> u16 {
        match self {
            Self::Missing => 1 << 0,
            Self::Zeroed => 1 << 1,
            Self::Overflowed => FLAG_OVERFLOWED,
            Self::Corrupted => FLAG_CORRUPTED,
            Self::OutOfOrder => FLAG_OUT_OF_ORDER,
            Self::TooRapid => FLAG_TOO_RAPID,
            Self::Infrequent => FLAG_INFREQUENT,
            Self::Delayed => FLAG_DELAYED,
            Self::Coordination => 1 << 8,
            Self::Degradation => 1 << 9,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Record {
    pub sample: Sample,
    pub verdict: Verdict,
}
#[derive(Clone, Debug)]
pub struct Injection {
    pub hazard: Hazard,
    pub series_id: u64,
    pub start_ns: i64,
    pub end_ns: i64,
    pub derived: bool,
}
#[derive(Clone, Debug)]
pub struct Run {
    pub seed: u64,
    pub records: Vec<Record>,
    pub truth: Vec<Injection>,
}
// SplitMix64 is the specified seed expander; deterministic noise needs no external RNG.
fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}
pub fn simulate(hazard: Hazard, seed: u64) -> Run {
    let mut cfg = Config::default();
    cfg.expected_interval_ns = 1_000_000_000;
    cfg.max_lag_ns = 500_000_000;
    cfg.max_step = 100.;
    let mut core = Core::new(cfg, 32);
    let mut records = Vec::new();
    let id = 1;
    let start = 5_000_000_000i64;
    let end = 10_000_000_000i64;
    let mut seq = 0u64;
    for n in 0..16 {
        let base = n * 1_000_000_000;
        if hazard == Hazard::Missing && (5..=10).contains(&n) {
            if n == 8 {
                if let Some((sid, v)) = core.tick(base) {
                    records.push(Record {
                        sample: Sample {
                            series_id: sid,
                            event_time_ns: 4_000_000_000,
                            arrival_time_ns: base,
                            sequence: seq,
                            value: 0.,
                        },
                        verdict: v,
                    });
                }
            }
            continue;
        }
        seq += 1;
        let mut event = base;
        let mut arrival = base;
        let mut value = 100.0 + (mix(seed + n as u64) % 5) as f64;
        if base >= start && base <= end {
            match hazard {
                Hazard::Zeroed => value = 0.,
                Hazard::Overflowed => value = f64::INFINITY,
                Hazard::Corrupted => value = 10_000.,
                Hazard::OutOfOrder => event = base.saturating_sub(2_000_000_000),
                Hazard::TooRapid => arrival = base.saturating_sub(990_000_000),
                Hazard::Infrequent => arrival = base.saturating_add(4_000_000_000),
                Hazard::Delayed => arrival = base.saturating_add(2_000_000_000),
                Hazard::Coordination | Hazard::Degradation | Hazard::Missing => {}
            }
        }
        let sample = Sample {
            series_id: id,
            event_time_ns: event,
            arrival_time_ns: arrival,
            sequence: seq,
            value,
        };
        let mut verdict = core.observe(sample);
        if matches!(
            hazard,
            Hazard::Zeroed | Hazard::Coordination | Hazard::Degradation
        ) && base >= start
            && base <= end
        {
            verdict = core.apply_cold(
                verdict,
                arrival,
                Some(plausibility_core::ColdResult {
                    flags: hazard.flag(),
                    valid_until_ns: arrival,
                }),
            );
        }
        records.push(Record { sample, verdict });
    }
    let truth_start = if hazard == Hazard::TooRapid {
        start - 1_000_000_000
    } else {
        start
    };
    Run {
        seed,
        records,
        truth: vec![Injection {
            hazard,
            series_id: id,
            start_ns: truth_start,
            end_ns: end,
            derived: false,
        }],
    }
}
pub fn simulate_clean(seed: u64) -> Run {
    let mut cfg = Config::default();
    cfg.expected_interval_ns = 1_000_000_000;
    cfg.max_lag_ns = 500_000_000;
    let mut core = Core::new(cfg, 32);
    let mut records = Vec::new();
    for n in 0..16 {
        let t = n * 1_000_000_000;
        let sample = Sample {
            series_id: 1,
            event_time_ns: t,
            arrival_time_ns: t,
            sequence: n as u64,
            value: 100.0 + (mix(seed + n as u64) % 5) as f64,
        };
        let verdict = core.observe(sample);
        records.push(Record { sample, verdict });
    }
    Run {
        seed,
        records,
        truth: Vec::new(),
    }
}
#[derive(Clone, Debug)]
pub struct Score {
    pub hazard: Hazard,
    pub detected: bool,
    pub false_positive_rate: f64,
    pub time_to_detect_ns: Option<i64>,
}
pub fn score(run: &Run) -> Vec<Score> {
    run.truth
        .iter()
        .map(|inj| {
            let expected = inj.hazard.flag();
            let detected = run.records.iter().any(|r| {
                r.sample.series_id == inj.series_id
                    && r.sample.arrival_time_ns >= inj.start_ns
                    && r.sample.arrival_time_ns <= inj.end_ns + 3_000_000_000
                    && (r.verdict.flags & expected) != 0
            });
            let first = run
                .records
                .iter()
                .filter(|r| {
                    r.sample.series_id == inj.series_id
                        && r.sample.arrival_time_ns >= inj.start_ns
                        && (r.verdict.flags & expected) != 0
                })
                .map(|r| r.sample.arrival_time_ns)
                .min();
            let clean: Vec<_> = run
                .records
                .iter()
                .filter(|r| {
                    r.sample.series_id != inj.series_id
                        || r.sample.arrival_time_ns < inj.start_ns
                        || r.sample.arrival_time_ns > inj.end_ns + 3_000_000_000
                })
                .collect();
            let flagged = clean.iter().filter(|r| r.verdict.flags != 0).count();
            Score {
                hazard: inj.hazard,
                detected,
                false_positive_rate: if clean.is_empty() {
                    0.
                } else {
                    flagged as f64 / clean.len() as f64
                },
                time_to_detect_ns: first.map(|t| t - inj.start_ns),
            }
        })
        .collect()
}
pub fn input_jsonl(run: &Run) -> String {
    let mut out = String::new();
    for r in &run.records {
        out.push_str(&format!("{{\"series_id\":\"{}\",\"event_time_ns\":{},\"arrival_time_ns\":{},\"sequence\":{},\"value\":{}}}\n",r.sample.series_id,r.sample.event_time_ns,r.sample.arrival_time_ns,r.sample.sequence,if r.sample.value.is_nan(){"\"NaN\"".into()}else if r.sample.value==f64::INFINITY{"\"+Inf\"".into()}else if r.sample.value==f64::NEG_INFINITY{"\"-Inf\"".into()}else{r.sample.value.to_string()}));
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_and_ground_truth() {
        for h in Hazard::ALL {
            let a = simulate(h, 42);
            let b = simulate(h, 42);
            assert_eq!(input_jsonl(&a), input_jsonl(&b));
            assert_eq!(a.truth[0].hazard, h);
            assert!(!a.records.is_empty());
        }
    }
    #[test]
    fn clean_run_has_no_flags() {
        let run = simulate_clean(42);
        assert!(run.records.iter().all(|r| r.verdict.flags == 0));
        assert!(score(&run).is_empty());
    }
    #[test]
    fn score_finds_injected_hot_hazards() {
        for h in Hazard::ALL {
            let run = simulate(h, 7);
            assert!(score(&run)[0].detected, "{}", h.name());
        }
    }
}

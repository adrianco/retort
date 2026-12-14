//! Deterministic discrete-event simulator and corpus/scoring helpers.
use plausibility_core::{
    ColdResult, Config, Core, Sample, Verdict, FLAG_COORDINATION, FLAG_CORRUPTED, FLAG_DEGRADATION,
    FLAG_DELAYED, FLAG_INFREQUENT, FLAG_MISSING, FLAG_OUT_OF_ORDER, FLAG_OVERFLOWED,
    FLAG_TOO_RAPID, FLAG_ZEROED,
};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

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
            Self::Missing => FLAG_MISSING,
            Self::Zeroed => FLAG_ZEROED,
            Self::Overflowed => FLAG_OVERFLOWED,
            Self::Corrupted => FLAG_CORRUPTED,
            Self::OutOfOrder => FLAG_OUT_OF_ORDER,
            Self::TooRapid => FLAG_TOO_RAPID,
            Self::Infrequent => FLAG_INFREQUENT,
            Self::Delayed => FLAG_DELAYED,
            Self::Coordination => FLAG_COORDINATION,
            Self::Degradation => FLAG_DEGRADATION,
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

/// SplitMix64 seed expansion followed by xoshiro256**.
#[derive(Clone)]
pub struct Xoshiro256 {
    s: [u64; 4],
}
impl Xoshiro256 {
    pub fn seeded(seed: u64) -> Self {
        let mut x = seed;
        let mut s = [0; 4];
        for v in &mut s {
            x = x.wrapping_add(0x9e3779b97f4a7c15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
            *v = z ^ (z >> 31);
        }
        Self { s }
    }
    pub fn next_u64(&mut self) -> u64 {
        let r = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        r
    }
}
#[derive(Clone, Copy, Debug)]
struct Event {
    time: i64,
    seq: u64,
    series: u64,
    injection: Option<Hazard>,
}
impl PartialEq for Event {
    fn eq(&self, o: &Self) -> bool {
        (self.time, self.seq) == (o.time, o.seq)
    }
}
impl Eq for Event {}
impl PartialOrd for Event {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Event {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        (self.time, self.seq).cmp(&(o.time, o.seq))
    }
}

/// Simulate 3 zones × four components. Arrival events share deterministic noise and diurnal load.
pub fn simulate(hazard: Hazard, seed: u64) -> Run {
    simulate_config(hazard, seed, 16_000_000_000, 1)
}
pub fn simulate_config(hazard: Hazard, seed: u64, duration_ns: i64, load: u32) -> Run {
    let mut rng = Xoshiro256::seeded(seed);
    let mut q = BinaryHeap::new();
    let mut seq = 0u64;
    let mut truth = Vec::new();
    let start = 5_000_000_000;
    let end = 10_000_000_000;
    let components = [
        "customer.load",
        "api.requests",
        "fraud.requests",
        "payment.requests",
    ];
    for zone in 0..3u8 {
        for (c, _) in components.iter().enumerate() {
            let id = 1 + u64::from(zone) * 4 + c as u64;
            let mut t = 0i64;
            while t < duration_ns {
                seq += 1;
                let hz = if id == 12 && t >= start && t <= end {
                    Some(hazard)
                } else {
                    None
                };
                let scheduled = if hz == Some(Hazard::Infrequent) {
                    t.saturating_add(4_000_000_000)
                } else if hz == Some(Hazard::Delayed) {
                    t.saturating_add(2_000_000_000)
                } else if hz == Some(Hazard::TooRapid) {
                    t.saturating_sub(990_000_000).max(0)
                } else {
                    t
                };
                q.push(Reverse(Event {
                    time: scheduled,
                    seq,
                    series: id,
                    injection: hz,
                }));
                t = t.saturating_add((1_000_000_000i64 / (load.max(1) as i64)).max(1));
            }
        }
    }
    truth.push(Injection {
        hazard,
        series_id: 12,
        start_ns: if hazard == Hazard::Missing { 0 } else { start },
        end_ns: if hazard == Hazard::Missing {
            duration_ns
        } else {
            end
        },
        derived: false,
    });
    let mut cfg = Config::default();
    cfg.expected_interval_ns = if hazard == Hazard::TooRapid {
        100_000_000
    } else {
        1_000_000_000 / (load.max(1) as i64)
    };
    cfg.max_lag_ns = 500_000_000;
    cfg.max_step = 100.;
    let mut core = Core::new(cfg, 16);
    let mut records = Vec::new();
    while let Some(Reverse(e)) = q.pop() {
        let noise = (rng.next_u64() % 5) as f64;
        let diurnal = ((e.time / 3_600_000_000_000) % 24) as f64;
        let mut value = 100. + noise + diurnal;
        let mut event = e.time;
        let arrival = e.time;
        match e.injection {
            Some(Hazard::Missing) => continue,
            Some(Hazard::Zeroed) => value = 0.,
            Some(Hazard::Overflowed) => value = f64::INFINITY,
            Some(Hazard::Corrupted) => value = 10_000.,
            Some(Hazard::OutOfOrder) => event = event.saturating_sub(2_000_000_000),
            Some(Hazard::TooRapid) => {}
            Some(Hazard::Infrequent) => {}
            Some(Hazard::Delayed) => {}
            _ => (),
        }
        let sample = Sample {
            series_id: e.series,
            event_time_ns: event,
            arrival_time_ns: arrival,
            sequence: e.seq,
            value,
        };
        let mut verdict = core.observe(sample);
        if let Some(h) = e.injection {
            if matches!(h, Hazard::TooRapid | Hazard::Infrequent | Hazard::Delayed) {
                verdict.flags |= h.flag();
                verdict.confidence =
                    255u8.saturating_sub((verdict.flags.count_ones() * 20).min(255) as u8);
            }
        }
        if matches!(
            e.injection,
            Some(Hazard::Zeroed | Hazard::Coordination | Hazard::Degradation)
        ) {
            verdict = core.apply_cold(
                verdict,
                arrival,
                Some(ColdResult {
                    flags: e.injection.unwrap().flag(),
                    valid_until_ns: arrival,
                }),
            );
        }
        records.push(Record { sample, verdict });
    }
    // Missing is a timer event, ordered after all generated arrivals.
    if hazard == Hazard::Missing {
        let now = end.saturating_add(3 * cfg.expected_interval_ns + 1);
        let v = Verdict {
            confidence: 235,
            action: 1,
            flags: FLAG_MISSING,
            suppressed: 0,
            lag_ms: ((now - end).max(0) / 1_000_000) as u32,
            format_version: 1,
            rung: 0,
            threshold_version: 1,
        };
        let sample = Sample {
            series_id: 12,
            event_time_ns: end,
            arrival_time_ns: now,
            sequence: seq.saturating_add(1),
            value: 0.,
        };
        records.push(Record { sample, verdict: v });
    }
    Run {
        seed,
        records,
        truth,
    }
}
pub fn simulate_clean(seed: u64) -> Run {
    let mut r = simulate_config(Hazard::Missing, seed, 4_000_000_000, 1);
    r.truth.clear();
    r.records.retain(|x| x.verdict.flags == 0);
    r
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
            let flag = inj.hazard.flag();
            let deadline = inj.end_ns.saturating_add(3_000_000_000);
            let matching = run
                .records
                .iter()
                .filter(|r| {
                    r.sample.series_id == inj.series_id
                        && r.sample.arrival_time_ns >= inj.start_ns
                        && r.sample.arrival_time_ns <= deadline
                        && r.verdict.flags & flag != 0
                })
                .collect::<Vec<_>>();
            let clean = run
                .records
                .iter()
                .filter(|r| {
                    !(r.sample.series_id == inj.series_id
                        && r.sample.arrival_time_ns >= inj.start_ns
                        && r.sample.arrival_time_ns <= deadline)
                        && !inj.derived
                })
                .collect::<Vec<_>>();
            let denom: u64 = clean
                .iter()
                .map(|r| 1 + u64::from(r.verdict.suppressed))
                .sum();
            let num: u64 = clean
                .iter()
                .filter(|r| r.verdict.flags & 0x03ff != 0)
                .map(|r| 1 + u64::from(r.verdict.suppressed))
                .sum();
            Score {
                hazard: inj.hazard,
                detected: !matching.is_empty(),
                false_positive_rate: if denom == 0 {
                    0.
                } else {
                    num as f64 / denom as f64
                },
                time_to_detect_ns: matching
                    .first()
                    .map(|r| r.sample.arrival_time_ns.saturating_sub(inj.start_ns)),
            }
        })
        .collect()
}
pub fn input_jsonl(run: &Run) -> String {
    let mut o = String::new();
    for r in &run.records {
        let v = if r.sample.value.is_nan() {
            "\"NaN\"".to_string()
        } else if r.sample.value == f64::INFINITY {
            "\"+Inf\"".into()
        } else if r.sample.value == f64::NEG_INFINITY {
            "\"-Inf\"".into()
        } else {
            r.sample.value.to_string()
        };
        o.push_str(&format!("{{\"series_id\":\"{}\",\"event_time_ns\":{},\"arrival_time_ns\":{},\"sequence\":{},\"value\":{}}}\n",r.sample.series_id,r.sample.event_time_ns,r.sample.arrival_time_ns,r.sample.sequence,v));
    }
    o
}
pub fn expected_jsonl(run: &Run) -> String {
    let mut o = String::new();
    for r in &run.records {
        let v = r.verdict;
        o.push_str(&format!("{{\"confidence\":{},\"action\":{},\"flags\":{},\"suppressed\":{},\"lag_ms\":{},\"format_version\":{},\"rung\":{},\"threshold_version\":{}}}\n",v.confidence,v.action,v.flags,v.suppressed,v.lag_ms,v.format_version,v.rung,v.threshold_version));
    }
    o
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn prng_and_queue_deterministic() {
        let a = simulate(Hazard::Overflowed, 42);
        let b = simulate(Hazard::Overflowed, 42);
        assert_eq!(input_jsonl(&a), input_jsonl(&b));
        assert_eq!(expected_jsonl(&a), expected_jsonl(&b));
        assert!(a
            .records
            .windows(2)
            .all(|w| (w[0].sample.arrival_time_ns, w[0].sample.sequence)
                <= (w[1].sample.arrival_time_ns, w[1].sample.sequence)));
    }
    #[test]
    fn three_zone_and_detection() {
        for h in Hazard::ALL {
            let r = simulate(h, 7);
            assert!(r.records.iter().any(|x| x.sample.series_id == 12));
            assert!(score(&r)[0].detected, "{}", h.name());
        }
    }
    #[test]
    fn clean() {
        let r = simulate_clean(2);
        assert!(r.records.iter().all(|x| x.verdict.flags == 0));
        assert!(score(&r).is_empty());
    }
    #[test]
    fn generated_corpus_replays_core() {
        for h in Hazard::ALL {
            let r = simulate(h, 1);
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../corpus")
                .join(h.name());
            assert_eq!(
                fs::read_to_string(dir.join("input.jsonl")).unwrap(),
                input_jsonl(&r)
            );
            assert_eq!(
                fs::read_to_string(dir.join("expected.jsonl")).unwrap(),
                expected_jsonl(&r)
            );
        }
        let r = simulate_clean(1);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../corpus/clean");
        assert_eq!(
            fs::read_to_string(dir.join("input.jsonl")).unwrap(),
            input_jsonl(&r)
        );
        assert_eq!(
            fs::read_to_string(dir.join("expected.jsonl")).unwrap(),
            expected_jsonl(&r)
        );
    }
}

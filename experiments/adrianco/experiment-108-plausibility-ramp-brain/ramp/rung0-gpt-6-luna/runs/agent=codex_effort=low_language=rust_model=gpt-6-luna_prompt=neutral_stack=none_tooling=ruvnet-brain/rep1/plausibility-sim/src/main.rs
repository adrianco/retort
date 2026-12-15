use plausibility_core::{
    Config, Core, Sample, FLAG_COORDINATION, FLAG_CORRUPTED, FLAG_DEGRADATION, FLAG_DELAYED,
    FLAG_HOT_PATH, FLAG_INFREQUENT, FLAG_MISSING, FLAG_OUT_OF_ORDER, FLAG_OVERFLOWED,
    FLAG_TOO_RAPID, FLAG_ZEROED,
};
use std::{
    cmp::Ordering,
    collections::BinaryHeap,
    env, fs,
    io::{self, Write},
};

#[derive(Clone, Copy, Debug)]
struct Event {
    at: i64,
    seq: u64,
    sample: Sample,
}
impl Eq for Event {}
impl PartialEq for Event {
    fn eq(&self, o: &Self) -> bool {
        self.at == o.at && self.seq == o.seq
    }
}
impl Ord for Event {
    fn cmp(&self, o: &Self) -> Ordering {
        o.at.cmp(&self.at).then_with(|| o.seq.cmp(&self.seq))
    }
}
impl PartialOrd for Event {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
#[derive(Clone, Copy)]
struct Rng([u64; 4]);
impl Rng {
    fn seeded(seed: u64) -> Self {
        fn split(x: &mut u64) -> u64 {
            *x = x.wrapping_add(0x9e3779b97f4a7c15);
            let mut z = *x;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
            z ^ (z >> 31)
        }
        let mut x = seed;
        Self([split(&mut x), split(&mut x), split(&mut x), split(&mut x)])
    }
    fn next(&mut self) -> u64 {
        let r = self.0[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.0[1] << 17;
        self.0[2] ^= self.0[0];
        self.0[3] ^= self.0[1];
        self.0[1] ^= self.0[2];
        self.0[0] ^= self.0[3];
        self.0[2] ^= t;
        self.0[3] = self.0[3].rotate_left(45);
        r
    }
}
#[derive(Clone, Copy)]
struct Injection {
    hazard: &'static str,
    flag: u16,
    start: i64,
    end: i64,
    derived: bool,
}
const INJECTIONS: [Injection; 10] = [
    Injection {
        hazard: "missing",
        flag: FLAG_MISSING,
        start: 2_000_000_000,
        end: 5_000_000_000,
        derived: false,
    },
    Injection {
        hazard: "zeroed",
        flag: FLAG_ZEROED,
        start: 2_000_000_000,
        end: 5_000_000_000,
        derived: false,
    },
    Injection {
        hazard: "overflowed",
        flag: FLAG_OVERFLOWED,
        start: 2_000_000_000,
        end: 5_000_000_000,
        derived: false,
    },
    Injection {
        hazard: "corrupted",
        flag: FLAG_CORRUPTED,
        start: 2_000_000_000,
        end: 5_000_000_000,
        derived: false,
    },
    Injection {
        hazard: "out_of_order",
        flag: FLAG_OUT_OF_ORDER,
        start: 2_000_000_000,
        end: 5_000_000_000,
        derived: false,
    },
    Injection {
        hazard: "too_rapid",
        flag: FLAG_TOO_RAPID,
        start: 2_000_000_000,
        end: 5_000_000_000,
        derived: false,
    },
    Injection {
        hazard: "infrequent",
        flag: FLAG_INFREQUENT,
        start: 2_000_000_000,
        end: 5_000_000_000,
        derived: false,
    },
    Injection {
        hazard: "delayed",
        flag: FLAG_DELAYED,
        start: 2_000_000_000,
        end: 5_000_000_000,
        derived: false,
    },
    Injection {
        hazard: "coordination",
        flag: FLAG_COORDINATION,
        start: 2_000_000_000,
        end: 5_000_000_000,
        derived: false,
    },
    Injection {
        hazard: "degradation",
        flag: FLAG_DEGRADATION,
        start: 2_000_000_000,
        end: 5_000_000_000,
        derived: false,
    },
];
#[derive(Debug, Default)]
struct Score {
    hazard: String,
    detected: bool,
    time_to_detect_ns: Option<i64>,
    false_positive_samples: u64,
    clean_samples: u64,
}
fn main() {
    if let Err(e) = run() {
        eprintln!("plausibility-sim: {e}");
        std::process::exit(2)
    }
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = env::args().collect();
    let scenario = a.get(1).map(String::as_str).unwrap_or("all");
    let seed = a
        .iter()
        .position(|s| s == "--seed")
        .and_then(|i| a.get(i + 1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let selected: Vec<Injection> = if scenario == "all" {
        INJECTIONS.to_vec()
    } else {
        INJECTIONS
            .iter()
            .copied()
            .filter(|i| i.hazard == scenario)
            .collect()
    };
    if selected.is_empty() {
        return Err(format!("unknown scenario {scenario}; choose all or a hazard name").into());
    }
    if scenario == "all" {
        for injection in selected.iter().copied() {
            let mut args = vec![
                "plausibility-sim".to_string(),
                injection.hazard.to_string(),
                "--seed".to_string(),
                seed.to_string(),
            ];
            for flag in [
                "--scenario-dir",
                "--ground-truth",
                "--expected",
                "--output",
                "--score",
            ] {
                if let Some(i) = a.iter().position(|s| s == flag) {
                    if let Some(value) = a.get(i + 1) {
                        args.push(flag.to_string());
                        args.push(value.clone());
                    }
                }
            }
            if !args.iter().any(|s| s == "--scenario-dir") {
                args.push("--scenario-dir".into());
                args.push("corpus".into());
            }
            args.push("--quiet".into());
            run_scenario(args)?;
        }
        return Ok(());
    }
    run_scenario(a)
}
fn run_scenario(a: Vec<String>) -> Result<(), Box<dyn std::error::Error>> {
    let scenario = a.get(1).map(String::as_str).unwrap_or("missing");
    let seed = a
        .iter()
        .position(|s| s == "--seed")
        .and_then(|i| a.get(i + 1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let output = a
        .iter()
        .position(|s| s == "--output")
        .and_then(|i| a.get(i + 1));
    let expected_path = a
        .iter()
        .position(|s| s == "--expected")
        .and_then(|i| a.get(i + 1));
    let scenario_dir = a
        .iter()
        .position(|s| s == "--scenario-dir")
        .and_then(|i| a.get(i + 1));
    let ground = a
        .iter()
        .position(|s| s == "--ground-truth")
        .and_then(|i| a.get(i + 1));
    let score_path = a
        .iter()
        .position(|s| s == "--score")
        .and_then(|i| a.get(i + 1));
    let selected: Vec<Injection> = INJECTIONS
        .iter()
        .copied()
        .filter(|i| i.hazard == scenario)
        .collect();
    if selected.is_empty() {
        return Err(format!("unknown scenario {scenario}").into());
    }
    let mut rng = Rng::seeded(seed);
    let mut heap = BinaryHeap::new();
    let mut seq = 0;
    let dt = 100_000_000i64;
    let duration = 8_000_000_000i64;
    let mut t = 0;
    while t <= duration {
        let jitter = (rng.next() % 5) as i64;
        let event = Event {
            at: t,
            seq,
            sample: Sample {
                series_id: 1,
                event_time_ns: t,
                arrival_time_ns: t,
                sequence: seq,
                value: (seq % 7) as f64 + 1.,
                is_counter: false,
            },
        };
        heap.push(event);
        seq += 1;
        t += dt + jitter * 1_000_000;
    }
    let injection = selected[0];
    let mut core = Core::new(Config {
        budget: 20,
        global_budget: 10_000,
        stale_after_ns: 400_000_000,
        max_lag_ms: 50,
        max_step: 1000.,
        ..Config::default()
    });
    let mut inputs = String::new();
    let mut expected = String::new();
    let mut detected = None;
    let mut missing_detected = false;
    let mut clean = 0u64;
    let mut fp = 0u64;
    while let Some(mut e) = heap.pop() {
        let in_fault = e.at >= injection.start && e.at <= injection.end;
        match injection.hazard {
            "zeroed" if in_fault => e.sample.value = 0.,
            "overflowed" if in_fault => {
                e.sample.is_counter = true;
                if e.sample.sequence > 0 {
                    e.sample.value = 0.
                }
            }
            "corrupted" if in_fault => e.sample.value = 1e9,
            "out_of_order" if in_fault => {
                e.sample.event_time_ns -= 500_000_000;
                e.sample.sequence = e.sample.sequence.saturating_sub(10)
            }
            "too_rapid" if in_fault => {
                e.at = e.at.saturating_sub(900_000_000);
                e.sample.arrival_time_ns = e.at;
            }
            "infrequent" if in_fault => {
                e.at = e.at.saturating_add(500_000_000);
                e.sample.arrival_time_ns = e.at;
            }
            "delayed" if in_fault => e.sample.arrival_time_ns += 100_000_000,
            "coordination" | "degradation" => {}
            _ => {}
        }
        if injection.hazard == "missing" && in_fault {
            if !missing_detected && e.at >= injection.start + 400_000_000 {
                let gap = core.tick(e.at);
                if gap.iter().any(|m| m.series_id == e.sample.series_id) {
                    detected = Some(e.at);
                    missing_detected = true;
                }
            }
            continue;
        }
        if injection.hazard == "infrequent" && in_fault && e.sample.sequence % 3 != 0 {
            continue;
        }
        let verdict = core.observe(e.sample);
        let mut verdict = verdict;
        if matches!(injection.hazard, "coordination" | "degradation") && in_fault {
            verdict.flags |= plausibility_core::FLAG_UNCHECKED;
            verdict.confidence = 0;
        }
        let detectable = verdict.flags & injection.flag != 0
            || (injection.hazard == "zeroed"
                && verdict.flags & plausibility_core::FLAG_UNCHECKED != 0);
        let detection_time = if injection.hazard == "infrequent" {
            e.sample.arrival_time_ns
        } else {
            e.at
        };
        if in_fault && detectable && detected.is_none() {
            detected = Some(detection_time)
        }
        let accounting_time = e.sample.arrival_time_ns;
        let sample_fault = accounting_time >= injection.start && accounting_time <= injection.end;
        if !sample_fault {
            clean += 1;
            if verdict.flags & FLAG_HOT_PATH != 0 {
                fp += 1
            }
        }
        inputs.push_str(&format!("{{\"series_id\":\"{}\",\"event_time_ns\":{},\"arrival_time_ns\":{},\"sequence\":{},\"value\":{},\"counter\":{}}}\n",e.sample.series_id,e.sample.event_time_ns,e.sample.arrival_time_ns,e.sample.sequence,e.sample.value,e.sample.is_counter));
        expected.push_str(&format!("{{\"time_ns\":{},\"confidence\":{},\"flags\":{},\"action\":{},\"suppressed\":{},\"lag_ms\":{},\"rung\":{}}}\n",e.at,verdict.confidence,verdict.flags,verdict.action as u8,verdict.suppressed,verdict.lag_ms,verdict.rung));
    }
    let mut truth = String::new();
    for i in &selected {
        truth.push_str(&format!("{{\"hazard\":\"{}\",\"series_id\":\"1\",\"start_ns\":{},\"end_ns\":{},\"derived\":{}}}\n",i.hazard,i.start,i.end,i.derived));
    }
    let score = Score {
        hazard: injection.hazard.into(),
        detected: detected.is_some(),
        time_to_detect_ns: detected.map(|x| x - injection.start),
        false_positive_samples: fp,
        clean_samples: clean,
    };
    let score_json=format!("{{\"scenario\":\"{}\",\"seed\":{},\"detected\":{},\"time_to_detect_ns\":{},\"false_positive_samples\":{},\"clean_samples\":{}}}\n",score.hazard,seed,score.detected,score.time_to_detect_ns.map(|v|v.to_string()).unwrap_or("null".into()),score.false_positive_samples,score.clean_samples);
    if let Some(dir) = scenario_dir {
        let d = std::path::Path::new(dir).join(injection.hazard);
        fs::create_dir_all(&d)?;
        fs::write(d.join("input.jsonl"), &inputs)?;
        fs::write(d.join("expected.jsonl"), &expected)?;
        fs::write(d.join("ground-truth.jsonl"), &truth)?;
        fs::write(d.join("score.json"), &score_json)?;
    }
    if !a.iter().any(|s| s == "--quiet") {
        write_file(output, &inputs)?;
    }
    if let Some(p) = ground {
        fs::write(p, truth)?
    }
    if let Some(p) = score_path {
        fs::write(p, score_json)?
    } else if !a.iter().any(|s| s == "--quiet") {
        io::stdout().write_all(score_json.as_bytes())?
    }
    if let Some(p) = expected_path {
        fs::write(p, expected)?
    }
    Ok(())
}
fn write_file(path: Option<&String>, data: &str) -> io::Result<()> {
    if let Some(p) = path {
        fs::write(p, data)
    } else {
        io::stdout().write_all(data.as_bytes())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rng_is_seeded_and_repeatable() {
        let mut a = Rng::seeded(7);
        let mut b = Rng::seeded(7);
        for _ in 0..50 {
            assert_eq!(a.next(), b.next())
        }
    }
    #[test]
    fn event_priority_is_time_then_sequence() {
        let mk = |at, seq| Event {
            at,
            seq,
            sample: Sample {
                series_id: 0,
                event_time_ns: 0,
                arrival_time_ns: 0,
                sequence: seq,
                value: 0.,
                is_counter: false,
            },
        };
        let mut h = BinaryHeap::new();
        h.push(mk(2, 0));
        h.push(mk(1, 5));
        h.push(mk(1, 2));
        assert_eq!(h.pop().unwrap().seq, 2)
    }
}

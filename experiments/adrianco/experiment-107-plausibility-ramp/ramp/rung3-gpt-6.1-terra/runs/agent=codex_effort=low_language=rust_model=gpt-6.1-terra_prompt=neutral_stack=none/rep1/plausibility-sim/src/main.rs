use plausibility_core::*;
use std::{cmp::Reverse, collections::BinaryHeap, env, fs};
// SplitMix64 seeds xoshiro256**; all operations wrap explicitly.
struct Rng([u64; 4]);
impl Rng {
    fn new(mut seed: u64) -> Self {
        let mut a = [0; 4];
        for x in &mut a {
            seed = seed.wrapping_add(0x9e3779b97f4a7c15);
            let mut z = seed;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
            *x = z ^ (z >> 31);
        }
        Self(a)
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
fn main() {
    let args: Vec<_> = env::args().collect();
    let requested = args
        .windows(2)
        .find(|w| w[0] == "--scenario")
        .map(|w| w[1].as_str())
        .unwrap_or("clean");
    let path = if requested.ends_with(".toml") {
        requested.to_string()
    } else {
        format!("scenarios/{requested}.toml")
    };
    let scenario_file = fs::read_to_string(&path).unwrap_or_else(|e| {
        eprintln!("cannot read {path}: {e}");
        std::process::exit(2)
    });
    let field = |name: &str| -> Option<&str> {
        scenario_file
            .lines()
            .filter_map(|line| line.split_once('='))
            .find_map(|(key, value)| (key.trim() == name).then_some(value.trim().trim_matches('"')))
    };
    let scenario = field("hazard").unwrap_or("clean");
    let seed = field("seed").and_then(|v| v.parse().ok()).unwrap_or(1);
    let duration: i64 = field("duration_seconds")
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    let hazard = match scenario {
        "missing" => 1,
        "zeroed" => 2,
        "overflow" => 3,
        "corrupt" => 4,
        "out-of-order" => 5,
        "rapid" => 6,
        "infrequent" => 7,
        "delayed" => 8,
        "coordination" => 9,
        "degradation" => 10,
        "clean" => 0,
        _ => {
            eprintln!("unknown scenario: {scenario}");
            std::process::exit(2)
        }
    };
    let mut rng = Rng::new(seed);
    let mut q = BinaryHeap::new();
    let mut sequence = 0u64;
    for t in 0..duration {
        for id in 1..=3 {
            q.push(Reverse((t * 1_000_000_000_i64, sequence, id)));
            sequence += 1;
        }
    }
    let mut core = Core::new(
        3,
        Config {
            budget: 4,
            ..Config::default()
        },
    );
    let mut detected = None;
    let mut flagged = 0u64;
    let mut clean = 0u64;
    let mut seen = 0u64;
    let mut results = Vec::new();
    if hazard > 0 {
        println!("{{\"type\":\"injection\",\"hazard\":{hazard},\"series\":1,\"start_ns\":10000000000,\"end_ns\":20000000000}}");
    }
    while let Some(Reverse((time, _, id))) = q.pop() {
        let active = id == 1 && (10_000_000_000..=20_000_000_000).contains(&time);
        core.tick(time, |r| results.push(r));
        if active && (hazard == 1 || hazard == 7) && time < 20_000_000_000 {
            continue;
        }
        let mut sample = Sample {
            series: id,
            event_ns: time,
            arrival_ns: time,
            sequence: Some((time / 1_000_000_000) as u64),
            value: 100.0 + (rng.next() % 10) as f64,
            counter: false,
        };
        if active {
            match hazard {
                2 => sample.value = 0.,
                3 => {
                    sample.counter = true;
                    sample.value = -1.
                }
                4 => sample.value = f64::INFINITY,
                5 => sample.event_ns -= 2_000_000_000,
                8 => sample.event_ns -= 2_000_000_000,
                _ => {}
            }
        }
        let count = if active && hazard == 6 { 20 } else { 1 };
        for _ in 0..count {
            core.observe(sample, |r| results.push(r));
        }
    }
    core.flush(|r| results.push(r));
    for r in results {
        let active = r.series == 1 && (10_000_000_000..=23_000_000_000).contains(&r.last_ns);
        let n = 1 + r.verdict.suppressed as u64;
        if active && hazard > 0 && r.verdict.flags & (1 << (hazard - 1)) != 0 && detected.is_none()
        {
            detected = Some(r.last_ns - 10_000_000_000);
        }
        if !active && !r.missing {
            clean += n;
            if r.verdict.flags & 1023 != 0 {
                flagged += n;
            }
        }
        seen += n;
        println!("{{\"type\":\"verdict\",\"series\":{},\"time_ns\":{},\"flags\":{},\"confidence\":{},\"suppressed\":{},\"missing\":{}}}",r.series,r.last_ns,r.verdict.flags,r.verdict.confidence,r.verdict.suppressed,r.missing);
    }
    println!("{{\"type\":\"score\",\"hazard\":{},\"detected\":{},\"time_to_detect_ns\":{},\"false_positive_samples\":{},\"clean_samples\":{},\"accounted\":{}}}",hazard,detected.is_some(),detected.map_or("null".to_string(),|x|x.to_string()),flagged,clean,seen);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rng_reproducible() {
        let mut a = Rng::new(1);
        let mut b = Rng::new(1);
        for _ in 0..100 {
            assert_eq!(a.next(), b.next());
        }
    }
}

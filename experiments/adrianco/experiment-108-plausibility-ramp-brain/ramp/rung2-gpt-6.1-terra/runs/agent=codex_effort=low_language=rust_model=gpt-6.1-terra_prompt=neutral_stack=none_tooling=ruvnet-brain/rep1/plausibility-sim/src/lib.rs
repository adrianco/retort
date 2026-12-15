use plausibility_core::{Config, Core, Sample, Verdict, UNCHECKED};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
/// SplitMix64 seeded xoshiro256**; the stream is independent of external crates.
pub struct Rng([u64; 4]);
impl Rng {
    pub fn new(mut seed: u64) -> Self {
        let mut s = [0; 4];
        for x in &mut s {
            seed = seed.wrapping_add(0x9e3779b97f4a7c15);
            let mut z = seed;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
            *x = z ^ (z >> 31)
        }
        Self(s)
    }
    pub fn next_u64(&mut self) -> u64 {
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
#[derive(Clone, Copy, Debug)]
pub struct Injection {
    pub series: u64,
    pub start: i64,
    pub end: i64,
    pub flag: u16,
    pub derived: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Record {
    pub series: u64,
    pub time: i64,
    pub verdict: Verdict,
}
#[derive(Debug, PartialEq)]
pub struct Score {
    pub targets: usize,
    pub detected: usize,
    pub false_positive_samples: u64,
    pub clean_samples: u64,
    pub detection_ns: Vec<i64>,
}
pub fn score(injections: &[Injection], records: &[Record], expected_interval: i64) -> Score {
    let mut out = Score {
        targets: 0,
        detected: 0,
        false_positive_samples: 0,
        clean_samples: 0,
        detection_ns: Vec::new(),
    };
    for inj in injections.iter().filter(|i| !i.derived) {
        out.targets += 1;
        if let Some(t) = records
            .iter()
            .filter(|r| {
                r.series == inj.series
                    && r.time >= inj.start
                    && r.time <= inj.end.saturating_add(expected_interval.saturating_mul(3))
                    && r.verdict.flags & inj.flag != 0
            })
            .map(|r| r.time)
            .min()
        {
            out.detected += 1;
            out.detection_ns.push(t - inj.start)
        }
    }
    for r in records {
        if !injections.iter().any(|i| {
            i.series == r.series
                && r.time >= i.start
                && r.time <= i.end.saturating_add(expected_interval.saturating_mul(3))
        }) {
            let n = 1 + r.verdict.suppressed as u64;
            out.clean_samples += n;
            if r.verdict.flags & !(UNCHECKED | plausibility_core::SUMMARISED) != 0 {
                out.false_positive_samples += n
            }
        }
    }
    out
}
/// Three deterministic zone series in event-time order. The optional delayed
/// scenario changes event time for zone b during seconds 5 through 9.
pub fn run(seed: u64, scenario: &str) -> (Vec<Sample>, Vec<Record>, Vec<Injection>) {
    let mut rng = Rng::new(seed);
    let mut queue = BinaryHeap::new();
    for t in 0..20i64 {
        for zone in 0..3u64 {
            queue.push(Reverse((t * 1_000_000_000, zone)));
        }
    }
    let mut core = Core::new(3, Config::default());
    let mut samples = Vec::new();
    let mut records = Vec::new();
    let mut injections = Vec::new();
    if scenario == "delay" {
        injections.push(Injection {
            series: 1,
            start: 5_000_000_000,
            end: 9_000_000_000,
            flag: plausibility_core::DELAYED,
            derived: false,
        });
    }
    while let Some(Reverse((time, zone))) = queue.pop() {
        let delayed =
            scenario == "delay" && zone == 1 && (5_000_000_000..=9_000_000_000).contains(&time);
        let s = Sample {
            series: zone,
            event_ns: time - if delayed { 600_000_000 } else { 0 },
            arrival_ns: time,
            sequence: (time / 1_000_000_000) as u64,
            value: 100.0 + (rng.next_u64() % 10) as f64,
        };
        let v = core.observe(s);
        samples.push(s);
        records.push(Record {
            series: zone,
            time,
            verdict: v,
        });
    }
    (samples, records, injections)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_and_detects() {
        let (a, b, i) = run(42, "delay");
        let (aa, bb, _) = run(42, "delay");
        assert_eq!(
            a.iter().map(|s| s.value.to_bits()).collect::<Vec<_>>(),
            aa.iter().map(|s| s.value.to_bits()).collect::<Vec<_>>()
        );
        assert_eq!(
            b.iter().map(|r| r.verdict).collect::<Vec<_>>(),
            bb.iter().map(|r| r.verdict).collect::<Vec<_>>()
        );
        let s = score(&i, &b, 1_000_000_000);
        assert_eq!(s.detected, 1);
        assert_eq!(s.false_positive_samples, 0)
    }
    #[test]
    fn clean() {
        let (_, r, i) = run(1, "clean");
        assert_eq!(score(&i, &r, 1_000_000_000).false_positive_samples, 0)
    }
}

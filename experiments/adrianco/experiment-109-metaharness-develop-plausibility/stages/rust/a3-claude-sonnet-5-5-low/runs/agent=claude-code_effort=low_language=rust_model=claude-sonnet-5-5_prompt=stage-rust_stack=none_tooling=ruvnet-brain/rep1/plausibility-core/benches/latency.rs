//! Latency benchmark (harness-free): `cargo bench -p plausibility-core`.
//! Reports bulk ns/sample and per-call p50/p99/p99.9 at several cardinalities.
use plausibility_core::*;
use std::time::Instant;

fn rng(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}

fn run(series: usize, total: usize) {
    let mut t = ThresholdTable::new(1);
    t.default.min = 0.0;
    t.default.max = 1e12;
    t.default.max_step = 1e9;
    let mut f = Filter::new(series, t);
    let mut st = 88172645463325252u64;
    let mut out = 0u64;
    // pre-generate so generation cost is not measured
    let mut samples = Vec::with_capacity(total);
    let mut ctr = vec![0f64; series];
    for i in 0..total {
        let sid = (rng(&mut st) % series as u64) + 1;
        let ev = (i as i64) * 1_000_000_000 / series as i64; // one sample/s per series
        ctr[(sid - 1) as usize] += 1.0 + (rng(&mut st) % 5) as f64;
        samples.push(Sample {
            series: sid, has_seq: false, seq: 0, event_ns: ev, arrival_ns: ev + 20_000_000,
            value: ctr[(sid - 1) as usize],
        });
    }
    let mut sink = |r: &Record| out += r.verdict.confidence as u64;
    // warm-up pass populates series
    for s in samples.iter().take(series * 2) {
        f.observe(s, &mut sink);
    }
    let start = Instant::now();
    for s in &samples {
        f.observe(s, &mut sink);
    }
    let bulk = start.elapsed().as_nanos() as f64 / total as f64;
    let mut lat = Vec::with_capacity(total / 8);
    for (i, s) in samples.iter().enumerate() {
        if i % 8 == 0 {
            let a = Instant::now();
            f.observe(s, &mut sink);
            lat.push(a.elapsed().as_nanos() as u64);
        } else {
            f.observe(s, &mut sink);
        }
    }
    lat.sort_unstable();
    let p = |q: f64| lat[((lat.len() - 1) as f64 * q) as usize];
    println!(
        "series={series:>7} samples={total:>8}  mean={bulk:6.1} ns/sample  per-call p50={} p99={} p99.9={} ns (timer overhead included)  [{}]",
        p(0.5), p(0.99), p(0.999), out & 1
    );
}

fn main() {
    println!("plausibility-core hot path latency (target: ~1 us/sample)");
    run(100, 1_000_000);
    run(10_000, 2_000_000);
    run(100_000, 2_000_000);
}

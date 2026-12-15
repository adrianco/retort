//! Latency benchmark: `cargo bench -p plausibility-core`.
use plausibility_core::*;
use std::time::Instant;

fn main() {
    for &card in &[100u64, 4096, 65536] {
        let mut p = Params::default();
        p.max_series = card as u32;
        p.default_config.budget = 1000;
        let mut f = Filter::new(p);
        let n = 5_000_000u64;
        let mut sink_count = 0u64;
        let start = Instant::now();
        for i in 0..n {
            let t = (i / card) as i64 * 1_000_000_000 + (i % card) as i64;
            let s = Sample { series: i % card, event_ns: t, arrival_ns: t + 5_000_000, seq: 0, value: (i % 7) as f64 };
            f.observe(&s, &mut |_| sink_count += 1);
        }
        let ns = start.elapsed().as_nanos() as f64 / n as f64;
        println!("cardinality {card:>6}: {ns:.1} ns/sample ({sink_count} records)");
    }
}

use plausibility_core::{Config, Core, Sample};
use std::time::Instant;
fn main() {
    let mut core = Core::new(Config::default());
    let n = 1_000_000u64;
    let start = Instant::now();
    for i in 0..n {
        core.observe(Sample {
            series_id: i % 100_000,
            event_time_ns: i as i64,
            arrival_time_ns: i as i64,
            sequence: i,
            value: (i & 255) as f64,
            is_counter: false,
        });
    }
    println!(
        "observe: {:.1} ns/sample",
        start.elapsed().as_nanos() as f64 / n as f64
    );
}

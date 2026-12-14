use plausibility_core::{Config, Core, Sample};
use std::time::Instant;
fn main() {
    let mut core = Core::new(100_000, Config::default());
    let mut times = Vec::with_capacity(100_000);
    for i in 0..100_000 {
        let s = Sample {
            series: i,
            event_ns: 0,
            arrival_ns: 0,
            sequence: None,
            value: 1.0,
            counter: false,
        };
        let start = Instant::now();
        core.observe(s, |record| {
            std::hint::black_box(record);
        });
        times.push(start.elapsed().as_nanos());
    }
    times.sort_unstable();
    println!(
        "100000 active series, observe p99: {} ns (includes clock overhead)",
        times[99_000]
    );
}

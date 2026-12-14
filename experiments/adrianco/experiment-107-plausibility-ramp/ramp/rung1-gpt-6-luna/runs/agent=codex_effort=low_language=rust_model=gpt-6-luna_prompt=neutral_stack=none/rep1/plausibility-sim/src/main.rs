use plausibility_sim::{expected_jsonl, input_jsonl, score, simulate, simulate_clean, Hazard};
use std::{fs, path::PathBuf};
fn main() {
    let mut args = std::env::args().skip(1);
    let scenario = args.next().unwrap_or_else(|| "all".into());
    let seed = args.next().and_then(|x| x.parse().ok()).unwrap_or(1);
    if scenario == "generate-corpus" {
        let root = PathBuf::from("corpus");
        for h in Hazard::ALL {
            let run = simulate(h, seed);
            let dir = root.join(h.name());
            fs::create_dir_all(&dir).expect("create corpus directory");
            fs::write(dir.join("input.jsonl"), input_jsonl(&run)).expect("write corpus input");
            fs::write(dir.join("expected.jsonl"), expected_jsonl(&run))
                .expect("write corpus expected");
        }
        let run = simulate_clean(seed);
        let dir = root.join("clean");
        fs::create_dir_all(&dir).expect("create corpus directory");
        fs::write(dir.join("input.jsonl"), input_jsonl(&run)).expect("write corpus input");
        fs::write(dir.join("expected.jsonl"), expected_jsonl(&run)).expect("write corpus expected");
        return;
    }
    if scenario == "clean" {
        let run = simulate_clean(seed);
        println!(
            "scenario=clean seed={} records={} flagged={}",
            seed,
            run.records.len(),
            run.records.iter().filter(|r| r.verdict.flags != 0).count()
        );
        return;
    }
    let hazards: Vec<_> = if scenario == "all" {
        Hazard::ALL.to_vec()
    } else {
        Hazard::ALL
            .into_iter()
            .filter(|h| h.name() == scenario)
            .collect()
    };
    if hazards.is_empty() {
        eprintln!("unknown scenario: {scenario}");
        std::process::exit(2)
    }
    for h in hazards {
        let run = simulate(h, seed);
        let s = &score(&run)[0];
        println!("scenario={} seed={} records={} detected={} false_positive_rate={:.4} time_to_detect_ns={}",h.name(),seed,run.records.len(),s.detected,s.false_positive_rate,s.time_to_detect_ns.map(|x|x.to_string()).unwrap_or_else(||"none".into()));
    }
}

use plausibility_sim::{run, score};
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut scenario = "clean";
    let mut seed = 1;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--scenario" if i + 1 < args.len() => {
                i += 1;
                scenario = &args[i]
            }
            "--seed" if i + 1 < args.len() => {
                i += 1;
                seed = args[i].parse().expect("invalid seed")
            }
            _ => {
                eprintln!("usage: plausibility-sim [--scenario clean|delay] [--seed N]");
                std::process::exit(2)
            }
        }
        i += 1
    }
    if scenario != "clean" && scenario != "delay" {
        eprintln!("unknown scenario: {scenario}");
        std::process::exit(2)
    }
    let (samples, records, injections) = run(seed, scenario);
    let score = score(&injections, &records, 1_000_000_000);
    println!("scenario={scenario} seed={seed} samples={} targets={} detected={} false_positives={} clean_samples={} detection_ns={:?}",samples.len(),score.targets,score.detected,score.false_positive_samples,score.clean_samples,score.detection_ns);
}

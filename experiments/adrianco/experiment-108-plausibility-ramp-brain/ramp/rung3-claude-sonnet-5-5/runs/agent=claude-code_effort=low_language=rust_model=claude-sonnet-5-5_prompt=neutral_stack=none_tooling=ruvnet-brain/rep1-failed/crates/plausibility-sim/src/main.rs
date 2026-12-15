use plausibility_sim::{codec, corpus, score, sim};
use std::path::Path;

fn die(m: &str) -> ! {
    eprintln!("error: {m}");
    std::process::exit(1)
}

fn usage() -> ! {
    eprintln!("usage:
  plausibility-sim generate <scenario.toml> <outdir>     write input.jsonl + ground_truth.jsonl
  plausibility-sim filter <input.jsonl> <output.jsonl>   run the Rust reference hot path
  plausibility-sim score <output.jsonl> <ground_truth.jsonl>
  plausibility-sim run <scenario.toml>                   generate, filter and score in one step
  plausibility-sim fuzz <first-seed> <count> <dir>     edge-biased streams + reference output
  plausibility-sim corpus update|verify [scenarios] [corpus]");
    std::process::exit(2)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let s = |i: usize| a.get(i).map(|x| x.as_str()).unwrap_or_else(|| usage());
    match s(0) {
        "generate" => {
            let sc = sim::load_scenario(&std::fs::read_to_string(s(1)).unwrap_or_else(|e| die(&e.to_string()))).unwrap_or_else(|e| die(&e));
            let g = sim::generate(&sc).unwrap_or_else(|e| die(&e));
            std::fs::create_dir_all(s(2)).unwrap();
            std::fs::write(Path::new(s(2)).join("input.jsonl"), g.input).unwrap();
            std::fs::write(Path::new(s(2)).join("ground_truth.jsonl"), g.ground_truth).unwrap();
        }
        "filter" => {
            let recs = codec::run_filter(&std::fs::read_to_string(s(1)).unwrap_or_else(|e| die(&e.to_string()))).unwrap_or_else(|e| die(&e));
            std::fs::write(s(2), codec::records_to_jsonl(&recs)).unwrap();
        }
        "score" => {
            let recs = codec::parse_records(&std::fs::read_to_string(s(1)).unwrap()).unwrap_or_else(|e| die(&e));
            let gt = score::parse_ground_truth(&std::fs::read_to_string(s(2)).unwrap()).unwrap_or_else(|e| die(&e));
            print!("{}", score::score(&recs, &gt).report());
        }
        "run" => {
            let sc = sim::load_scenario(&std::fs::read_to_string(s(1)).unwrap_or_else(|e| die(&e.to_string()))).unwrap_or_else(|e| die(&e));
            let g = sim::generate(&sc).unwrap_or_else(|e| die(&e));
            let recs = codec::run_filter(&g.input).unwrap_or_else(|e| die(&e));
            let gt = score::parse_ground_truth(&g.ground_truth).unwrap();
            println!("scenario {} seed {}: {} records", sc.name, sc.seed, recs.len());
            print!("{}", score::score(&recs, &gt).report());
        }
        "fuzz" => {
            let seed: u64 = s(1).parse().unwrap_or_else(|_| usage());
            let n: u64 = s(2).parse().unwrap_or_else(|_| usage());
            plausibility_sim::fuzz::write(Path::new(s(3)), seed, n).unwrap_or_else(|e| die(&e));
        }
        "corpus" => {
            let scen = Path::new(a.get(2).map(|x| x.as_str()).unwrap_or("scenarios"));
            let out = Path::new(a.get(3).map(|x| x.as_str()).unwrap_or("corpus"));
            let rows = corpus::materialise(scen, out).unwrap_or_else(|e| die(&e));
            let manifest: String = rows.iter().map(|r| r.to_string() + "\n").collect();
            let mpath = out.join("manifest.jsonl");
            match s(1) {
                "update" => { std::fs::write(&mpath, manifest).unwrap(); println!("wrote {} rows to {}", rows.len(), mpath.display()); }
                "verify" => {
                    let old = std::fs::read_to_string(&mpath).unwrap_or_else(|_| die("no manifest; run `corpus update`"));
                    if old != manifest { die("manifest mismatch: regenerated corpus differs from corpus/manifest.jsonl"); }
                    println!("corpus ok ({} scenarios)", rows.len());
                }
                _ => usage(),
            }
        }
        _ => usage(),
    }
}

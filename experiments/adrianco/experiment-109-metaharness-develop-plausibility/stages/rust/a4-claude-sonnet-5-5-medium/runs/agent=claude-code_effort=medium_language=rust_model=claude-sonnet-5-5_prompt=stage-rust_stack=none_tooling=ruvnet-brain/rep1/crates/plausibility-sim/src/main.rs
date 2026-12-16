use plausibility_sim::corpus;
use plausibility_sim::model::generate;
use plausibility_sim::score::{parse_truth, score, Score};
use plausibility_sim::{load_scenario, records_jsonl, run_core};
use std::path::PathBuf;

const USAGE: &str = "plausibility-sim <command>

  list                                   list scenarios
  gen    <scenario> [--seed N] --out DIR write input.jsonl and truth.jsonl
  run    <scenario> [--seed N] [--out DIR]
                                         generate, run the Rust core, score, print the report
                                         (--out also writes input/truth/output.jsonl)
  score  --truth F --output F            score an output.jsonl against truth.jsonl
  corpus verify|update|export [--out DIR] golden corpus manifest tools
  all                                    run every scenario and print a combined score

options: --scenarios DIR (default ./scenarios or $PLAUSIBILITY_SCENARIOS)
         --manifest FILE (default ./corpus/MANIFEST.tsv)";

struct Args {
    pos: Vec<String>,
    seed: Option<u64>,
    out: Option<PathBuf>,
    dir: PathBuf,
    manifest: PathBuf,
    truth: Option<PathBuf>,
    output: Option<PathBuf>,
}

fn parse_args() -> Args {
    let mut a = Args {
        pos: vec![],
        seed: None,
        out: None,
        dir: std::env::var("PLAUSIBILITY_SCENARIOS").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("scenarios")),
        manifest: PathBuf::from("corpus/MANIFEST.tsv"),
        truth: None,
        output: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        let mut val = || it.next().unwrap_or_else(|| fail(&format!("{x} needs a value")));
        match x.as_str() {
            "--seed" => a.seed = Some(val().parse().unwrap_or_else(|_| fail("bad seed"))),
            "--out" => a.out = Some(PathBuf::from(val())),
            "--scenarios" => a.dir = PathBuf::from(val()),
            "--manifest" => a.manifest = PathBuf::from(val()),
            "--truth" => a.truth = Some(PathBuf::from(val())),
            "--output" => a.output = Some(PathBuf::from(val())),
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0)
            }
            _ => a.pos.push(x),
        }
    }
    a
}

fn fail(m: &str) -> ! {
    eprintln!("error: {m}");
    std::process::exit(1)
}

fn write(dir: &PathBuf, name: &str, content: &str) {
    std::fs::create_dir_all(dir).unwrap_or_else(|e| fail(&e.to_string()));
    std::fs::write(dir.join(name), content).unwrap_or_else(|e| fail(&e.to_string()));
}

fn main() {
    let a = parse_args();
    let cmd = a.pos.first().map(|s| s.as_str()).unwrap_or("");
    match cmd {
        "list" => {
            for n in corpus::scenario_names(&a.dir).unwrap_or_else(|e| fail(&e)) {
                let sc = load_scenario(&n, &a.dir).unwrap_or_else(|e| fail(&e));
                println!("{:14} {}", sc.name, sc.description);
            }
        }
        "gen" | "run" => {
            let name = a.pos.get(1).unwrap_or_else(|| fail("scenario required"));
            let sc = load_scenario(name, &a.dir).unwrap_or_else(|e| fail(&e));
            let g = generate(&sc, a.seed);
            eprintln!("scenario {} seed {}: {} samples, {} truth records", sc.name, a.seed.unwrap_or(sc.seed), g.samples, g.truth.len());
            if cmd == "gen" {
                let out = a.out.clone().unwrap_or_else(|| fail("--out required"));
                write(&out, "input.jsonl", &g.input);
                write(&out, "truth.jsonl", &g.truth_jsonl);
                return;
            }
            let recs = run_core(&g.input).unwrap_or_else(|e| fail(&e));
            if let Some(out) = &a.out {
                write(out, "input.jsonl", &g.input);
                write(out, "truth.jsonl", &g.truth_jsonl);
                write(out, "output.jsonl", &records_jsonl(&recs));
            }
            print!("{}", score(&g.truth, &recs).report());
        }
        "all" => {
            let mut total = Score::default();
            for n in corpus::scenario_names(&a.dir).unwrap_or_else(|e| fail(&e)) {
                let sc = load_scenario(&n, &a.dir).unwrap_or_else(|e| fail(&e));
                let g = generate(&sc, a.seed);
                let recs = run_core(&g.input).unwrap_or_else(|e| fail(&e));
                total.merge(&score(&g.truth, &recs));
            }
            print!("{}", total.report());
        }
        "score" => {
            let t = std::fs::read_to_string(a.truth.unwrap_or_else(|| fail("--truth required"))).unwrap_or_else(|e| fail(&e.to_string()));
            let o = std::fs::read_to_string(a.output.unwrap_or_else(|| fail("--output required"))).unwrap_or_else(|e| fail(&e.to_string()));
            let truth = parse_truth(&t).unwrap_or_else(|e| fail(&e));
            let recs: Vec<_> = o
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| plausibility_core::wire::parse_record(l).unwrap_or_else(|e| fail(&e)))
                .collect();
            print!("{}", score(&truth, &recs).report());
        }
        "corpus" => match a.pos.get(1).map(|s| s.as_str()) {
            Some("update") => {
                let rows = corpus::update(&a.dir, &a.manifest).unwrap_or_else(|e| fail(&e));
                println!("wrote {} rows to {}", rows.len(), a.manifest.display());
            }
            Some("verify") => {
                let p = corpus::verify(&a.dir, &a.manifest).unwrap_or_else(|e| fail(&e));
                if p.is_empty() {
                    println!("corpus verified");
                } else {
                    for x in &p {
                        eprintln!("{x}");
                    }
                    std::process::exit(1);
                }
            }
            Some("export") => {
                let out = a.out.clone().unwrap_or_else(|| fail("--out required"));
                let n = corpus::export(&a.dir, &a.manifest, &out).unwrap_or_else(|e| fail(&e));
                println!("exported {n} corpus entries to {}", out.display());
            }
            _ => fail("corpus verify|update|export"),
        },
        _ => {
            println!("{USAGE}");
            std::process::exit(if cmd.is_empty() { 0 } else { 2 });
        }
    }
}

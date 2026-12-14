use plausibility_corpus::*;
use plausibility_sim::*;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::exit;

const USAGE: &str = "plausibility-sim <command>

  run    --scenario <name|file.toml> [--out DIR]   simulate, filter, score
  corpus [--scenarios DIR] [--out DIR]             write golden corpus + MANIFEST.tsv
  verify [--scenarios DIR] [--corpus DIR]          regenerate, check hashes, run core
  random [--seed N] [--count N] [--out DIR]        edge-case streams for differential tests
";

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn load_scenario(s: &str) -> Scenario {
    let p = if s.ends_with(".toml") { PathBuf::from(s) } else { PathBuf::from(format!("scenarios/{s}.toml")) };
    let text = std::fs::read_to_string(&p).unwrap_or_else(|e| {
        eprintln!("cannot read {}: {e}", p.display());
        exit(2)
    });
    Scenario::from_toml(&text).unwrap_or_else(|e| {
        eprintln!("{}: {e}", p.display());
        exit(2)
    })
}

fn sha(s: &[u8]) -> String {
    Sha256::digest(s).iter().map(|b| format!("{b:02x}")).collect()
}

fn write(p: &Path, s: &str) {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(p, s).unwrap_or_else(|e| panic!("write {}: {e}", p.display()));
}

fn scenario_files(dir: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| {
            eprintln!("{dir}: {e}");
            exit(2)
        })
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false))
        .collect();
    v.sort();
    v
}

struct Generated {
    scenario_text: String,
    input: String,
    expected: String,
    records: usize,
}

fn generate(path: &Path) -> Generated {
    let text = std::fs::read_to_string(path).unwrap();
    let sc = Scenario::from_toml(&text).unwrap();
    let out = simulate(&sc);
    let recs = run_ops(&out.ops);
    Generated {
        scenario_text: text,
        input: to_jsonl(&out.ops, op_to_json),
        expected: to_jsonl(&recs, record_to_json),
        records: recs.len(),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("run") => {
            let sc = load_scenario(&arg(&args, "--scenario").unwrap_or_else(|| "clean".into()));
            let out_dir = PathBuf::from(arg(&args, "--out").unwrap_or_else(|| format!("runs/{}", sc.name)));
            let sim = simulate(&sc);
            let recs = run_ops(&sim.ops);
            let sc_res = score::score(&sim.truth, &recs);
            write(&out_dir.join("input.jsonl"), &to_jsonl(&sim.ops, op_to_json));
            write(&out_dir.join("output.jsonl"), &to_jsonl(&recs, record_to_json));
            write(
                &out_dir.join("ground_truth.jsonl"),
                &sim.truth.iter().map(|t| serde_json::to_string(t).unwrap() + "\n").collect::<String>(),
            );
            let names: serde_json::Map<String, serde_json::Value> =
                sim.series.iter().map(|s| (s.id.to_string(), serde_json::json!(s.name))).collect();
            write(&out_dir.join("series.json"), &serde_json::to_string_pretty(&names).unwrap());
            write(&out_dir.join("score.json"), &serde_json::to_string_pretty(&sc_res).unwrap());
            println!("scenario {} ({} input ops, {} records) -> {}", sc.name, sim.ops.len(), recs.len(), out_dir.display());
            print!("{}", sc_res.table());
        }
        Some("corpus") => {
            let dir = arg(&args, "--scenarios").unwrap_or_else(|| "scenarios".into());
            let out = PathBuf::from(arg(&args, "--out").unwrap_or_else(|| "corpus".into()));
            let mut manifest = String::from("# scenario\tseed\tscenario_sha256\tinput_sha256\texpected_sha256\trecords\n");
            for p in scenario_files(&dir) {
                let g = generate(&p);
                let sc = Scenario::from_toml(&g.scenario_text).unwrap();
                write(&out.join(&sc.name).join("input.jsonl"), &g.input);
                write(&out.join(&sc.name).join("expected.jsonl"), &g.expected);
                manifest.push_str(&format!(
                    "{}\t{}\t{}\t{}\t{}\t{}\n",
                    sc.name,
                    sc.seed,
                    sha(g.scenario_text.as_bytes()),
                    sha(g.input.as_bytes()),
                    sha(g.expected.as_bytes()),
                    g.records
                ));
                println!("{:<24} {:>7} records", sc.name, g.records);
            }
            write(&out.join("MANIFEST.tsv"), &manifest);
        }
        Some("verify") => {
            let dir = arg(&args, "--scenarios").unwrap_or_else(|| "scenarios".into());
            let corpus = PathBuf::from(arg(&args, "--corpus").unwrap_or_else(|| "corpus".into()));
            let manifest = std::fs::read_to_string(corpus.join("MANIFEST.tsv")).expect("MANIFEST.tsv");
            let mut failed = false;
            let files = scenario_files(&dir);
            for line in manifest.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
                let f: Vec<&str> = line.split('\t').collect();
                let Some(p) = files.iter().find(|p| {
                    Scenario::from_toml(&std::fs::read_to_string(p).unwrap()).map(|s| s.name == f[0]).unwrap_or(false)
                }) else {
                    println!("FAIL {}: scenario file missing", f[0]);
                    failed = true;
                    continue;
                };
                let a = generate(p);
                let b = generate(p);
                let mut problems = vec![];
                if a.input != b.input || a.expected != b.expected {
                    problems.push("two generations differ".to_string());
                }
                if sha(a.scenario_text.as_bytes()) != f[2] {
                    problems.push("scenario hash changed".into());
                }
                if sha(a.input.as_bytes()) != f[3] {
                    problems.push("input hash changed".into());
                }
                if sha(a.expected.as_bytes()) != f[4] {
                    problems.push("expected hash changed".into());
                }
                // run the core against the checked-in files, comparing parsed records
                let dirp = corpus.join(f[0]);
                if let (Ok(inp), Ok(exp)) =
                    (std::fs::read_to_string(dirp.join("input.jsonl")), std::fs::read_to_string(dirp.join("expected.jsonl")))
                {
                    let ops = parse_jsonl(&inp, op_from_json).unwrap();
                    let want = parse_jsonl(&exp, record_from_json).unwrap();
                    if let Some(d) = diff_records(&run_ops(&ops), &want) {
                        problems.push(format!("core differs: {d}"));
                    }
                } else {
                    problems.push("corpus files missing (run `corpus`)".into());
                }
                if problems.is_empty() {
                    println!("ok   {}", f[0]);
                } else {
                    failed = true;
                    println!("FAIL {}: {}", f[0], problems.join("; "));
                }
            }
            exit(if failed { 1 } else { 0 });
        }
        Some("random") => {
            let seed: u64 = arg(&args, "--seed").and_then(|s| s.parse().ok()).unwrap_or(1);
            let count: u64 = arg(&args, "--count").and_then(|s| s.parse().ok()).unwrap_or(1000);
            let out = PathBuf::from(arg(&args, "--out").unwrap_or_else(|| "corpus-random".into()));
            let mut inputs = String::new();
            let mut expected = String::new();
            for i in 0..count {
                let ops = random_stream(seed.wrapping_mul(1_000_003).wrapping_add(i));
                let recs = run_ops(&ops);
                // one stream per line pair: ops array / records array
                let o: Vec<_> = ops.iter().map(op_to_json).collect();
                let r: Vec<_> = recs.iter().map(record_to_json).collect();
                inputs.push_str(&serde_json::Value::Array(o).to_string());
                inputs.push('\n');
                expected.push_str(&serde_json::Value::Array(r).to_string());
                expected.push('\n');
            }
            write(&out.join("streams.jsonl"), &inputs);
            write(&out.join("expected.jsonl"), &expected);
            println!("wrote {count} streams to {}", out.display());
        }
        _ => {
            eprint!("{USAGE}");
            exit(2)
        }
    }
}

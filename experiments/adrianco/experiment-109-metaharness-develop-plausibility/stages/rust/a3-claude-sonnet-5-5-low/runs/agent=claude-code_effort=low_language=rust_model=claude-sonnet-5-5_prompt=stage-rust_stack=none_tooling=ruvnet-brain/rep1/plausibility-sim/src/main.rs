use plausibility_sim::{corpus, jsonl, load_scenario, score_texts, simulate};
use std::fs;
use std::path::Path;

fn usage() -> ! {
    eprintln!(
        "usage:
  plausibility-sim gen <scenario.toml> <outdir>     write input.jsonl, ground_truth.jsonl
  plausibility-sim run <input.jsonl> <out.jsonl>    run the Rust core over an input stream
  plausibility-sim score <ground_truth.jsonl> <records.jsonl>
  plausibility-sim sim <scenario.toml> [outdir]     generate, run, score; print the score
  plausibility-sim corpus update|verify [scenarios_dir] [manifest] [outdir]"
    );
    std::process::exit(2)
}

fn die<T>(r: Result<T, String>) -> T {
    r.unwrap_or_else(|e| {
        eprintln!("error: {e}");
        std::process::exit(1)
    })
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| a.get(i).map(|s| s.as_str());
    match arg(0) {
        Some("gen") => {
            let (sc, out) = (arg(1).unwrap_or_else(|| usage()), arg(2).unwrap_or_else(|| usage()));
            let sc = die(load_scenario(Path::new(sc)));
            let g = plausibility_sim::gen::generate(&sc);
            die(fs::create_dir_all(out).map_err(|e| e.to_string()));
            die(fs::write(Path::new(out).join("input.jsonl"), jsonl::input_text(&g)).map_err(|e| e.to_string()));
            die(fs::write(Path::new(out).join("ground_truth.jsonl"), jsonl::truth_text(&g)).map_err(|e| e.to_string()));
        }
        Some("run") => {
            let (i, o) = (arg(1).unwrap_or_else(|| usage()), arg(2).unwrap_or_else(|| usage()));
            let text = die(fs::read_to_string(i).map_err(|e| e.to_string()));
            die(fs::write(o, die(jsonl::run_stream(&text))).map_err(|e| e.to_string()));
        }
        Some("score") => {
            let (t, r) = (arg(1).unwrap_or_else(|| usage()), arg(2).unwrap_or_else(|| usage()));
            let t = die(fs::read_to_string(t).map_err(|e| e.to_string()));
            let r = die(fs::read_to_string(r).map_err(|e| e.to_string()));
            println!("{}", die(score_texts(&t, &r)).to_json());
        }
        Some("sim") => {
            let sc = die(load_scenario(Path::new(arg(1).unwrap_or_else(|| usage()))));
            let (input, expected, truth, score) = die(simulate(&sc));
            if let Some(out) = arg(2) {
                die(fs::create_dir_all(out).map_err(|e| e.to_string()));
                let d = Path::new(out);
                die(fs::write(d.join("input.jsonl"), input).map_err(|e| e.to_string()));
                die(fs::write(d.join("expected.jsonl"), expected).map_err(|e| e.to_string()));
                die(fs::write(d.join("ground_truth.jsonl"), truth).map_err(|e| e.to_string()));
            }
            println!("{}", serde_json_pretty(&score.to_json()));
        }
        Some(cmd @ ("update" | "verify")) | Some(cmd @ "corpus") => {
            let (sub, rest) = if cmd == "corpus" { (arg(1).unwrap_or_else(|| usage()), 2) } else { (cmd, 1) };
            let scen = Path::new(arg(rest).unwrap_or("scenarios"));
            let manifest = Path::new(arg(rest + 1).unwrap_or("corpus/manifest.tsv"));
            let out = Path::new(arg(rest + 2).unwrap_or("corpus"));
            match sub {
                "update" => {
                    let rows = die(corpus::manifest_rows(scen, Some(out)));
                    die(fs::write(manifest, corpus::manifest_text(&rows)).map_err(|e| e.to_string()));
                    println!("wrote {} rows to {}", rows.len(), manifest.display());
                }
                "verify" => {
                    let diffs = die(corpus::verify(scen, manifest, Some(out)));
                    if diffs.is_empty() {
                        println!("corpus verified");
                    } else {
                        for d in diffs {
                            eprintln!("{d}");
                        }
                        std::process::exit(1)
                    }
                }
                _ => usage(),
            }
        }
        _ => usage(),
    }
}

fn serde_json_pretty(v: &serde_json::Value) -> String {
    serde_json::to_string_pretty(v).unwrap()
}

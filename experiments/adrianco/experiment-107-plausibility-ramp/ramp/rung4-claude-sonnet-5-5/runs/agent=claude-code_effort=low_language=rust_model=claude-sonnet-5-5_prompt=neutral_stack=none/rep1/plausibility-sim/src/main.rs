use plausibility_sim::{io, scenario, score, sim, viz};
use std::fs;
use std::path::Path;

fn die(m: &str) -> ! {
    eprintln!("error: {}", m);
    std::process::exit(2)
}

fn lines(p: &str) -> Vec<String> {
    fs::read_to_string(p).unwrap_or_else(|e| die(&format!("{}: {}", p, e))).lines().map(String::from).collect()
}

fn write(p: &Path, l: &[String]) {
    let mut s = l.join("\n");
    s.push('\n');
    fs::write(p, s).unwrap_or_else(|e| die(&format!("{}: {}", p.display(), e)));
}

fn gen(scn: &str, dir: &str) -> Vec<sim::Truth> {
    let sc = scenario::parse(&fs::read_to_string(scn).unwrap_or_else(|e| die(&format!("{}: {}", scn, e)))).unwrap_or_else(|e| die(&e));
    let g = sim::generate(&sc);
    fs::create_dir_all(dir).unwrap();
    write(&Path::new(dir).join("input.jsonl"), &g.input);
    let t: Vec<String> = g.truth.iter().map(|t| t.to_json()).collect();
    write(&Path::new(dir).join("truth.jsonl"), &t);
    g.truth
}

fn run(dir: &str) -> Vec<String> {
    let input = fs::read_to_string(Path::new(dir).join("input.jsonl")).unwrap_or_else(|e| die(&e.to_string()));
    let out = io::run_stream(&input).unwrap_or_else(|e| die(&e));
    write(&Path::new(dir).join("output.jsonl"), &out);
    out
}

fn do_score(dir: &str) -> score::Score {
    let truth = score::parse_truth(&fs::read_to_string(Path::new(dir).join("truth.jsonl")).unwrap_or_else(|e| die(&e.to_string()))).unwrap_or_else(|e| die(&e));
    let recs = score::parse_records(&lines(&Path::new(dir).join("output.jsonl").to_string_lossy())).unwrap_or_else(|e| die(&e));
    score::score(&truth, &recs)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        // gen <scenario.toml> <outdir>: input.jsonl + truth.jsonl
        Some("gen") if a.len() == 4 => {
            gen(&a[2], &a[3]);
        }
        // run <dir>: input.jsonl -> output.jsonl through the Rust core (expected.jsonl for the corpus)
        Some("run") if a.len() == 3 => {
            run(&a[2]);
        }
        // fuzz <seed> <n> <dir>: edge-biased random stream (corpus + differential tests)
        Some("fuzz") if a.len() == 5 => {
            fs::create_dir_all(&a[4]).unwrap();
            write(&Path::new(&a[4]).join("input.jsonl"), &plausibility_sim::fuzz::lines(a[2].parse().unwrap_or_else(|_| die("seed")), a[3].parse().unwrap_or_else(|_| die("n"))));
        }
        // viz <dir>: write dir/viz.html (timeline of the first injected series + scoreboard)
        Some("viz") if a.len() == 3 => {
            let d = &a[2];
            let truth = score::parse_truth(&fs::read_to_string(Path::new(d).join("truth.jsonl")).unwrap_or_else(|e| die(&e.to_string()))).unwrap_or_else(|e| die(&e));
            let recs = score::parse_records(&lines(&Path::new(d).join("output.jsonl").to_string_lossy())).unwrap_or_else(|e| die(&e));
            let input = fs::read_to_string(Path::new(d).join("input.jsonl")).unwrap_or_else(|e| die(&e.to_string()));
            let id = truth.first().and_then(|t| t.ids.first().copied()).unwrap_or_else(|| die("no injected series in truth.jsonl"));
            let html = viz::render(id, &id.to_string(), &viz::points_for(&input, id), &recs, &truth, &score::score(&truth, &recs).report());
            fs::write(Path::new(d).join("viz.html"), html).unwrap();
            println!("wrote {}/viz.html", d);
        }
        Some("score") if a.len() == 3 => print!("{}", do_score(&a[2]).report()),
        // scenario <scenario.toml> <outdir>: gen + run + score
        Some("scenario") if a.len() == 4 => {
            gen(&a[2], &a[3]);
            run(&a[3]);
            print!("{}", do_score(&a[3]).report());
        }
        _ => die("usage: pl-sim gen <scenario.toml> <dir> | run <dir> | score <dir> | scenario <scenario.toml> <dir>"),
    }
}

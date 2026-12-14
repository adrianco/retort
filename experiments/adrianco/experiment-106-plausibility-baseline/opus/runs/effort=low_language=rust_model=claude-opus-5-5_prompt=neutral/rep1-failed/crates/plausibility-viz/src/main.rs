//! plausibility-viz --run runs/<scenario> [--out file.html]
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let Some(run) = get("--run") else {
        eprintln!("usage: plausibility-viz --run runs/<scenario> [--out view.html]");
        std::process::exit(2);
    };
    let run = PathBuf::from(run);
    let out = get("--out").map(PathBuf::from).unwrap_or_else(|| run.join("view.html"));
    match plausibility_viz::load_run(&run) {
        Ok(data) => {
            std::fs::write(&out, plausibility_viz::render(&data)).expect("write html");
            println!("wrote {}", out.display());
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}

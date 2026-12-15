use std::net::TcpListener;
use std::path::PathBuf;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let Some(scn) = get("--scenario") else {
        eprintln!("usage: plausibility-viz --scenario scenarios/x.toml [--replay records.jsonl [--truth gt.jsonl]] [--port 8080] [--web viz/dist]");
        std::process::exit(2);
    };
    let text = std::fs::read_to_string(&scn).expect("scenario");
    let run = match get("--replay") {
        Some(p) => plausibility_viz::replay(&std::fs::read_to_string(p).expect("replay"),
            get("--truth").map(|t| std::fs::read_to_string(t).expect("truth")).as_deref(), &text),
        None => plausibility_viz::run_scenario(&text),
    }.unwrap_or_else(|e| { eprintln!("error: {e}"); std::process::exit(1) });
    let port = get("--port").unwrap_or("8080".into());
    let l = TcpListener::bind(format!("127.0.0.1:{port}")).expect("bind");
    eprintln!("plausibility-viz on http://127.0.0.1:{port}/ ({} records)", run.records.len());
    plausibility_viz::serve(l, run, PathBuf::from(get("--web").unwrap_or("viz/dist".into())));
}

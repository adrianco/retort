//! Visualisation server (ADR 11): serves the static SPA in `viz/dist`, and streams topology, records and the
//! scoreboard over WebSocket. Runs a live simulation or replays a recorded run (expected-format JSONL).
use plausibility_sim::{codec, score, sim};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;

pub struct Run {
    pub topology: Value,
    pub records: Vec<Value>,
    pub scoreboard: Value,
}

pub fn topology(series: &[(String, u64)]) -> Value {
    let mut nodes = vec![json!({"id":"customer","kind":"load"})];
    let mut edges = vec![];
    for z in ["a", "b", "c"] {
        let mut prev = "customer".to_string();
        for comp in ["api", "fraud", "payment"] {
            let id = format!("{comp}.{z}");
            let sig: Vec<Value> = series.iter().filter(|(n, _)| n.starts_with(&format!("{id}."))).map(|(n, i)| json!({"name": n, "id": i.to_string()})).collect();
            nodes.push(json!({"id": id, "kind": comp, "zone": z, "series": sig}));
            edges.push(json!({"from": prev, "to": id}));
            prev = id;
        }
    }
    json!({"type":"topology","nodes":nodes,"edges":edges})
}

fn rec_json(r: &plausibility_core::Record) -> Value {
    let mut v = codec::record_to_json(r);
    v["type"] = json!("record");
    v
}

fn scoreboard(recs: &[plausibility_core::Record], gt: Option<&str>) -> Value {
    match gt.and_then(|g| score::parse_ground_truth(g).ok()) {
        Some(g) => json!({"type":"scoreboard","text": score::score(recs, &g).report()}),
        None => json!({"type":"scoreboard","text":"no ground truth"}),
    }
}

/// Live: generate the scenario, run the Rust hot path, score.
pub fn run_scenario(toml_text: &str) -> Result<Run, String> {
    let g = sim::generate(&sim::load_scenario(toml_text)?)?;
    let recs = codec::run_filter(&g.input)?;
    Ok(Run { topology: topology(&g.series), scoreboard: scoreboard(&recs, Some(&g.ground_truth)), records: recs.iter().map(rec_json).collect() })
}

/// Replay a recorded run: `expected.jsonl`-style records, optional ground truth, and series names from `input_toml`.
pub fn replay(records_jsonl: &str, ground_truth: Option<&str>, scenario_toml: &str) -> Result<Run, String> {
    let recs = codec::parse_records(records_jsonl)?;
    let g = sim::generate(&sim::load_scenario(scenario_toml)?)?;
    Ok(Run { topology: topology(&g.series), scoreboard: scoreboard(&recs, ground_truth), records: recs.iter().map(rec_json).collect() })
}

fn content_type(p: &str) -> &'static str {
    if p.ends_with(".js") { "text/javascript" } else if p.ends_with(".css") { "text/css" } else { "text/html; charset=utf-8" }
}

fn handle(mut s: TcpStream, run: Arc<Run>, web: Arc<PathBuf>) {
    let mut peek = [0u8; 2048];
    let n = s.peek(&mut peek).unwrap_or(0);
    let head = String::from_utf8_lossy(&peek[..n]).to_ascii_lowercase();
    if head.contains("upgrade: websocket") {
        let Ok(mut ws) = tungstenite::accept(s) else { return };
        let send = |ws: &mut tungstenite::WebSocket<TcpStream>, v: &Value| ws.send(tungstenite::Message::text(v.to_string())).is_ok();
        if !send(&mut ws, &run.topology) { return }
        for r in &run.records {
            if !send(&mut ws, r) { return }
        }
        send(&mut ws, &run.scoreboard);
        send(&mut ws, &json!({"type":"end","records":run.records.len()}));
        let _ = ws.close(None);
        return;
    }
    let mut buf = vec![0u8; n.max(1)];
    let _ = s.read(&mut buf);
    let line = String::from_utf8_lossy(&buf).lines().next().unwrap_or("").to_string();
    let path = line.split_whitespace().nth(1).unwrap_or("/");
    let path = if path == "/" { "/index.html" } else { path };
    let (status, body, ct) = if path.contains("..") {
        ("400 Bad Request", b"bad".to_vec(), "text/plain")
    } else {
        match std::fs::read(web.join(path.trim_start_matches('/'))) {
            Ok(b) => ("200 OK", b, content_type(path)),
            Err(_) => ("404 Not Found", b"not found".to_vec(), "text/plain"),
        }
    };
    let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    let _ = s.write_all(&body);
}

/// Serve forever on the given listener (one thread per connection).
pub fn serve(l: TcpListener, run: Run, web: PathBuf) {
    let run = Arc::new(run);
    let web = Arc::new(web);
    for c in l.incoming().flatten() {
        let (r, w) = (run.clone(), web.clone());
        std::thread::spawn(move || handle(c, r, w));
    }
}

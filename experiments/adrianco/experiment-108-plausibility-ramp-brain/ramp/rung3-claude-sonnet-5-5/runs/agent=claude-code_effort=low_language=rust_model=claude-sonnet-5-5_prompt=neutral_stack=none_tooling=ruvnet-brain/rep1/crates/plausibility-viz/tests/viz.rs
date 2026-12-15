use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;

fn start(replay: bool) -> u16 {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let toml = std::fs::read_to_string(root.join("scenarios/missing.toml")).unwrap();
    let run = if replay {
        let recs = std::fs::read_to_string(root.join("corpus/missing/expected.jsonl")).unwrap();
        let gt = std::fs::read_to_string(root.join("corpus/missing/ground_truth.jsonl")).unwrap();
        plausibility_viz::replay(&recs, Some(&gt), &toml).unwrap()
    } else {
        plausibility_viz::run_scenario(&toml).unwrap()
    };
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || plausibility_viz::serve(l, run, root.join("viz/dist")));
    port
}

fn collect(port: u16) -> Vec<serde_json::Value> {
    let (mut ws, _) = tungstenite::connect(format!("ws://127.0.0.1:{port}/ws")).unwrap();
    let mut out = vec![];
    while let Ok(m) = ws.read() {
        if let tungstenite::Message::Text(t) = m { out.push(serde_json::from_str(&t).unwrap()); }
    }
    out
}

#[test]
fn live_stream_has_topology_records_scoreboard() {
    let m = collect(start(false));
    assert_eq!(m[0]["type"], "topology");
    assert_eq!(m[0]["nodes"].as_array().unwrap().len(), 1 + 9);
    assert!(m.iter().filter(|x| x["type"] == "record").count() > 100);
    assert!(m.iter().any(|x| x["type"] == "scoreboard" && x["text"].as_str().unwrap().contains("missing")));
    assert_eq!(m.last().unwrap()["type"], "end");
}

#[test]
fn replay_reproduces_live_records() {
    let a = collect(start(false));
    let b = collect(start(true));
    let ra: Vec<_> = a.iter().filter(|x| x["type"] == "record").collect();
    let rb: Vec<_> = b.iter().filter(|x| x["type"] == "record").collect();
    assert_eq!(ra.len(), rb.len());
    assert_eq!(ra[0]["series"], rb[0]["series"]);
}

#[test]
fn serves_static_spa() {
    let port = start(false);
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut r = String::new();
    s.read_to_string(&mut r).unwrap();
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    assert!(r.contains("<svg"));
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.write_all(b"GET /app.js HTTP/1.1\r\n\r\n").unwrap();
    let mut r = String::new();
    s.read_to_string(&mut r).unwrap();
    assert!(r.contains("WebSocket"));
}

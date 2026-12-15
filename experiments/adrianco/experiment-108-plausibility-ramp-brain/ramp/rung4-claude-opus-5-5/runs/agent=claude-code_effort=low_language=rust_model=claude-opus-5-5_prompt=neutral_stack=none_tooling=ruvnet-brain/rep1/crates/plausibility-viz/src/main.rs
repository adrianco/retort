//! plausibility-viz
//!
//! ```text
//! plausibility-viz html  <scenario.toml> [--out FILE] [--no-truth]
//! plausibility-viz serve <scenarios-dir> [--port 8787] [--no-truth]
//! ```
//!
//! `html` writes a self-contained page with the run embedded. `serve`
//! serves the page and the event payload of any scenario over HTTP, with
//! a WebSocket (`/ws?scenario=NAME`, also SSE at `/events`) that replays the
//! run in stream order.

use plausibility_sim::Scenario;
use plausibility_viz::{build_payload, page, render_html, ws_messages};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::{env, fs, process};

fn arg(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned()
}

fn load(p: &Path) -> Scenario {
    let text = fs::read_to_string(p).unwrap_or_else(|e| {
        eprintln!("{}: {e}", p.display());
        process::exit(1)
    });
    Scenario::from_toml(&text).unwrap_or_else(|e| {
        eprintln!("{}: {e}", p.display());
        process::exit(1)
    })
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let truth = !args.iter().any(|a| a == "--no-truth");
    match args.first().map(String::as_str) {
        Some("html") => {
            let sc = load(Path::new(args.get(1).expect("scenario path")));
            let out = arg(&args, "--out").unwrap_or_else(|| format!("out/{}.html", sc.name));
            if let Some(p) = Path::new(&out).parent() {
                fs::create_dir_all(p).unwrap();
            }
            fs::write(&out, render_html(&build_payload(&sc, truth))).unwrap();
            println!("wrote {out}");
        }
        Some("score") => {
            // Hot + cold path score for each scenario given.
            for a in args[1..].iter().filter(|a| a.ends_with(".toml")) {
                let p = build_payload(&load(Path::new(a)), true);
                let s = &p["score"];
                let det: Vec<String> = s["per_hazard"].as_object().unwrap().iter()
                    .filter(|(_, v)| v["injections"].as_u64() > Some(0))
                    .map(|(k, v)| format!("{k} {}/{} ttd {:.2}s", v["detected"], v["injections"], v["mean_ttd_ms"].as_f64().unwrap_or(f64::NAN) / 1e3))
                    .collect();
                println!("{:<26} fp {:.5}  {}", p["scenario"]["name"].as_str().unwrap(), s["false_positive_rate"].as_f64().unwrap(), det.join(", "));
            }
        }
        Some("serve") => {
            let dir = PathBuf::from(args.get(1).cloned().unwrap_or_else(|| "scenarios".into()));
            let port = arg(&args, "--port").unwrap_or_else(|| "8787".into());
            let l = TcpListener::bind(format!("127.0.0.1:{port}")).expect("bind");
            println!("plausibility-viz on http://127.0.0.1:{port}/  (scenarios from {})", dir.display());
            for s in l.incoming().flatten() {
                let dir = dir.clone();
                std::thread::spawn(move || handle(s, &dir, truth));
            }
        }
        _ => {
            eprintln!("usage: plausibility-viz html <scenario.toml> [--out FILE] | serve <dir> [--port N]");
            process::exit(2)
        }
    }
}

fn handle(mut s: TcpStream, dir: &Path, truth: bool) {
    // Peek (do not consume) the request line so the WebSocket handshake can
    // still read the full request.
    let mut buf = [0u8; 2048];
    let n = s.peek(&mut buf).unwrap_or(0);
    let line = String::from_utf8_lossy(&buf[..n]).lines().next().unwrap_or("").to_string();
    let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
    let (route, query) = path.split_once('?').unwrap_or((&path, ""));
    let scen = query.split('&').find_map(|kv| kv.strip_prefix("scenario=")).unwrap_or("clean").to_string();
    let safe = scen.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let respond = |s: &mut TcpStream, ct: &str, body: &str| {
        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    };
    match route {
        "/" => {
            let _ = BufReader::new(&s).read_line(&mut String::new());
            respond(&mut s, "text/html; charset=utf-8", &page())
        }
        "/ws" if safe => {
            // Replay a recorded run over a WebSocket: init, records batches, end.
            let sc = load(&dir.join(format!("{scen}.toml")));
            let p = build_payload(&sc, truth);
            let Ok(mut ws) = tungstenite::accept(s) else { return };
            for m in ws_messages(&p) {
                if ws.send(tungstenite::Message::text(m)).is_err() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let _ = ws.close(None);
            let _ = ws.flush();
        }
        "/scenarios" => {
            let mut names: Vec<String> = fs::read_dir(dir)
                .map(|d| d.flatten().filter_map(|e| e.path().file_stem().map(|x| x.to_string_lossy().into_owned())).collect())
                .unwrap_or_default();
            names.sort();
            respond(&mut s, "application/json", &serde_json::to_string(&names).unwrap());
        }
        "/payload" if safe => {
            let sc = load(&dir.join(format!("{scen}.toml")));
            respond(&mut s, "application/json", &build_payload(&sc, truth).to_string());
        }
        "/events" if safe => {
            // Replay as Server-Sent Events: one event per record batch.
            let sc = load(&dir.join(format!("{scen}.toml")));
            let p = build_payload(&sc, truth);
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\n\r\n");
            let mut head = p.clone();
            head["records"] = serde_json::json!([]);
            let _ = write!(s, "event: init\ndata: {}\n\n", head);
            if let Some(recs) = p["records"].as_array() {
                for chunk in recs.chunks(200) {
                    if write!(s, "event: records\ndata: {}\n\n", serde_json::Value::from(chunk.to_vec())).is_err() {
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            }
            let _ = write!(s, "event: end\ndata: {{}}\n\n");
        }
        _ => {
            let _ = write!(s, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
    }
}

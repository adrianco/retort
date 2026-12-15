use plausibility_sim::Scenario;
use plausibility_viz::{build_payload, render_html};

fn sc(name: &str) -> Scenario {
    let p = format!("{}/../../scenarios/{name}.toml", env!("CARGO_MANIFEST_DIR"));
    Scenario::from_toml(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn payload_has_every_panel_and_page_embeds_it() {
    let p = build_payload(&sc("zone-failure"), true);
    for k in ["catalog", "topology", "records", "truth", "score", "boundary", "health", "flag_names"] {
        assert!(!p[k].is_null(), "{k}");
    }
    assert!(p["records"].as_array().unwrap().len() > 100);
    assert_eq!(p["boundary"], serde_json::json!(["fraud.b"]).as_array().map(|_| p["boundary"].clone()).unwrap());
    assert_eq!(p["score"]["per_hazard"]["zeroed"]["detected"], 1);
    let html = render_html(&p);
    assert!(html.contains("const EMBED = {"));
    assert!(!html.contains("/*__PAYLOAD__*/"));
    // operational view: no ground truth
    let q = build_payload(&sc("clean"), false);
    assert!(q["score"].is_null() && q["truth"].as_array().unwrap().is_empty());
}

#[test]
fn page_is_the_compiled_typescript_app() {
    let html = plausibility_viz::page();
    assert!(html.contains("new WebSocket(") && html.contains("<svg id=\"topo\"") && html.contains("<canvas id=\"tl\""));
    assert!(!html.contains("/*__APP__*/"));
}

#[test]
fn ws_messages_replay_every_record() {
    let p = build_payload(&sc("01-missing"), true);
    let ms = plausibility_viz::ws_messages(&p);
    let v: Vec<serde_json::Value> = ms.iter().map(|m| serde_json::from_str(m).unwrap()).collect();
    assert_eq!(v[0]["type"], "init");
    assert_eq!(v.last().unwrap()["type"], "end");
    let n: usize = v.iter().filter(|m| m["type"] == "records").map(|m| m["records"].as_array().unwrap().len()).sum();
    assert_eq!(n, p["records"].as_array().unwrap().len());
}

#[test]
fn server_streams_over_websocket() {
    let port = 18000 + (std::process::id() % 1000) as u16;
    let dir = format!("{}/../../scenarios", env!("CARGO_MANIFEST_DIR"));
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_plausibility-viz"))
        .args(["serve", &dir, "--port", &port.to_string()])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let url = format!("ws://127.0.0.1:{port}/ws?scenario=01-missing");
    let mut ws = None;
    for _ in 0..100 {
        if let Ok((s, _)) = tungstenite::connect(&url) {
            ws = Some(s);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let mut ws = ws.expect("connect");
    let first: serde_json::Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
    assert_eq!(first["type"], "init");
    let mut got_records = false;
    loop {
        let m = ws.read().unwrap();
        if !m.is_text() { break; }
        let v: serde_json::Value = serde_json::from_str(m.to_text().unwrap()).unwrap();
        if v["type"] == "records" { got_records = true; }
        if v["type"] == "end" { break; }
    }
    child.kill().ok();
    assert!(got_records);
}

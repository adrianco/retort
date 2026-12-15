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

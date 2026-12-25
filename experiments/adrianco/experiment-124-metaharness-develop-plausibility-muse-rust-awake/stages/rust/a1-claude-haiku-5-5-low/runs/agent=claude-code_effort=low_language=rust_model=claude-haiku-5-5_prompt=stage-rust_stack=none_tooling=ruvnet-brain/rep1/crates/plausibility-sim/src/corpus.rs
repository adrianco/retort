//! Golden corpus (ADR 4): generation, manifest, and verification. Each
//! scenario directory holds input.jsonl, truth.jsonl, expected.jsonl,
//! actions.jsonl and topology.json. The manifest pins SHA-256 hashes of the
//! scenario file and every output.

use crate::model;
use crate::scenario::Scenario;
use crate::score;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

/// Output file name and its manifest key prefix (`<key>_sha256`, `<key>_records`).
pub const OUTPUTS: [(&str, &str); 5] = [
    ("input.jsonl", "input"),
    ("truth.jsonl", "truth"),
    ("expected.jsonl", "expected"),
    ("actions.jsonl", "actions"),
    ("topology.json", "topology"),
];

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn write_lines(path: &Path, lines: &[String]) -> Result<(), String> {
    let mut s = String::new();
    for l in lines {
        s.push_str(l);
        s.push('\n');
    }
    fs::write(path, s).map_err(|e| format!("{}: {e}", path.display()))
}

fn line_count(path: &Path) -> usize {
    fs::read_to_string(path).map(|s| s.lines().count()).unwrap_or(0)
}

/// Simulate `sc` and write the five outputs into `out`. Returns the score.
pub fn gen_to(sc: &Scenario, out: &Path) -> Result<Value, String> {
    let sim = model::simulate(sc)?;
    let expected = score::run_filter(&sim.input)?;
    let s = score::score(&sim.input, &expected, &sim.truth)?;
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    write_lines(&out.join("input.jsonl"), &sim.input)?;
    write_lines(&out.join("truth.jsonl"), &sim.truth)?;
    write_lines(&out.join("expected.jsonl"), &expected)?;
    write_lines(&out.join("actions.jsonl"), &sim.actions)?;
    fs::write(out.join("topology.json"), &sim.topology).map_err(|e| e.to_string())?;
    Ok(s)
}

/// Resolve a scenario argument: a path to a `.toml` file, or a name in `dir`.
pub fn scenario_path(arg: &str, dir: &Path) -> PathBuf {
    if arg.ends_with(".toml") || arg.contains('/') {
        PathBuf::from(arg)
    } else {
        dir.join(format!("{arg}.toml"))
    }
}

/// Regenerate every scenario in `scenarios_dir` into `out` and write the manifest.
pub fn gen_all(
    scenarios_dir: &Path,
    out: &Path,
    seed: Option<u64>,
    duration_s: Option<u64>,
) -> Result<Vec<Value>, String> {
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    for (path, mut sc) in Scenario::load_dir(scenarios_dir)? {
        if let Some(s) = seed {
            sc.seed = s;
        }
        if let Some(d) = duration_s {
            sc.duration_s = d;
        }
        sc.validate()?;
        let dir = out.join(&sc.name);
        let score = gen_to(&sc, &dir)?;
        let mut row = json!({
            "scenario": sc.name,
            "scenario_file": path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
            "scenario_sha256": sha256_hex(&fs::read(&path).map_err(|e| e.to_string())?),
            "seed": sc.seed,
            "duration_s": sc.duration_s,
            "fp_rate": score["fp_rate"],
        });
        for (f, key) in OUTPUTS {
            let p = dir.join(f);
            row[format!("{key}_sha256")] = json!(sha256_hex(&fs::read(&p).map_err(|e| e.to_string())?));
            row[format!("{key}_records")] = json!(line_count(&p));
        }
        rows.push(row);
    }
    fs::write(
        out.join("manifest.json"),
        serde_json::to_string_pretty(&rows).unwrap() + "\n",
    )
    .map_err(|e| e.to_string())?;
    let mut csv = String::from("scenario,seed,duration_s,scenario_sha256,input_sha256,truth_sha256,expected_sha256,actions_sha256,topology_sha256,input_records,expected_records,truth_records,actions_records\n");
    for r in &rows {
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            r["scenario"].as_str().unwrap_or(""),
            r["seed"],
            r["duration_s"],
            r["scenario_sha256"].as_str().unwrap_or(""),
            r["input_sha256"].as_str().unwrap_or(""),
            r["truth_sha256"].as_str().unwrap_or(""),
            r["expected_sha256"].as_str().unwrap_or(""),
            r["actions_sha256"].as_str().unwrap_or(""),
            r["topology_sha256"].as_str().unwrap_or(""),
            r["input_records"],
            r["expected_records"],
            r["truth_records"],
            r["actions_records"],
        ));
    }
    fs::write(out.join("manifest.csv"), csv).map_err(|e| e.to_string())?;
    Ok(rows)
}

/// Regenerate every manifest row from its pinned scenario file and check hashes,
/// record counts and detection expectations.
pub fn verify(out: &Path, scenarios: &Path) -> Result<(), String> {
    let manifest: Vec<Value> = serde_json::from_str(
        &fs::read_to_string(out.join("manifest.json")).map_err(|e| format!("manifest: {e}"))?,
    )
    .map_err(|e| e.to_string())?;
    for row in &manifest {
        let name = row["scenario"].as_str().unwrap_or("").to_string();
        let file = scenarios.join(row["scenario_file"].as_str().unwrap_or(""));
        let file_hash = sha256_hex(&fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?);
        if file_hash != row["scenario_sha256"].as_str().unwrap_or("") {
            return Err(format!("verify {name}: scenario file changed; regenerate the corpus"));
        }
        let mut sc = Scenario::load_file(&file)?;
        sc.seed = row["seed"].as_u64().unwrap_or(sc.seed);
        sc.duration_s = row["duration_s"].as_u64().unwrap_or(sc.duration_s);
        let tmp = std::env::temp_dir().join(format!("plausibility-sim-verify-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let s = gen_to(&sc, &tmp)?;
        for (f, key) in OUTPUTS {
            let p = tmp.join(f);
            let got = sha256_hex(&fs::read(&p).map_err(|e| e.to_string())?);
            let want = row[format!("{key}_sha256")].as_str().unwrap_or("");
            if want.is_empty() || got != want {
                return Err(format!("verify {name}: {f} hash {got} != {want:?}"));
            }
            let records = row[format!("{key}_records")].as_u64();
            if records != Some(line_count(&p) as u64) {
                return Err(format!("verify {name}: {f} record count mismatch"));
            }
        }
        let _ = fs::remove_dir_all(&tmp);
        for d in s["detections"].as_array().into_iter().flatten() {
            if d["path"] == "hot" && d["detected"] != true {
                return Err(format!("verify {name}: hot hazard {} not detected", d["hazard"]));
            }
        }
        if sc.injections.is_empty() && s["fp_rate"].as_f64() != Some(0.0) {
            return Err(format!("verify {name}: fp_rate {} != 0.0 on a clean run", s["fp_rate"]));
        }
    }
    Ok(())
}

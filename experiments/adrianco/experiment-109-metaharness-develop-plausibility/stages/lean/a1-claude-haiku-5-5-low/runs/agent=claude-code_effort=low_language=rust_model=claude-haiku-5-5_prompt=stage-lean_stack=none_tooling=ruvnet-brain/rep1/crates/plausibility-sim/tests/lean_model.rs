//! The Lean model (`spec/lean`, ADR 9) against the Rust reference hot path.
//!
//! * `corpus_matches_lean_model`: the Lean executable reproduces every recorded
//!   `corpus/<scenario>/expected.jsonl` byte for byte, and the in-process Rust reference
//!   reproduces it too.
//! * `random_streams_match_lean_model`: edge-case streams (window boundaries, counter
//!   wraps, NaN/Inf/-0, sequence gaps and duplicates, bursts through every rung, the
//!   cardinality cap, cold-path expiry, table swaps, backwards ticks, skew and lag
//!   extremes) are run through both; every output line must be identical. The
//!   number of streams is `PLAUSIBILITY_LEAN_STREAMS` (default 150) and the seed
//!   `PLAUSIBILITY_LEAN_SEED`.
//!
//! The Lean executable is built with `lake build` in `spec/lean`. If `lake` is not on the
//! PATH the tests say so and pass without comparing anything.

use plausibility_core::{ColdMode, Kind, SeriesConfig, ThresholdTable};
use plausibility_sim::jsonl::{self, InputLine};
use plausibility_sim::rng::Rng;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Build the Lean executable. `None` (with a message) if `lake` is not installed.
fn lean_exe() -> Option<PathBuf> {
    let dir = root().join("spec/lean");
    let built = Command::new("lake").args(["build", "plausibility-lean"]).current_dir(&dir).output();
    match built {
        Ok(out) => {
            assert!(
                out.status.success(),
                "lake build failed:\n{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
        }
        Err(_) => {
            eprintln!("lake not found: skipping the Lean model comparison");
            return None;
        }
    }
    let exe = dir.join(".lake/build/bin/plausibility-lean");
    assert!(exe.exists(), "missing {}", exe.display());
    Some(exe)
}

fn scratch(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn corpus_matches_lean_model() {
    let Some(exe) = lean_exe() else { return };
    let mut checked = 0;
    let mut dirs: Vec<_> = std::fs::read_dir(root().join("corpus")).unwrap().map(|e| e.unwrap().path()).collect();
    dirs.sort();
    for dir in dirs.iter().filter(|d| d.join("expected.jsonl").exists()) {
        let input = dir.join("input.jsonl");
        let expected = std::fs::read_to_string(dir.join("expected.jsonl")).unwrap();
        let out = Command::new(&exe).arg("filter").arg(&input).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let lean = String::from_utf8(out.stdout).unwrap();
        assert!(lean == expected, "Lean output differs from expected.jsonl for {}", dir.display());
        // The Rust reference in-process agrees with the recorded bytes too.
        let lines = jsonl::parse_input(&std::fs::read_to_string(&input).unwrap()).unwrap();
        let rust = jsonl::records_text(&jsonl::run_stream(&lines).unwrap());
        assert!(rust == expected, "Rust output differs from expected.jsonl for {}", dir.display());
        checked += 1;
    }
    assert!(checked >= 11, "expected the eleven corpus scenarios, found {checked}");
}

/// A random table, with the edge values the reference handles.
fn gen_table(rng: &mut Rng) -> ThresholdTable {
    let window_ns = [1_000_000i64, 10_000_000, 100_000_000, 1_000_000_000][rng.below(4) as usize];
    ThresholdTable {
        version: 1 + rng.below(3) as u16,
        window_ns,
        global_budget: [3, 40, 100_000][rng.below(3) as usize],
        sample_keep: rng.below(5) as u32,
        missing_factor: 1 + rng.below(3) as i64,
        infrequent_factor: 1 + rng.below(3) as i64,
        cold_mode: if rng.below(3) == 0 { ColdMode::Required } else { ColdMode::Disabled },
        cold_valid_until_ns: [i64::MIN, 0, 2_000_000_000][rng.below(3) as usize],
        penalties: ThresholdTable::default().penalties,
        default_series: SeriesConfig::default_gauge(),
    }
}

fn gen_series_cfg(rng: &mut Rng) -> SeriesConfig {
    let counter = rng.below(2) == 0;
    SeriesConfig {
        kind: if counter { Kind::Counter } else { Kind::Gauge },
        expected_interval_ns: [100_000_000i64, 1_000_000_000, 3_000_000_000][rng.below(3) as usize],
        min: if counter || rng.below(2) == 0 { 0.0 } else { -1000.0 },
        max: [f64::INFINITY, 1000.0, 1e12][rng.below(3) as usize],
        max_step: if rng.below(2) == 0 { f64::INFINITY } else { 50.0 },
        max_lag_ns: [0i64, 200_000_000, 2_000_000_000][rng.below(3) as usize],
        max_skew_ns: [0i64, 1_000_000_000][rng.below(2) as usize],
        budget: [0u32, 0, 1, 2, 4, 30][rng.below(6) as usize],
    }
}

/// One random edge-case stream: a table, series registrations, then samples, ticks and table
/// swaps in arrival order, ending in a flush.
fn gen_stream(rng: &mut Rng) -> Vec<InputLine> {
    let table = gen_table(rng);
    let max_series = 1 + rng.below(6);
    let mut lines = vec![InputLine::Table { table, max_series }];
    let mut ids: Vec<u64> = Vec::new();
    let mut cfgs: Vec<SeriesConfig> = Vec::new();
    let mut last_value: Vec<f64> = Vec::new();
    let mut seq: Vec<u64> = Vec::new();
    for _ in 0..(1 + rng.below(6)) {
        let id = if rng.below(4) == 0 { rng.next_u64() } else { rng.below(12) + 1 };
        let cfg = gen_series_cfg(rng);
        lines.push(InputLine::Series { id, name: format!("s{id}"), cfg });
        ids.push(id);
        cfgs.push(cfg);
        last_value.push(0.0);
        seq.push(0);
    }
    let steps = 200 + rng.below(1200);
    let mut now: i64 = 1_000_000_000 + rng.below(5_000_000_000) as i64;
    let mut burst = 0u64;
    for _ in 0..steps {
        let op = rng.below(100);
        if op < 80 || ids.is_empty() {
            // a sample; arrivals mostly advance, sometimes go backwards, sometimes burst
            if burst == 0 && rng.below(60) == 0 {
                burst = 20 + rng.below(200);
            }
            let step: i64 = if burst > 0 {
                burst -= 1;
                (rng.below(20_000_000)) as i64
            } else if rng.below(50) == 0 {
                -(rng.below(300_000_000) as i64)
            } else {
                (rng.below(400_000_000)) as i64
            };
            now = now.saturating_add(step);
            let arrival = now;
            let lag: i64 = match rng.below(20) {
                0 => -(rng.below(2_000_000_000) as i64),
                1 => 3_000_000_000 + rng.below(1_000_000_000) as i64,
                2 => i64::MAX / 2,
                _ => rng.below(300_000_000) as i64,
            };
            let event = arrival.saturating_sub(lag);
            let k = rng.below(ids.len() as u64) as usize;
            let (id, cfg) = if rng.below(15) == 0 {
                (rng.below(40) + 100, SeriesConfig::default_gauge()) // may be beyond the cap
            } else {
                (ids[k], cfgs[k])
            };
            let is_registered = ids.get(k) == Some(&id);
            let value = match rng.below(100) {
                0..=2 => f64::NAN,
                3..=4 => f64::INFINITY,
                5..=6 => f64::NEG_INFINITY,
                7 => -0.0,
                8 => 1e12,
                9 => -3.5,
                10..=14 => last_value[k],
                _ => {
                    if cfg.kind == Kind::Counter {
                        if rng.below(12) == 0 {
                            0.0 // a wrap
                        } else {
                            last_value[k] + rng.below(10) as f64
                        }
                    } else {
                        (rng.unit() - 0.5) * 2000.0
                    }
                }
            };
            if is_registered {
                last_value[k] = value;
            }
            let seq_val = match rng.below(10) {
                0 => None,
                1 => Some(seq[k].saturating_sub(rng.below(3))), // gap or duplicate
                2 => Some(u64::MAX - rng.below(4)),
                _ => {
                    seq[k] += 1;
                    Some(seq[k])
                }
            };
            lines.push(InputLine::Sample(plausibility_core::Sample {
                series: id,
                event_ns: event,
                arrival_ns: arrival,
                seq: seq_val,
                value,
            }));
        } else if op < 92 {
            let back = if rng.below(10) == 0 { -(rng.below(3_000_000_000) as i64) } else { rng.below(2_000_000_000) as i64 };
            lines.push(InputLine::Tick(now.saturating_add(back)));
        } else if op < 96 {
            lines.push(InputLine::Table { table: gen_table(rng), max_series: max_series + 1 });
        } else if op < 98 {
            let id = rng.below(12) + 1;
            lines.push(InputLine::Series { id, name: format!("s{id}"), cfg: gen_series_cfg(rng) });
        } else {
            lines.push(InputLine::Flush);
        }
    }
    lines.push(InputLine::Flush);
    lines
}

#[test]
fn random_streams_match_lean_model() {
    let Some(exe) = lean_exe() else { return };
    let streams: u64 = std::env::var("PLAUSIBILITY_LEAN_STREAMS").ok().and_then(|s| s.parse().ok()).unwrap_or(150);
    let seed: u64 = std::env::var("PLAUSIBILITY_LEAN_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(20261216);
    let in_dir = scratch("lean-diff-in");
    let out_dir = scratch("lean-diff-out");
    let mut rng = Rng::new(seed);
    let mut expected: Vec<(String, String)> = Vec::new();
    let mut records = 0usize;
    for n in 0..streams {
        let name = format!("stream-{n:04}.jsonl");
        let text = plausibility_sim::sim::input_text(&gen_stream(&mut rng));
        // Rust judges the stream as parsed from the same text the Lean model reads.
        let lines = jsonl::parse_input(&text).unwrap();
        let rust = jsonl::records_text(&jsonl::run_stream(&lines).unwrap());
        records += rust.lines().count();
        std::fs::write(in_dir.join(&name), &text).unwrap();
        expected.push((name, rust));
    }
    let status = Command::new(&exe).arg("filter-many").arg(&in_dir).arg(&out_dir).status().unwrap();
    assert!(status.success(), "filter-many failed");
    for (name, rust) in &expected {
        let lean = std::fs::read_to_string(out_dir.join(name)).unwrap();
        if lean != *rust {
            let (l, r) = (lean.lines().collect::<Vec<_>>(), rust.lines().collect::<Vec<_>>());
            let first = l.iter().zip(r.iter()).position(|(a, b)| a != b);
            panic!(
                "{name}: Lean and Rust differ (lines lean {}, rust {}), first difference at line {:?}:\n lean {:?}\n rust {:?}",
                l.len(),
                r.len(),
                first.map(|i| i + 1),
                first.map(|i| l[i]),
                first.map(|i| r[i])
            );
        }
    }
    eprintln!("compared {streams} random streams, {records} records, seed {seed}");
}

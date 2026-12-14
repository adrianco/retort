//! Scenario files (SPEC.md §10): TOML naming the seed, duration, load and
//! injections, plus optional threshold-table and per-series overrides.
//!
//! The model system itself is fixed (`model::model_system`); scenarios select
//! signals by name. The threshold table is built from the table defaults, the
//! scenario's `[table]` overrides, and per-series entries derived from the
//! model system (correct `expected_interval_ns`, `monotonic` for counters) so
//! the hot path's rate/staleness/monotonic checks see realistic configuration.

use crate::inject::{CorruptKind, Hazard, Injection};
use crate::model::{model_system, LoadProfile, SignalSpec};
use plausibility_core::ThresholdTable;
use plausibility_util::toml::{parse, TomlValue};

#[derive(Debug)]
pub struct ScenarioError {
    pub msg: String,
}

impl std::fmt::Display for ScenarioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "scenario error: {}", self.msg)
    }
}
impl std::error::Error for ScenarioError {}

/// A parsed scenario: everything the engine and scorer need.
#[derive(Debug, Clone)]
pub struct Scenario {
    pub name: String,
    pub seed: u64,
    pub duration_ns: i64,
    pub tick_every_ns: i64,
    pub load: LoadProfile,
    /// The threshold table in force (already includes model-system entries).
    pub table: ThresholdTable,
    pub injections: Vec<Injection>,
    pub signals: Vec<SignalSpec>,
}

impl Scenario {
    pub fn signal(&self, id: u64) -> Option<&SignalSpec> {
        self.signals.iter().find(|s| s.id == id)
    }
    pub fn signal_by_name(&self, name: &str) -> Option<&SignalSpec> {
        self.signals.iter().find(|s| s.name == name)
    }
}

fn err<T>(msg: impl Into<String>) -> Result<T, ScenarioError> {
    Err(ScenarioError { msg: msg.into() })
}

fn want_i64(v: Option<&TomlValue>, what: &str) -> Result<i64, ScenarioError> {
    v.and_then(|x| x.as_i64()).ok_or_else(|| ScenarioError {
        msg: format!("missing or non-integer field `{what}`"),
    })
}

/// Parse a scenario from TOML text.
pub fn parse_scenario(text: &str) -> Result<Scenario, ScenarioError> {
    let root = parse(text).map_err(|e| ScenarioError {
        msg: format!("toml: {} (line {})", e.msg, e.line),
    })?;

    // ---- meta ----
    let meta = root.get("meta");
    let name = meta
        .and_then(|m| m.get("name"))
        .and_then(|n| n.as_str())
        .unwrap_or("scenario")
        .to_string();
    let seed = match meta.and_then(|m| m.get("seed")) {
        Some(v) => v.as_i64().ok_or_else(|| ScenarioError {
            msg: "meta.seed must be an integer".into(),
        })? as u64,
        None => 0,
    };
    let duration_ns = want_i64(meta.and_then(|m| m.get("duration_ns")), "meta.duration_ns")?;
    if duration_ns <= 0 {
        return err("meta.duration_ns must be positive");
    }

    // ---- load profile ----
    let mut load = LoadProfile::default();
    if let Some(l) = root.get("load") {
        if let Some(v) = l.get("period_ns").and_then(|x| x.as_i64()) {
            load.period_ns = v;
        }
        if let Some(v) = l.get("min_scaled").and_then(|x| x.as_i64()) {
            load.min_scaled = v;
        }
        if let Some(v) = l.get("max_scaled").and_then(|x| x.as_i64()) {
            load.max_scaled = v;
        }
        if let Some(v) = l.get("scale").and_then(|x| x.as_i64()) {
            load.scale = v.max(1);
        }
    }

    // ---- tick cadence ----
    let window_ns = root
        .get("table")
        .and_then(|t| t.get("window_ns"))
        .and_then(|x| x.as_i64())
        .unwrap_or(plausibility_core::DEFAULT_WINDOW_NS as i64);
    let tick_every_ns = meta
        .and_then(|m| m.get("tick_every_ns"))
        .and_then(|x| x.as_i64())
        .unwrap_or(window_ns);
    if tick_every_ns <= 0 {
        return err("tick_every_ns must be positive");
    }

    // ---- threshold table ----
    let mut table = ThresholdTable::default();
    if let Some(t) = root.get("table") {
        if let Some(v) = t.get("version").and_then(|x| x.as_i64()) {
            table.version = v as u16;
        }
        if let Some(v) = t.get("window_ns").and_then(|x| x.as_i64()) {
            table.window_ns = v as u64;
        }
        if let Some(v) = t.get("budget").and_then(|x| x.as_i64()) {
            table.budget = v as u32;
        }
        if let Some(v) = t.get("global_budget").and_then(|x| x.as_i64()) {
            table.global_budget = v as u32;
        }
        if let Some(v) = t.get("sample_keep").and_then(|x| x.as_i64()) {
            table.sample_keep = v as u32;
        }
        if let Some(v) = t.get("missing_factor").and_then(|x| x.as_i64()) {
            table.missing_factor = v as u32;
        }
        if let Some(v) = t.get("infrequent_factor").and_then(|x| x.as_i64()) {
            table.infrequent_factor = v as u32;
        }
        if let Some(v) = t
            .get("default_expected_interval_ns")
            .and_then(|x| x.as_i64())
        {
            table.default_expected_interval_ns = v as u64;
        }
        if let Some(v) = t.get("cold_valid").and_then(|x| x.as_bool()) {
            table.cold_valid = v;
        }
    }

    let signals = model_system();

    // Per-series entries for every model signal (correct interval + monotonic).
    for spec in &signals {
        let mut entry = plausibility_core::SeriesEntry::default();
        entry.expected_interval_ns = Some(spec.expected_interval_ns);
        if spec.is_counter() {
            entry.monotonic = Some(true);
        }
        table.series.insert(spec.id, entry);
    }

    // [[series]] overrides, matched by name.
    if let Some(arr) = root.get("series").map(|s| s.as_table_array()) {
        for row in arr {
            let sname = row
                .get("name")
                .and_then(|x| x.as_str())
                .ok_or_else(|| ScenarioError {
                    msg: "[[series]] row missing `name`".into(),
                })?;
            let spec = signals
                .iter()
                .find(|s| s.name == sname)
                .ok_or_else(|| ScenarioError {
                    msg: format!("unknown signal `{sname}` in [[series]]"),
                })?;
            let entry = table.series.get_mut(&spec.id).unwrap();
            if let Some(v) = row.get("expected_interval_ns").and_then(|x| x.as_i64()) {
                entry.expected_interval_ns = Some(v as u64);
            }
            if let Some(v) = row.get("min").and_then(|x| x.as_f64()) {
                entry.min = Some(v);
            }
            if let Some(v) = row.get("max").and_then(|x| x.as_f64()) {
                entry.max = Some(v);
            }
            if let Some(v) = row.get("monotonic").and_then(|x| x.as_bool()) {
                entry.monotonic = Some(v);
            }
            if let Some(v) = row.get("sign").and_then(|x| x.as_i64()) {
                entry.sign = Some(v as i8);
            }
            if let Some(v) = row.get("max_step").and_then(|x| x.as_f64()) {
                entry.max_step = Some(v);
            }
            if let Some(v) = row.get("lag_budget_ns").and_then(|x| x.as_i64()) {
                entry.lag_budget_ns = Some(v as u64);
            }
        }
    }

    // ---- injections ----
    let mut injections = Vec::new();
    if let Some(arr) = root.get("injection").map(|s| s.as_table_array()) {
        for row in arr {
            let hname =
                row.get("hazard")
                    .and_then(|x| x.as_str())
                    .ok_or_else(|| ScenarioError {
                        msg: "[[injection]] row missing `hazard`".into(),
                    })?;
            let hazard = Hazard::parse(hname).ok_or_else(|| ScenarioError {
                msg: format!("unknown hazard `{hname}`"),
            })?;
            let sig_arr = row
                .get("signals")
                .and_then(|x| x.as_array())
                .ok_or_else(|| ScenarioError {
                    msg: "[[injection]] row missing `signals` array".into(),
                })?;
            let mut ids = Vec::new();
            for sv in sig_arr {
                let sname = sv.as_str().ok_or_else(|| ScenarioError {
                    msg: "signal selector must be a string".into(),
                })?;
                let spec =
                    signals
                        .iter()
                        .find(|s| s.name == sname)
                        .ok_or_else(|| ScenarioError {
                            msg: format!("unknown signal `{sname}`"),
                        })?;
                ids.push(spec.id);
            }
            let start_ns = want_i64(row.get("start_ns"), "injection.start_ns")?;
            let end_ns = want_i64(row.get("end_ns"), "injection.end_ns")?;
            if end_ns <= start_ns {
                return err("injection.end_ns must be > start_ns");
            }
            let mut inj = Injection::new(hazard, ids, start_ns, end_ns);
            inj.derived = row
                .get("derived")
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
            inj.burst_factor = row
                .get("burst_factor")
                .and_then(|x| x.as_i64())
                .unwrap_or(1)
                .max(1) as u64;
            inj.thin_factor = row
                .get("thin_factor")
                .and_then(|x| x.as_i64())
                .unwrap_or(1)
                .max(1) as u64;
            inj.delay_factor = row
                .get("delay_factor")
                .and_then(|x| x.as_i64())
                .unwrap_or(0)
                .max(0) as u64;
            inj.time_gap_factor = row
                .get("time_gap_factor")
                .and_then(|x| x.as_i64())
                .unwrap_or(0)
                .max(0) as u64;
            inj.drift_per_ns = row
                .get("drift_per_ns")
                .and_then(|x| x.as_f64())
                .unwrap_or(0.0);
            if let Some(c) = row.get("corrupt").and_then(|x| x.as_str()) {
                inj.corrupt = CorruptKind::parse(c).ok_or_else(|| ScenarioError {
                    msg: format!("unknown corrupt kind `{c}`"),
                })?;
            }
            inj.reset_to = row.get("reset_to").and_then(|x| x.as_f64()).unwrap_or(0.0);
            inj.zero_value = row
                .get("zero_value")
                .and_then(|x| x.as_f64())
                .unwrap_or(0.0);
            injections.push(inj);
        }
    }

    Ok(Scenario {
        name,
        seed,
        duration_ns,
        tick_every_ns,
        load,
        table,
        injections,
        signals,
    })
}

/// Parse a scenario from a file's contents (same as [`parse_scenario`]).
pub fn load_scenario(text: &str) -> Result<Scenario, ScenarioError> {
    parse_scenario(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL: &str = r#"
[meta]
name = "test"
seed = 7
duration_ns = 10000000000
tick_every_ns = 100000000

[[injection]]
hazard = "missing"
signals = ["api.latency.zone-a"]
start_ns = 1000000000
end_ns = 5000000000
"#;

    #[test]
    fn parses_minimal() {
        let s = parse_scenario(MINIMAL).unwrap();
        assert_eq!(s.name, "test");
        assert_eq!(s.seed, 7);
        assert_eq!(s.duration_ns, 10_000_000_000);
        assert_eq!(s.tick_every_ns, 100_000_000);
        assert_eq!(s.injections.len(), 1);
        assert_eq!(s.injections[0].hazard, Hazard::Missing);
        assert!(!s.injections[0].derived);
    }

    #[test]
    fn resolves_signal_names() {
        let s = parse_scenario(MINIMAL).unwrap();
        let id = s.injections[0].signals[0];
        assert_eq!(s.signal(id).unwrap().name, "api.latency.zone-a");
    }

    #[test]
    fn table_has_model_entries() {
        let s = parse_scenario(MINIMAL).unwrap();
        // every model signal has an entry with the right expected interval
        for spec in &s.signals {
            let e = s.table.entry(spec.id).unwrap();
            assert_eq!(e.expected_interval_ns, Some(spec.expected_interval_ns));
        }
        // counters are monotonic
        let req = s.signal_by_name("api.requests.zone-a").unwrap();
        assert_eq!(s.table.entry(req.id).unwrap().monotonic, Some(true));
    }

    #[test]
    fn unknown_signal_errors() {
        let bad = r#"
[meta]
seed = 1
duration_ns = 1000
[[injection]]
hazard = "missing"
signals = ["nope.nope"]
start_ns = 0
end_ns = 1
"#;
        assert!(parse_scenario(bad).is_err());
    }

    #[test]
    fn unknown_hazard_errors() {
        let bad = r#"
[meta]
seed = 1
duration_ns = 1000
[[injection]]
hazard = "teleportation"
signals = ["customer.load"]
start_ns = 0
end_ns = 1
"#;
        assert!(parse_scenario(bad).is_err());
    }

    #[test]
    fn table_overrides_apply() {
        let with_table = r#"
[meta]
seed = 1
duration_ns = 1000
[table]
budget = 42
window_ns = 500000000
[[injection]]
hazard = "drift"
signals = ["customer.load"]
start_ns = 0
end_ns = 1
drift_per_ns = 0.001
"#;
        let s = parse_scenario(with_table).unwrap();
        assert_eq!(s.table.budget, 42);
        assert_eq!(s.table.window_ns, 500_000_000);
        assert!((s.injections[0].drift_per_ns - 0.001).abs() < 1e-12);
    }

    #[test]
    fn series_override_applies() {
        let with_series = r#"
[meta]
seed = 1
duration_ns = 1000
[[series]]
name = "api.latency.zone-a"
min = 0.0
max = 100.0
[[injection]]
hazard = "drift"
signals = ["customer.load"]
start_ns = 0
end_ns = 1
"#;
        let s = parse_scenario(with_series).unwrap();
        let lat = s.signal_by_name("api.latency.zone-a").unwrap();
        let e = s.table.entry(lat.id).unwrap();
        assert_eq!(e.min, Some(0.0));
        assert_eq!(e.max, Some(100.0));
    }
}

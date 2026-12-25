//! Hazard catalogue (ADR 12, SPEC section 7). Each hazard has a flag bit, the
//! path that detects it, and an injector effect configured from scenario
//! parameters. Scenario files name hazards; this module is the only place
//! that knows what each one does to the stream.

use toml::{Table, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hazard {
    pub name: &'static str,
    /// Flag bit number (ADR 0002).
    pub flag: u16,
    /// "hot" when the hot path can flag it, "cold" otherwise.
    pub path: &'static str,
}

pub static HAZARDS: [Hazard; 10] = [
    Hazard { name: "missing", flag: 0, path: "hot" },
    Hazard { name: "zeroed", flag: 1, path: "cold" },
    Hazard { name: "overflow", flag: 2, path: "hot" },
    Hazard { name: "corrupt", flag: 3, path: "hot" },
    Hazard { name: "out_of_order", flag: 4, path: "hot" },
    Hazard { name: "too_rapid", flag: 5, path: "hot" },
    Hazard { name: "infrequent", flag: 6, path: "hot" },
    Hazard { name: "delayed", flag: 7, path: "hot" },
    Hazard { name: "coordination", flag: 8, path: "cold" },
    Hazard { name: "degradation", flag: 9, path: "cold" },
];

pub fn lookup(name: &str) -> Option<&'static Hazard> {
    HAZARDS.iter().find(|h| h.name == name)
}

/// What an injection does to the samples of its series while it is active.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// No record is emitted for the series (the observer lost the samples).
    Suppress,
    /// Only every `interval_s`-th second (counted from the injection start) is emitted.
    Infrequent { interval_s: i64 },
    /// `count` samples arrive in one burst (20 ms apart) instead of one sample.
    Burst { count: i64 },
    /// Observed value is `values[min(elapsed, len-1)]`, replacing the model value.
    Values(Vec<f64>),
    /// One extra sample with an event time one second before the injection start arrives late.
    LateSample,
    /// Observability lag = `from_ms + ramp_ms_per_s * elapsed_s`, replacing the path lag.
    LagRamp { from_ms: i64, ramp_ms_per_s: i64 },
    /// Samples carry this schema version.
    Version(u32),
}

/// Parse and validate the parameters of one injection.
pub fn effect_for(name: &str, p: &Table) -> Result<Effect, String> {
    let allowed: &[&str] = match name {
        "missing" | "out_of_order" => &[],
        "zeroed" | "overflow" | "corrupt" => &["values"],
        "too_rapid" => &["count"],
        "infrequent" => &["interval_s"],
        "delayed" | "degradation" => &["from_ms", "ramp_ms_per_s"],
        "coordination" => &["to_version"],
        _ => return Err(format!("unknown hazard {name:?}")),
    };
    if let Some(k) = p.keys().find(|k| !allowed.contains(&k.as_str())) {
        return Err(format!("hazard {name}: unknown param {k:?}"));
    }
    Ok(match name {
        "missing" => Effect::Suppress,
        "out_of_order" => Effect::LateSample,
        "zeroed" => Effect::Values(values(p)?.unwrap_or_else(|| vec![0.0])),
        "overflow" | "corrupt" => Effect::Values(
            values(p)?.ok_or_else(|| format!("hazard {name}: param \"values\" is required"))?,
        ),
        "too_rapid" => {
            let count = int(p, "count", 50)?;
            if !(1..=800).contains(&count) {
                return Err("too_rapid: count must be in 1..=800".into());
            }
            Effect::Burst { count }
        }
        "infrequent" => {
            let interval_s = int(p, "interval_s", 10)?;
            if interval_s < 1 {
                return Err("infrequent: interval_s must be >= 1".into());
            }
            Effect::Infrequent { interval_s }
        }
        "delayed" => Effect::LagRamp {
            from_ms: nonneg(p, "from_ms", 20)?,
            ramp_ms_per_s: nonneg(p, "ramp_ms_per_s", 49)?,
        },
        "degradation" => Effect::LagRamp {
            from_ms: nonneg(p, "from_ms", 45)?,
            ramp_ms_per_s: nonneg(p, "ramp_ms_per_s", 2)?,
        },
        "coordination" => {
            let v = int(p, "to_version", 2)?;
            if !(2..=i64::from(u32::MAX)).contains(&v) {
                return Err("coordination: to_version must be >= 2".into());
            }
            Effect::Version(v as u32)
        }
        _ => unreachable!("checked above"),
    })
}

fn int(p: &Table, key: &str, default: i64) -> Result<i64, String> {
    match p.get(key) {
        None => Ok(default),
        Some(v) => v
            .as_integer()
            .ok_or_else(|| format!("param {key:?} must be an integer")),
    }
}

fn nonneg(p: &Table, key: &str, default: i64) -> Result<i64, String> {
    let v = int(p, key, default)?;
    if v < 0 {
        return Err(format!("param {key:?} must be >= 0"));
    }
    Ok(v)
}

fn values(p: &Table) -> Result<Option<Vec<f64>>, String> {
    match p.get("values") {
        None => Ok(None),
        Some(Value::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for v in items {
                let f = v
                    .as_float()
                    .or_else(|| v.as_integer().map(|i| i as f64))
                    .ok_or_else(|| "param \"values\" must be numbers".to_string())?;
                out.push(f);
            }
            if out.is_empty() {
                return Err("param \"values\" must not be empty".into());
            }
            Ok(Some(out))
        }
        Some(_) => Err("param \"values\" must be an array".into()),
    }
}

/// Ground-truth record for one injection (ADR 12), as written to truth.jsonl.
pub fn truth_json(hazard: &Hazard, series_id: u64, start_ns: i64, end_ns: i64) -> String {
    serde_json::to_string(&serde_json::json!({
        "hazard": hazard.name,
        "flag": hazard.flag,
        "series": series_id.to_string(),
        "start_ns": start_ns,
        "end_ns": end_ns,
        "path": hazard.path,
        "derived": false,
    }))
    .unwrap()
}

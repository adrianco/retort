//! Threshold table serialisation (SPEC.md §9.3, §7.1).
//!
//! `table.json` is the table in force for a corpus directory. Every
//! implementation must load it identically:
//!
//! - u64/i64 fields are JSON integers (the generator writes them as numbers;
//!   they are far below 2^53 in practice, but readers also accept decimal
//!   strings for the u64 fields so a Go/Lean reader that stringifies big
//!   integers still loads the file).
//! - f64 fields (`min`, `max`, `max_step`) are JSON numbers or the special
//!   strings `"NaN"` / `"+Inf"` / `"-Inf"`; `null` means `None`.
//! - `series` keys are decimal strings (series ids are u64).
//! - The corpus is closed: unknown fields are rejected by the strict reader.

use plausibility_core::{SeriesEntry, ThresholdTable, NO_TIME};
use plausibility_sim::output::value_json;
use plausibility_util::json::Json;

/// Serialise a table per §7.1 / §9.3 (canonical JSON).
pub fn table_to_json(t: &ThresholdTable) -> Json {
    let mut series: Vec<(String, Json)> = Vec::with_capacity(t.series.len());
    for (id, e) in t.series.iter() {
        series.push((id.to_string(), entry_to_json(e)));
    }
    Json::Object(vec![
        ("version".to_string(), Json::U64(t.version as u64)),
        ("window_ns".to_string(), Json::U64(t.window_ns)),
        ("budget".to_string(), Json::U64(t.budget as u64)),
        (
            "global_budget".to_string(),
            Json::U64(t.global_budget as u64),
        ),
        ("sample_keep".to_string(), Json::U64(t.sample_keep as u64)),
        (
            "missing_factor".to_string(),
            Json::U64(t.missing_factor as u64),
        ),
        (
            "infrequent_factor".to_string(),
            Json::U64(t.infrequent_factor as u64),
        ),
        ("cold_valid".to_string(), Json::Bool(t.cold_valid)),
        (
            "default_expected_interval_ns".to_string(),
            Json::U64(t.default_expected_interval_ns),
        ),
        ("series".to_string(), Json::Object(series)),
    ])
}

fn entry_to_json(e: &SeriesEntry) -> Json {
    Json::Object(vec![
        (
            "expected_interval_ns".to_string(),
            opt_u64(e.expected_interval_ns),
        ),
        ("min".to_string(), opt_f64(e.min)),
        ("max".to_string(), opt_f64(e.max)),
        (
            "monotonic".to_string(),
            match e.monotonic {
                Some(b) => Json::Bool(b),
                None => Json::Null,
            },
        ),
        (
            "sign".to_string(),
            match e.sign {
                Some(s) => Json::I64(s as i64),
                None => Json::Null,
            },
        ),
        ("max_step".to_string(), opt_f64(e.max_step)),
        ("lag_budget_ns".to_string(), opt_u64(e.lag_budget_ns)),
        ("cold_flags".to_string(), Json::U64(e.cold_flags as u64)),
        (
            "cold_valid_until_ns".to_string(),
            Json::I64(e.cold_valid_until_ns),
        ),
    ])
}

fn opt_u64(v: Option<u64>) -> Json {
    match v {
        Some(x) => Json::U64(x),
        None => Json::Null,
    }
}

fn opt_f64(v: Option<f64>) -> Json {
    match v {
        Some(x) => value_json(x),
        None => Json::Null,
    }
}

/// Strict reader: reconstruct a [`ThresholdTable`] from parsed JSON.
///
/// Rejects unknown fields (closed corpus) and malformed values. Series keys
/// must be decimal strings that fit a u64.
pub fn table_from_json(v: &Json) -> Result<ThresholdTable, String> {
    let obj = match v {
        Json::Object(kv) => kv,
        _ => return Err("table: expected a JSON object".into()),
    };
    let mut t = ThresholdTable::default();

    for (k, val) in obj {
        match k.as_str() {
            "version" => {
                t.version = read_u64(k, val)? as u16;
            }
            "window_ns" => {
                t.window_ns = read_u64(k, val)?;
            }
            "budget" => {
                t.budget = read_u64(k, val)? as u32;
            }
            "global_budget" => {
                t.global_budget = read_u64(k, val)? as u32;
            }
            "sample_keep" => {
                t.sample_keep = read_u64(k, val)? as u32;
            }
            "missing_factor" => {
                t.missing_factor = read_u64(k, val)? as u32;
            }
            "infrequent_factor" => {
                t.infrequent_factor = read_u64(k, val)? as u32;
            }
            "cold_valid" => {
                t.cold_valid = match val.as_bool() {
                    Some(b) => b,
                    None => return Err("table: cold_valid must be a boolean".into()),
                };
            }
            "default_expected_interval_ns" => {
                t.default_expected_interval_ns = read_u64(k, val)?;
            }
            "series" => {
                let entries = match val {
                    Json::Object(kv) => kv,
                    _ => return Err("table: series must be a JSON object".into()),
                };
                for (sk, sv) in entries {
                    let id: u64 = sk
                        .parse()
                        .map_err(|_| format!("table: series key `{sk}` is not a decimal string"))?;
                    if t.series.contains_key(&id) {
                        return Err(format!("table: duplicate series id {id}"));
                    }
                    t.series.insert(id, entry_from_json(sk, sv)?);
                }
            }
            other => return Err(format!("table: unknown field `{other}`")),
        }
    }
    Ok(t)
}

fn entry_from_json(key: &str, v: &Json) -> Result<SeriesEntry, String> {
    let obj = match v {
        Json::Object(kv) => kv,
        _ => return Err(format!("table: series `{key}` entry must be a JSON object")),
    };
    let mut e = SeriesEntry::default();
    for (k, val) in obj {
        match k.as_str() {
            "expected_interval_ns" => e.expected_interval_ns = read_opt_u64(k, val)?,
            "min" => e.min = read_opt_f64(k, val)?,
            "max" => e.max = read_opt_f64(k, val)?,
            "monotonic" => {
                e.monotonic = match val {
                    Json::Null => None,
                    _ => Some(
                        val.as_bool()
                            .ok_or_else(|| format!("table: {k} must be a boolean or null"))?,
                    ),
                }
            }
            "sign" => {
                e.sign = match val {
                    Json::Null => None,
                    _ => {
                        let n = read_i64(k, val)?;
                        if !(-128..=127).contains(&n) {
                            return Err(format!("table: {k} out of i8 range"));
                        }
                        Some(n as i8)
                    }
                }
            }
            "max_step" => e.max_step = read_opt_f64(k, val)?,
            "lag_budget_ns" => e.lag_budget_ns = read_opt_u64(k, val)?,
            "cold_flags" => e.cold_flags = read_u64(k, val)? as u16,
            "cold_valid_until_ns" => e.cold_valid_until_ns = read_i64(k, val)?,
            other => return Err(format!("table: unknown series field `{other}`")),
        }
    }
    if e.cold_valid_until_ns == NO_TIME && e.cold_flags != 0 {
        // Not an error (the hot path treats NO_TIME as "never valid"), but the
        // combination is worth rejecting: it can never take effect.
        return Err(format!(
            "table: series `{key}` has cold_flags but cold_valid_until_ns = NO_TIME"
        ));
    }
    Ok(e)
}

fn read_u64(key: &str, v: &Json) -> Result<u64, String> {
    v.as_u64()
        .ok_or_else(|| format!("table: `{key}` must be a JSON integer"))
}

fn read_i64(key: &str, v: &Json) -> Result<i64, String> {
    v.as_i64()
        .ok_or_else(|| format!("table: `{key}` must be a JSON integer"))
}

fn read_opt_u64(key: &str, v: &Json) -> Result<Option<u64>, String> {
    match v {
        Json::Null => Ok(None),
        _ => Ok(Some(read_u64(key, v)?)),
    }
}

fn read_opt_f64(key: &str, v: &Json) -> Result<Option<f64>, String> {
    match v {
        Json::Null => Ok(None),
        _ => Ok(Some(v.as_f64().ok_or_else(|| {
            format!("table: `{key}` must be a number, special string or null")
        })?)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_default_table() {
        let t = ThresholdTable::default();
        let j = table_to_json(&t);
        let text = j.to_string_canonical();
        let parsed = plausibility_util::json::parse(&text).unwrap();
        let back = table_from_json(&parsed).unwrap();
        assert_eq!(back.version, t.version);
        assert_eq!(back.window_ns, t.window_ns);
        assert_eq!(back.budget, t.budget);
        assert_eq!(back.series.len(), 0);
    }

    #[test]
    fn roundtrip_full_table() {
        let mut t = ThresholdTable::new(7);
        t.cold_valid = true;
        t.series.insert(
            42,
            SeriesEntry {
                expected_interval_ns: Some(100_000_000),
                min: Some(0.0),
                max: Some(f64::INFINITY),
                monotonic: Some(true),
                sign: Some(1),
                max_step: Some(12.5),
                lag_budget_ns: Some(300_000_000),
                cold_flags: 1 << 1,
                cold_valid_until_ns: 1_234_567_890,
            },
        );
        t.series.insert(9, SeriesEntry::default());
        let j = table_to_json(&t);
        let text = j.to_string_canonical();
        let parsed = plausibility_util::json::parse(&text).unwrap();
        let back = table_from_json(&parsed).unwrap();
        assert_eq!(back.version, 7);
        assert!(back.cold_valid);
        let e = back.entry(42).unwrap();
        assert_eq!(e.expected_interval_ns, Some(100_000_000));
        assert_eq!(e.min, Some(0.0));
        assert_eq!(e.max, Some(f64::INFINITY));
        assert_eq!(e.monotonic, Some(true));
        assert_eq!(e.sign, Some(1));
        assert_eq!(e.max_step, Some(12.5));
        assert_eq!(e.lag_budget_ns, Some(300_000_000));
        assert_eq!(e.cold_flags, 1 << 1);
        assert_eq!(e.cold_valid_until_ns, 1_234_567_890);
        // Re-serialising the loaded table is byte-identical (canonical form).
        assert_eq!(table_to_json(&back).to_string_canonical(), text);
    }

    #[test]
    fn rejects_unknown_fields() {
        let mut t = ThresholdTable::default();
        let mut j = table_to_json(&t);
        j.set("surprise".into(), Json::Bool(true));
        let err = table_from_json(&j).unwrap_err();
        assert!(err.contains("unknown field"), "{err}");
    }

    #[test]
    fn rejects_flags_without_validity() {
        let mut t = ThresholdTable::default();
        t.series.insert(
            1,
            SeriesEntry {
                cold_flags: 1,
                cold_valid_until_ns: NO_TIME,
                ..Default::default()
            },
        );
        let j = table_to_json(&t);
        let err = table_from_json(&j).unwrap_err();
        assert!(err.contains("NO_TIME"), "{err}");
    }

    #[test]
    fn nan_min_roundtrips_as_special_string() {
        let mut t = ThresholdTable::default();
        t.series.insert(
            1,
            SeriesEntry {
                min: Some(f64::NAN),
                ..Default::default()
            },
        );
        let text = table_to_json(&t).to_string_canonical();
        assert!(text.contains("\"NaN\""), "{text}");
        let parsed = plausibility_util::json::parse(&text).unwrap();
        let back = table_from_json(&parsed).unwrap();
        assert!(back.entry(1).unwrap().min.unwrap().is_nan());
    }
}

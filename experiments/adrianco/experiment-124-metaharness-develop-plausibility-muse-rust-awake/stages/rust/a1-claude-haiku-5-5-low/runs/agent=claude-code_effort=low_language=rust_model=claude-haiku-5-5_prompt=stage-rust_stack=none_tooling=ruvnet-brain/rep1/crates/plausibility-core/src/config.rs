//! Threshold Config. All JSON fields optional; defaults below.
//! min_value: -inf, max_value: +inf (JSON null = unbounded), is_counter: false,
//! max_step: +inf (null = +inf), expected_interval_ns: 1_000_000_000,
//! infrequent_factor: 3, lag_min_ms: 200, lag_tolerance_ms: 100, lag_ewma_shift: 3,
//! window_ns: 1_000_000_000, budget: 10, global_budget: 10_000, sample_keep: 4,
//! staleness_factor: 3, cold_flags: 0, cold_valid_until_ns: 0 (no expiry).

use crate::json::{format_f64_json, Json};

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub min_value: f64,
    pub max_value: f64,
    pub is_counter: bool,
    pub max_step: f64,
    pub expected_interval_ns: i64,
    pub infrequent_factor: u32,
    pub lag_min_ms: u32,
    pub lag_tolerance_ms: u32,
    pub lag_ewma_shift: u32,
    pub window_ns: i64,
    pub budget: u32,
    pub global_budget: u32,
    pub sample_keep: u32,
    pub staleness_factor: u32,
    pub cold_flags: u16,
    pub cold_valid_until_ns: i64,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            min_value: f64::NEG_INFINITY,
            max_value: f64::INFINITY,
            is_counter: false,
            max_step: f64::INFINITY,
            expected_interval_ns: 1_000_000_000,
            infrequent_factor: 3,
            lag_min_ms: 200,
            lag_tolerance_ms: 100,
            lag_ewma_shift: 3,
            window_ns: 1_000_000_000,
            budget: 10,
            global_budget: 10_000,
            sample_keep: 4,
            staleness_factor: 3,
            cold_flags: 0,
            cold_valid_until_ns: 0,
        }
    }
}
impl Config {
    pub fn from_json(j: &Json) -> Result<Self, String> {
        let mut c = Config::default();
        let obj = match j {
            Json::Obj(_) => j,
            _ => return Err("config must be an object".into()),
        };
        // f64 unbounded fields: null => keep default (unbounded), number => value
        if let Some(v) = obj.get("min_value") {
            if !matches!(v, Json::Null) {
                c.min_value = v.as_f64().ok_or("min_value must be a number or null")?;
            }
        }
        if let Some(v) = obj.get("max_value") {
            if !matches!(v, Json::Null) {
                c.max_value = v.as_f64().ok_or("max_value must be a number or null")?;
            }
        }
        if let Some(v) = obj.get("max_step") {
            if !matches!(v, Json::Null) {
                c.max_step = v.as_f64().ok_or("max_step must be a number or null")?;
            }
        }
        if let Some(v) = obj.get("is_counter") {
            c.is_counter = v.as_bool().ok_or("is_counter must be a bool")?;
        }
        if let Some(v) = obj.get("expected_interval_ns") {
            c.expected_interval_ns = v
                .as_i64()
                .ok_or("expected_interval_ns must be an integer")?;
        }
        if let Some(v) = obj.get("infrequent_factor") {
            c.infrequent_factor = v.as_u32().ok_or("infrequent_factor must be a u32")?;
        }
        if let Some(v) = obj.get("lag_min_ms") {
            c.lag_min_ms = v.as_u32().ok_or("lag_min_ms must be a u32")?;
        }
        if let Some(v) = obj.get("lag_tolerance_ms") {
            c.lag_tolerance_ms = v.as_u32().ok_or("lag_tolerance_ms must be a u32")?;
        }
        if let Some(v) = obj.get("lag_ewma_shift") {
            c.lag_ewma_shift = v.as_u32().ok_or("lag_ewma_shift must be a u32")?;
        }
        if let Some(v) = obj.get("window_ns") {
            c.window_ns = v.as_i64().ok_or("window_ns must be an integer")?;
        }
        if let Some(v) = obj.get("budget") {
            c.budget = v.as_u32().ok_or("budget must be a u32")?;
        }
        if let Some(v) = obj.get("global_budget") {
            c.global_budget = v.as_u32().ok_or("global_budget must be a u32")?;
        }
        if let Some(v) = obj.get("sample_keep") {
            c.sample_keep = v.as_u32().ok_or("sample_keep must be a u32")?;
        }
        if let Some(v) = obj.get("staleness_factor") {
            c.staleness_factor = v.as_u32().ok_or("staleness_factor must be a u32")?;
        }
        if let Some(v) = obj.get("cold_flags") {
            c.cold_flags = v.as_u16().ok_or("cold_flags must be a u16")?;
        }
        if let Some(v) = obj.get("cold_valid_until_ns") {
            c.cold_valid_until_ns = v.as_i64().ok_or("cold_valid_until_ns must be an integer")?;
        }
        Ok(c)
    }
    pub fn to_json(&self) -> String {
        // Unbounded (infinite) f64 fields are emitted as null.
        let bound = |v: f64| {
            if v.is_finite() {
                format_f64_json(v)
            } else {
                "null".to_string()
            }
        };
        format!("{{\"min_value\":{},\"max_value\":{},\"is_counter\":{},\"max_step\":{},\"expected_interval_ns\":{},\"infrequent_factor\":{},\"lag_min_ms\":{},\"lag_tolerance_ms\":{},\"lag_ewma_shift\":{},\"window_ns\":{},\"budget\":{},\"global_budget\":{},\"sample_keep\":{},\"staleness_factor\":{},\"cold_flags\":{},\"cold_valid_until_ns\":{}}}",
            bound(self.min_value), bound(self.max_value), self.is_counter, bound(self.max_step),
            self.expected_interval_ns, self.infrequent_factor, self.lag_min_ms, self.lag_tolerance_ms,
            self.lag_ewma_shift, self.window_ns, self.budget, self.global_budget, self.sample_keep,
            self.staleness_factor, self.cold_flags, self.cold_valid_until_ns)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::parse;
    #[test]
    fn defaults_and_null() {
        let c =
            Config::from_json(&parse(r#"{"min_value":null,"max_value":5,"budget":3}"#).unwrap())
                .unwrap();
        assert!(c.min_value.is_infinite() && c.min_value < 0.0);
        assert_eq!(c.max_value, 5.0);
        assert_eq!(c.budget, 3);
        assert_eq!(c.expected_interval_ns, 1_000_000_000);
        let c2 = Config::from_json(&parse(&c.to_json()).unwrap()).unwrap();
        assert_eq!(c, c2);
    }
}

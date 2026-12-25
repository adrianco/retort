//! Input sample (ADR 0004). Series ids are decimal strings (may exceed 2^53).
use crate::json::{parse_special_f64, Json};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub series: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub seq: Option<u64>,
    pub value: f64,
    pub version: Option<u32>,
}
impl Sample {
    pub fn from_json(j: &Json) -> Result<Self, String> {
        let series_s = j
            .get("series")
            .and_then(|v| v.as_str())
            .ok_or("sample.series must be a decimal string")?;
        let series: u64 = series_s
            .parse()
            .map_err(|_| "sample.series must be a decimal u64 string".to_string())?;
        let event_ns = j
            .get("event_ns")
            .and_then(|v| v.as_i64())
            .ok_or("sample.event_ns must be an integer")?;
        let arrival_ns = j
            .get("arrival_ns")
            .and_then(|v| v.as_i64())
            .ok_or("sample.arrival_ns must be an integer")?;
        let seq = match j.get("seq") {
            None | Some(Json::Null) => None,
            Some(v) => Some(v.as_u64().ok_or("sample.seq must be a u64 or null")?),
        };
        let value_j = j.get("value").ok_or("sample.value missing")?;
        let value = parse_special_f64(value_j)
            .ok_or("sample.value must be a number or \"NaN\"/\"+Inf\"/\"-Inf\"")?;
        let version = match j.get("version") {
            None | Some(Json::Null) => None,
            Some(v) => Some(v.as_u32().ok_or("sample.version must be a u32 or null")?),
        };
        Ok(Self {
            series,
            event_ns,
            arrival_ns,
            seq,
            value,
            version,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::parse;
    #[test]
    fn big_series_and_inf() {
        let s = Sample::from_json(&parse(r#"{"type":"sample","series":"9007199254740993","event_ns":1,"arrival_ns":2,"seq":null,"value":"+Inf","version":null}"#).unwrap()).unwrap();
        assert_eq!(s.series, 9007199254740993);
        assert!(s.value.is_infinite());
    }
}

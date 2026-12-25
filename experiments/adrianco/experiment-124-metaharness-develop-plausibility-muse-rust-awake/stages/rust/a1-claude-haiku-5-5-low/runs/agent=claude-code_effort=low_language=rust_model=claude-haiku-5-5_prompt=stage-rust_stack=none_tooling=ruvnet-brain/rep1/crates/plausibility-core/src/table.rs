//! Threshold table (ADR 0008 upstream part). JSON:
//! {"version":u16,"cold_enabled":bool,"defaults":{Config},
//!  "per_series":[{"series":"<dec>","config":{Config}},...],
//!  "clusters":{"<dec series>":u32 cluster_id,...}}
//! Rep map: group series by cluster_id, rep = minimum series id in the group
//! (a singleton cluster maps to itself). Stored sorted by series for binary search.

use crate::config::Config;
use crate::json::{parse, Json};

#[derive(Debug, Clone, PartialEq)]
pub struct ThresholdTable {
    pub version: u16,
    pub cold_enabled: bool,
    pub defaults: Config,
    /// Sorted ascending by series.
    pub per_series: Vec<(u64, Config)>,
    /// Sorted ascending by series; rep for each clustered series.
    pub rep_map: Vec<(u64, u64)>,
    /// Raw clusters sorted by series, for serialization round-trip.
    pub clusters: Vec<(u64, u32)>,
}
impl Default for ThresholdTable {
    fn default() -> Self {
        Self {
            version: 0,
            cold_enabled: false,
            defaults: Config::default(),
            per_series: Vec::new(),
            rep_map: Vec::new(),
            clusters: Vec::new(),
        }
    }
}
impl ThresholdTable {
    pub fn from_json(j: &Json) -> Result<Self, String> {
        let version = j
            .get("version")
            .and_then(|v| v.as_u16())
            .ok_or("table.version must be a u16")?;
        let cold_enabled = j
            .get("cold_enabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let defaults = match j.get("defaults") {
            Some(v) => Config::from_json(v)?,
            None => Config::default(),
        };
        let mut per_series: Vec<(u64, Config)> = Vec::new();
        if let Some(Json::Arr(items)) = j.get("per_series") {
            for item in items {
                let series_s = item
                    .get("series")
                    .and_then(|v| v.as_str())
                    .ok_or("per_series[].series must be a decimal string")?;
                let series: u64 = series_s
                    .parse()
                    .map_err(|_| "per_series[].series must be a decimal u64 string".to_string())?;
                let config = match item.get("config") {
                    Some(v) => Config::from_json(v)?,
                    None => Config::default(),
                };
                per_series.push((series, config));
            }
        } else if j.get("per_series").is_some() {
            return Err("per_series must be an array".into());
        }
        per_series.sort_by_key(|(s, _)| *s);
        let mut clusters: Vec<(u64, u32)> = Vec::new();
        if let Some(Json::Obj(entries)) = j.get("clusters") {
            for (k, v) in entries {
                let series: u64 = k
                    .parse()
                    .map_err(|_| format!("clusters key must be a decimal u64: {k}"))?;
                clusters.push((series, v.as_u32().ok_or("cluster id must be a u32")?));
            }
        } else if j.get("clusters").is_some() {
            return Err("clusters must be an object".into());
        }
        clusters.sort_by_key(|(s, _)| *s);
        // Build rep map: minimum series per cluster_id.
        let mut reps: Vec<(u64, u32, u64)> = Vec::new(); // (series, cluster_id, rep)
        for (series, cid) in &clusters {
            let rep = clusters
                .iter()
                .filter(|(_, c)| c == cid)
                .map(|(s, _)| *s)
                .min()
                .unwrap_or(*series);
            reps.push((*series, *cid, rep));
        }
        reps.sort_by_key(|(s, _, _)| *s);
        let rep_map = reps.into_iter().map(|(s, _, rep)| (s, rep)).collect();
        Ok(Self {
            version,
            cold_enabled,
            defaults,
            per_series,
            rep_map,
            clusters,
        })
    }
    pub fn to_json(&self) -> String {
        let ps: Vec<String> = self
            .per_series
            .iter()
            .map(|(s, c)| format!("{{\"series\":\"{}\",\"config\":{}}}", s, c.to_json()))
            .collect();
        let cl: Vec<String> = self
            .clusters
            .iter()
            .map(|(s, id)| format!("\"{}\":{}", s, id))
            .collect();
        format!("{{\"version\":{},\"cold_enabled\":{},\"defaults\":{},\"per_series\":[{}],\"clusters\":{{{}}}}}", self.version, self.cold_enabled, self.defaults.to_json(), ps.join(","), cl.join(","))
    }
    pub fn rep(&self, series: u64) -> u64 {
        match self.rep_map.binary_search_by_key(&series, |(s, _)| *s) {
            Ok(i) => self.rep_map[i].1,
            Err(_) => series,
        }
    }
    /// Resolve config for effective series `e`: per_series entry else defaults. Also returns whether an entry exists.
    pub fn resolve(&self, e: u64) -> (Config, bool) {
        match self.per_series.binary_search_by_key(&e, |(s, _)| *s) {
            Ok(i) => (self.per_series[i].1.clone(), true),
            Err(_) => (self.defaults.clone(), false),
        }
    }
}
pub fn table_from_json(text: &str) -> Result<ThresholdTable, String> {
    ThresholdTable::from_json(&parse(text)?)
}
pub fn table_to_json(t: &ThresholdTable) -> String {
    t.to_json()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rep_is_min() {
        let t = table_from_json(r#"{"version":2,"cold_enabled":true,"defaults":{},"per_series":[{"series":"10","config":{"budget":3}}],"clusters":{"20":5,"10":5,"30":9}}"#).unwrap();
        assert_eq!(t.rep(20), 10);
        assert_eq!(t.rep(30), 30);
        assert_eq!(t.rep(99), 99);
        let t2 = table_from_json(&t.to_json()).unwrap();
        assert_eq!(t, t2);
    }
}

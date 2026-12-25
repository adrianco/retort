//! JSON Lines codec for the plausibility input stream and output records (ADR 4, SPEC.md
//! section 7).
//!
//! The hot path itself has no codec: this crate is how tools, the simulator and the
//! conformance tests feed it and read it back. Integers above 2^53 are written as decimal
//! strings, floats are written with the shortest round-trip form, and NaN and infinities
//! are written as the strings `"NaN"`, `"+Inf"` and `"-Inf"`. Readers accept both forms.

use std::sync::Arc;

use plausibility_core::config::{Params, SeriesConfig, Table, TableBuilder};
use plausibility_core::{Filter, Record, Sample, Sink};
use serde_json::{json, Map, Value};

const SAFE_INT: u64 = 1 << 53;

/// One line of the input stream.
#[derive(Clone, Debug)]
pub enum StreamItem {
    /// Installs a threshold table (ADR 8). Built and validated when read.
    Table(Box<TableBuilder>),
    Observe(Sample),
    Tick(i64),
    Retire(u64),
    Flush,
}

// ---- encoding helpers --------------------------------------------------------------------

fn enc_u64(x: u64) -> Value {
    if x <= SAFE_INT {
        json!(x)
    } else {
        Value::String(x.to_string())
    }
}

fn enc_i64(x: i64) -> Value {
    if x.unsigned_abs() <= SAFE_INT {
        json!(x)
    } else {
        Value::String(x.to_string())
    }
}

fn enc_f64(x: f64) -> Value {
    if x.is_nan() {
        Value::String("NaN".into())
    } else if x == f64::INFINITY {
        Value::String("+Inf".into())
    } else if x == f64::NEG_INFINITY {
        Value::String("-Inf".into())
    } else {
        // serde_json writes the shortest form that round-trips.
        Value::Number(serde_json::Number::from_f64(x).expect("finite"))
    }
}

fn enc_config(c: &SeriesConfig) -> Value {
    json!({
        "expected_interval_ns": enc_i64(c.expected_interval_ns),
        "lo": enc_f64(c.lo),
        "hi": enc_f64(c.hi),
        "type_min": enc_f64(c.type_min),
        "type_max": enc_f64(c.type_max),
        "monotonic": c.monotonic,
        "max_step": enc_f64(c.max_step),
        "budget": c.budget,
    })
}

fn enc_params(p: &Params) -> Value {
    json!({
        "window_ns": enc_i64(p.window_ns),
        "global_budget": p.global_budget,
        "sample_keep": p.sample_keep,
        "missing_factor": p.missing_factor,
        "infrequent_factor": p.infrequent_factor,
        "delayed_factor": p.delayed_factor,
        "lag_margin_ns": enc_i64(p.lag_margin_ns),
        "warmup": p.warmup,
        "infreq_relearn": p.infreq_relearn,
    })
}

/// Formats one stream item as a JSON line (no trailing newline).
pub fn format_item(item: &StreamItem) -> String {
    let v = match item {
        StreamItem::Table(b) => {
            let mut classes = Map::new();
            for (id, c) in &b.classes {
                classes.insert(id.to_string(), enc_config(c));
            }
            let mut members = Map::new();
            for (s, c) in &b.members {
                members.insert(s.to_string(), json!(c));
            }
            let mut series = Map::new();
            for (s, c) in &b.series {
                series.insert(s.to_string(), enc_config(c));
            }
            let mut clusters = Map::new();
            for (s, c) in &b.clusters {
                clusters.insert(s.to_string(), json!(c));
            }
            let mut flags = Map::new();
            for (s, bits) in &b.cold_flags {
                flags.insert(s.to_string(), json!(bits));
            }
            json!({
                "type": "table",
                "version": b.version,
                "params": enc_params(&b.params),
                "default": enc_config(&b.default),
                "classes": classes,
                "members": members,
                "series": series,
                "clusters": clusters,
                "cold": {
                    "valid_until_ns": b.cold_valid_until_ns.map(enc_i64),
                    "flags": flags,
                },
            })
        }
        StreamItem::Observe(s) => json!({
            "type": "sample",
            "series": enc_u64(s.series),
            "seq": enc_u64(s.seq),
            "event_ns": enc_i64(s.event_ns),
            "arrival_ns": enc_i64(s.arrival_ns),
            "value": enc_f64(s.value),
        }),
        StreamItem::Tick(now) => json!({"type": "tick", "now_ns": enc_i64(*now)}),
        StreamItem::Retire(s) => json!({"type": "retire", "series": enc_u64(*s)}),
        StreamItem::Flush => json!({"type": "flush"}),
    };
    serde_json::to_string(&v).expect("json")
}

/// Formats one output record as a JSON line (no trailing newline). Keys are sorted, so the
/// line is the same across implementations that emit the same fields.
pub fn format_record(r: &Record) -> String {
    let v = &r.verdict;
    let sketch: Vec<Value> = r.sketch.buckets().map(|(k, c)| json!([k, enc_u64(c)])).collect();
    let obj = json!({
        "record": r.kind.name(),
        "series": enc_u64(r.series),
        "first_seq": enc_u64(r.first_seq),
        "last_seq": enc_u64(r.last_seq),
        "first_event_ns": enc_i64(r.first_event_ns),
        "last_event_ns": enc_i64(r.last_event_ns),
        "first_arrival_ns": enc_i64(r.first_arrival_ns),
        "last_arrival_ns": enc_i64(r.last_arrival_ns),
        "value": enc_f64(r.value),
        "count": enc_u64(r.count),
        "sum": enc_f64(r.sum),
        "min": enc_f64(r.min),
        "max": enc_f64(r.max),
        "sketch": sketch,
        "confidence": v.confidence,
        "action": v.action,
        "flags": v.flags,
        "suppressed": v.suppressed,
        "lag_ms": v.lag_ms,
        "format_version": v.format_version,
        "rung": v.rung,
        "threshold_version": v.threshold_version,
    });
    serde_json::to_string(&obj).expect("json")
}

// ---- decoding helpers -----------------------------------------------------------------------

type Res<T> = Result<T, String>;

fn get<'a>(obj: &'a Map<String, Value>, key: &str) -> Res<&'a Value> {
    obj.get(key).ok_or_else(|| format!("missing field `{key}`"))
}

fn as_obj<'a>(v: &'a Value, what: &str) -> Res<&'a Map<String, Value>> {
    v.as_object().ok_or_else(|| format!("`{what}` must be an object"))
}

pub fn dec_u64(v: &Value, what: &str) -> Res<u64> {
    match v {
        Value::Number(n) => n.as_u64().ok_or_else(|| format!("`{what}` is not a u64")),
        Value::String(s) => s.parse::<u64>().map_err(|_| format!("`{what}` is not a u64")),
        _ => Err(format!("`{what}` is not an integer")),
    }
}

pub fn dec_i64(v: &Value, what: &str) -> Res<i64> {
    match v {
        Value::Number(n) => n.as_i64().ok_or_else(|| format!("`{what}` is not an i64")),
        Value::String(s) => s.parse::<i64>().map_err(|_| format!("`{what}` is not an i64")),
        _ => Err(format!("`{what}` is not an integer")),
    }
}

pub fn dec_f64(v: &Value, what: &str) -> Res<f64> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| format!("`{what}` is not a float")),
        Value::String(s) => match s.as_str() {
            "NaN" => Ok(f64::NAN),
            "+Inf" | "Inf" => Ok(f64::INFINITY),
            "-Inf" => Ok(f64::NEG_INFINITY),
            _ => Err(format!("`{what}` is not a float")),
        },
        _ => Err(format!("`{what}` is not a float")),
    }
}

fn dec_u32(v: &Value, what: &str) -> Res<u32> {
    let x = dec_u64(v, what)?;
    u32::try_from(x).map_err(|_| format!("`{what}` is outside u32"))
}

fn dec_config(v: &Value, what: &str) -> Res<SeriesConfig> {
    let o = as_obj(v, what)?;
    let mut c = SeriesConfig::default();
    if let Some(x) = o.get("expected_interval_ns") {
        c.expected_interval_ns = dec_i64(x, what)?;
    }
    if let Some(x) = o.get("lo") {
        c.lo = dec_f64(x, what)?;
    }
    if let Some(x) = o.get("hi") {
        c.hi = dec_f64(x, what)?;
    }
    if let Some(x) = o.get("type_min") {
        c.type_min = dec_f64(x, what)?;
    }
    if let Some(x) = o.get("type_max") {
        c.type_max = dec_f64(x, what)?;
    }
    if let Some(x) = o.get("monotonic") {
        c.monotonic = x.as_bool().ok_or_else(|| format!("`{what}.monotonic` is not a bool"))?;
    }
    if let Some(x) = o.get("max_step") {
        c.max_step = dec_f64(x, what)?;
    }
    if let Some(x) = o.get("budget") {
        c.budget = dec_u32(x, what)?;
    }
    Ok(c)
}

fn dec_params(v: &Value) -> Res<Params> {
    let o = as_obj(v, "params")?;
    let mut p = Params::default();
    if let Some(x) = o.get("window_ns") {
        p.window_ns = dec_i64(x, "window_ns")?;
    }
    if let Some(x) = o.get("global_budget") {
        p.global_budget = dec_u32(x, "global_budget")?;
    }
    if let Some(x) = o.get("sample_keep") {
        p.sample_keep = dec_u32(x, "sample_keep")?;
    }
    if let Some(x) = o.get("missing_factor") {
        p.missing_factor = dec_u32(x, "missing_factor")?;
    }
    if let Some(x) = o.get("infrequent_factor") {
        p.infrequent_factor = dec_u32(x, "infrequent_factor")?;
    }
    if let Some(x) = o.get("delayed_factor") {
        p.delayed_factor = dec_u32(x, "delayed_factor")?;
    }
    if let Some(x) = o.get("lag_margin_ns") {
        p.lag_margin_ns = dec_i64(x, "lag_margin_ns")?;
    }
    if let Some(x) = o.get("warmup") {
        p.warmup = dec_u32(x, "warmup")?;
    }
    if let Some(x) = o.get("infreq_relearn") {
        p.infreq_relearn = dec_u32(x, "infreq_relearn")?;
    }
    Ok(p)
}

fn dec_table(o: &Map<String, Value>) -> Res<TableBuilder> {
    let version = dec_u64(get(o, "version")?, "version")?;
    let version = u16::try_from(version).map_err(|_| "`version` is outside u16".to_string())?;
    let mut b = TableBuilder::new(version);
    if let Some(p) = o.get("params") {
        b.params = dec_params(p)?;
    }
    if let Some(d) = o.get("default") {
        b.default = dec_config(d, "default")?;
    }
    if let Some(classes) = o.get("classes") {
        for (k, v) in as_obj(classes, "classes")? {
            let id = k.parse::<u16>().map_err(|_| format!("class id `{k}` is not a u16"))?;
            b.classes.insert(id, dec_config(v, "class")?);
        }
    }
    if let Some(members) = o.get("members") {
        for (k, v) in as_obj(members, "members")? {
            let s = k.parse::<u64>().map_err(|_| format!("series `{k}` is not a u64"))?;
            let class = dec_u64(v, "member class")?;
            let class = u16::try_from(class).map_err(|_| "member class is outside u16".to_string())?;
            b.members.insert(s, class);
        }
    }
    if let Some(series) = o.get("series") {
        for (k, v) in as_obj(series, "series")? {
            let s = k.parse::<u64>().map_err(|_| format!("series `{k}` is not a u64"))?;
            b.series.insert(s, dec_config(v, "series")?);
        }
    }
    if let Some(clusters) = o.get("clusters") {
        for (k, v) in as_obj(clusters, "clusters")? {
            let s = k.parse::<u64>().map_err(|_| format!("series `{k}` is not a u64"))?;
            b.clusters.insert(s, dec_u32(v, "cluster id")?);
        }
    }
    if let Some(cold) = o.get("cold") {
        let c = as_obj(cold, "cold")?;
        if let Some(t) = c.get("valid_until_ns") {
            b.cold_valid_until_ns = if t.is_null() { None } else { Some(dec_i64(t, "valid_until_ns")?) };
        }
        if let Some(flags) = c.get("flags") {
            for (k, v) in as_obj(flags, "cold.flags")? {
                let s = k.parse::<u64>().map_err(|_| format!("series `{k}` is not a u64"))?;
                let bits = dec_u64(v, "cold flags")?;
                let bits = u16::try_from(bits).map_err(|_| "cold flags are outside u16".to_string())?;
                b.cold_flags.insert(s, bits);
            }
        }
    }
    Ok(b)
}

/// Parses one input line.
pub fn parse_item(line: &str) -> Res<StreamItem> {
    let v: Value = serde_json::from_str(line).map_err(|e| format!("bad JSON: {e}"))?;
    let o = as_obj(&v, "line")?;
    let kind = get(o, "type")?.as_str().ok_or("`type` must be a string")?;
    match kind {
        "sample" => Ok(StreamItem::Observe(Sample {
            series: dec_u64(get(o, "series")?, "series")?,
            seq: dec_u64(get(o, "seq")?, "seq")?,
            event_ns: dec_i64(get(o, "event_ns")?, "event_ns")?,
            arrival_ns: dec_i64(get(o, "arrival_ns")?, "arrival_ns")?,
            value: dec_f64(get(o, "value")?, "value")?,
        })),
        "tick" => Ok(StreamItem::Tick(dec_i64(get(o, "now_ns")?, "now_ns")?)),
        "retire" => Ok(StreamItem::Retire(dec_u64(get(o, "series")?, "series")?)),
        "flush" => Ok(StreamItem::Flush),
        "table" => Ok(StreamItem::Table(Box::new(dec_table(o)?))),
        other => Err(format!("unknown line type `{other}`")),
    }
}

/// An output record read back from a JSON line. Used by the scorer and by tools that read
/// recorded runs. Only the fields the scorer and the corpus need are kept as typed values;
/// the full line is preserved in `raw`.
#[derive(Clone, Debug, PartialEq)]
pub struct OutRecord {
    pub kind: String,
    pub series: u64,
    pub first_seq: u64,
    pub last_seq: u64,
    pub first_event_ns: i64,
    pub last_event_ns: i64,
    pub first_arrival_ns: i64,
    pub last_arrival_ns: i64,
    pub value: f64,
    pub count: u64,
    pub confidence: u8,
    pub action: u8,
    pub flags: u16,
    pub suppressed: u32,
    pub lag_ms: u32,
    pub rung: u8,
    pub threshold_version: u16,
}

/// Parses one output record line.
pub fn parse_record(line: &str) -> Res<OutRecord> {
    let v: Value = serde_json::from_str(line).map_err(|e| format!("bad JSON: {e}"))?;
    let o = as_obj(&v, "record")?;
    let small = |k: &str| -> Res<u64> { dec_u64(get(o, k)?, k) };
    Ok(OutRecord {
        kind: get(o, "record")?.as_str().ok_or("`record` must be a string")?.to_string(),
        series: small("series")?,
        first_seq: small("first_seq")?,
        last_seq: small("last_seq")?,
        first_event_ns: dec_i64(get(o, "first_event_ns")?, "first_event_ns")?,
        last_event_ns: dec_i64(get(o, "last_event_ns")?, "last_event_ns")?,
        first_arrival_ns: dec_i64(get(o, "first_arrival_ns")?, "first_arrival_ns")?,
        last_arrival_ns: dec_i64(get(o, "last_arrival_ns")?, "last_arrival_ns")?,
        value: dec_f64(get(o, "value")?, "value")?,
        count: small("count")?,
        confidence: u8::try_from(small("confidence")?).map_err(|_| "confidence")?,
        action: u8::try_from(small("action")?).map_err(|_| "action")?,
        flags: u16::try_from(small("flags")?).map_err(|_| "flags")?,
        suppressed: u32::try_from(small("suppressed")?).map_err(|_| "suppressed")?,
        lag_ms: u32::try_from(small("lag_ms")?).map_err(|_| "lag_ms")?,
        rung: u8::try_from(small("rung")?).map_err(|_| "rung")?,
        threshold_version: u16::try_from(small("threshold_version")?).map_err(|_| "threshold_version")?,
    })
}

/// Applies one stream item to a filter, emitting into `sink`.
pub fn apply<S: Sink>(filter: &mut Filter, item: &StreamItem, sink: &mut S) -> Res<()> {
    match item {
        StreamItem::Table(b) => {
            let t: Table = b.build().map_err(|e| e.to_string())?;
            filter.install_table(Arc::new(t));
        }
        StreamItem::Observe(s) => filter.observe(s, sink),
        StreamItem::Tick(now) => filter.tick(*now, sink),
        StreamItem::Retire(s) => filter.retire(*s, sink),
        StreamItem::Flush => filter.flush(sink),
    }
    Ok(())
}

/// Runs a whole stream through a fresh filter and returns the output lines. `max_series`
/// is the filter's series cap. Lines that are empty or start with `#` are skipped.
pub fn run_lines<'a>(
    max_series: usize,
    initial: Arc<Table>,
    lines: impl Iterator<Item = &'a str>,
) -> Res<Vec<String>> {
    let mut filter = Filter::new(initial, max_series);
    let mut out: Vec<String> = Vec::new();
    for (n, line) in lines.enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let item = parse_item(line).map_err(|e| format!("line {}: {e}", n + 1))?;
        let mut sink = |r: &Record| out.push(format_record(r));
        apply(&mut filter, &item, &mut sink).map_err(|e| format!("line {}: {e}", n + 1))?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use plausibility_core::config::TableBuilder;

    #[test]
    fn sample_round_trips_including_big_ids_and_special_floats() {
        let items = [
            StreamItem::Observe(Sample {
                series: u64::MAX - 3,
                seq: 1 << 60,
                event_ns: -5,
                arrival_ns: 9_007_199_254_740_993,
                value: f64::NAN,
            }),
            StreamItem::Observe(Sample { series: 2, seq: 3, event_ns: 0, arrival_ns: 1, value: f64::NEG_INFINITY }),
            StreamItem::Observe(Sample { series: 2, seq: 4, event_ns: 0, arrival_ns: 1, value: 0.1 }),
        ];
        for item in &items {
            let line = format_item(item);
            let back = parse_item(&line).unwrap();
            match (item, back) {
                (StreamItem::Observe(a), StreamItem::Observe(b)) => {
                    assert_eq!(a.series, b.series);
                    assert_eq!(a.seq, b.seq);
                    assert_eq!(a.event_ns, b.event_ns);
                    assert_eq!(a.arrival_ns, b.arrival_ns);
                    if a.value.is_nan() {
                        assert!(b.value.is_nan());
                    } else {
                        assert_eq!(a.value.to_bits(), b.value.to_bits());
                    }
                }
                _ => panic!("type changed"),
            }
        }
        assert!(format_item(&items[0]).contains("\"series\":\"18446744073709551612\""));
    }

    #[test]
    fn decimal_strings_and_numbers_both_decode() {
        assert_eq!(parse_item(r#"{"type":"tick","now_ns":"12"}"#).map(|i| match i {
            StreamItem::Tick(t) => t,
            _ => 0,
        }), Ok(12));
        assert!(parse_item(r#"{"type":"retire","series":-1}"#).is_err());
        assert!(parse_item(r#"{"type":"nope"}"#).is_err());
    }

    #[test]
    fn table_round_trips_and_validates() {
        let mut b = TableBuilder::new(7);
        b.params.window_ns = 500_000_000;
        b.default.budget = 9;
        b.classes.insert(1, SeriesConfig { budget: 4, ..SeriesConfig::default() });
        b.members.insert(10, 1);
        b.series.insert(11, SeriesConfig { max_step: 3.5, ..SeriesConfig::default() });
        b.clusters.insert(12, 5);
        b.cold_valid_until_ns = Some(100);
        b.cold_flags.insert(12, 1 << 9);
        let line = format_item(&StreamItem::Table(Box::new(b.clone())));
        let back = match parse_item(&line).unwrap() {
            StreamItem::Table(t) => t,
            _ => panic!(),
        };
        assert_eq!(format!("{back:?}"), format!("{b:?}"));
        assert!(back.build().is_ok());

        let bad = r#"{"type":"table","version":1,"clusters":{"3":4294967296}}"#;
        assert!(parse_item(bad).unwrap_err().contains("outside u32"));
    }

    #[test]
    fn output_record_line_parses_back() {
        let mut f = Filter::new(Arc::new(TableBuilder::new(3).build().unwrap()), 4);
        let mut lines = Vec::new();
        let mut sink = |r: &Record| lines.push(format_record(r));
        f.observe(&Sample { series: 1, seq: 1, event_ns: 0, arrival_ns: 5_000_000, value: 2.5 }, &mut sink);
        f.flush(&mut sink);
        let parsed = parse_record(&lines[0]).unwrap();
        assert_eq!(parsed.kind, "sample");
        assert_eq!(parsed.series, 1);
        assert_eq!(parsed.lag_ms, 5);
        assert_eq!(parsed.threshold_version, 3);
        assert_eq!(parsed.value, 2.5);
    }
}

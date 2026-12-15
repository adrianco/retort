//! JSON Lines codec for hot-path input and output (ADR 4).
use plausibility_core::*;
use serde_json::{json, Map, Value};

pub enum Event {
    Config(Config),
    Series(u64, SeriesConfig),
    Sample(Sample),
    Tick(i64),
}

pub fn fnv1a(name: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

pub fn f_to_json(v: f64) -> Value {
    if v.is_nan() {
        Value::String("NaN".into())
    } else if v == f64::INFINITY {
        Value::String("+Inf".into())
    } else if v == f64::NEG_INFINITY {
        Value::String("-Inf".into())
    } else {
        json!(v)
    }
}

pub fn f_from_json(v: &Value) -> Result<f64, String> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| "bad number".to_string()),
        Value::String(s) => match s.as_str() {
            "NaN" => Ok(f64::NAN),
            "+Inf" => Ok(f64::INFINITY),
            "-Inf" => Ok(f64::NEG_INFINITY),
            o => o.parse::<f64>().map_err(|e| e.to_string()),
        },
        _ => Err("bad value".into()),
    }
}

fn id_from_json(v: &Value) -> Result<u64, String> {
    match v {
        Value::String(s) => s.parse::<u64>().map_err(|e| e.to_string()),
        Value::Number(n) => n.as_u64().ok_or_else(|| "bad id".to_string()),
        _ => Err("bad id".into()),
    }
}

fn series_cfg_to_json(c: &SeriesConfig) -> Value {
    json!({"expected_interval_ns": c.expected_interval_ns, "min": f_to_json(c.min), "max": f_to_json(c.max),
           "max_step": f_to_json(c.max_step), "monotonic": c.monotonic, "lag_limit_ns": c.lag_limit_ns})
}

fn series_cfg_from(o: &Value, mut c: SeriesConfig) -> Result<SeriesConfig, String> {
    if let Some(x) = o.get("expected_interval_ns") { c.expected_interval_ns = x.as_i64().ok_or("expected_interval_ns")?; }
    if let Some(x) = o.get("min") { c.min = f_from_json(x)?; }
    if let Some(x) = o.get("max") { c.max = f_from_json(x)?; }
    if let Some(x) = o.get("max_step") { c.max_step = f_from_json(x)?; }
    if let Some(x) = o.get("monotonic") { c.monotonic = x.as_bool().ok_or("monotonic")?; }
    if let Some(x) = o.get("lag_limit_ns") { c.lag_limit_ns = x.as_i64().ok_or("lag_limit_ns")?; }
    Ok(c)
}

pub fn config_to_json(c: &Config) -> Value {
    json!({"config": {"window_ns": c.window_ns, "budget": c.budget, "global_budget": c.global_budget,
        "sample_keep": c.sample_keep, "max_series": c.max_series, "threshold_version": c.threshold_version,
        "stale_factor": c.stale_factor, "infrequent_factor": c.infrequent_factor,
        "cold_required": c.cold_required, "default_series": series_cfg_to_json(&c.default_series)}})
}

pub fn sample_to_json(s: &Sample) -> Value {
    let mut m = Map::new();
    m.insert("series".into(), Value::String(s.series.to_string()));
    m.insert("t".into(), json!(s.t));
    m.insert("a".into(), json!(s.a));
    if let Some(q) = s.seq {
        m.insert("seq".into(), json!(q));
    }
    m.insert("v".into(), f_to_json(s.v));
    Value::Object(m)
}

pub fn series_cfg_line(id: u64, c: &SeriesConfig) -> Value {
    let mut v = series_cfg_to_json(c);
    v.as_object_mut().unwrap().insert("series".into(), Value::String(id.to_string()));
    json!({ "cfg": v })
}

pub fn parse_event(line: &str) -> Result<Event, String> {
    let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
    if let Some(c) = v.get("config") {
        let mut cfg = Config::default();
        macro_rules! geti { ($k:literal, $f:ident, $t:ty) => { if let Some(x) = c.get($k) { cfg.$f = x.as_i64().ok_or($k)? as $t; } }; }
        geti!("window_ns", window_ns, i64);
        geti!("stale_factor", stale_factor, i64);
        geti!("infrequent_factor", infrequent_factor, i64);
        geti!("budget", budget, u64);
        geti!("global_budget", global_budget, u64);
        geti!("sample_keep", sample_keep, u64);
        geti!("max_series", max_series, usize);
        geti!("threshold_version", threshold_version, u16);
        if let Some(x) = c.get("cold_required") { cfg.cold_required = x.as_bool().ok_or("cold_required")?; }
        if let Some(d) = c.get("default_series") { cfg.default_series = series_cfg_from(d, cfg.default_series)?; }
        return Ok(Event::Config(cfg));
    }
    if let Some(c) = v.get("cfg") {
        let id = id_from_json(c.get("series").ok_or("series")?)?;
        return Ok(Event::Series(id, series_cfg_from(c, SeriesConfig::default())?));
    }
    if let Some(t) = v.get("tick") {
        return Ok(Event::Tick(t.as_i64().ok_or("tick")?));
    }
    Ok(Event::Sample(Sample {
        series: id_from_json(v.get("series").ok_or("series")?)?,
        t: v.get("t").and_then(|x| x.as_i64()).ok_or("t")?,
        a: v.get("a").and_then(|x| x.as_i64()).ok_or("a")?,
        seq: v.get("seq").and_then(|x| x.as_i64()),
        v: f_from_json(v.get("v").ok_or("v")?)?,
    }))
}

pub fn record_to_json(r: &Record) -> Value {
    let v = &r.verdict;
    json!({"series": r.series.to_string(), "kind": r.kind.name(), "t0": r.t0, "t1": r.t1, "a": r.a,
        "v": f_to_json(r.v), "sum": f_to_json(r.sum), "min": f_to_json(r.min), "max": f_to_json(r.max),
        "confidence": v.confidence, "action": v.action, "flags": v.flags, "suppressed": v.suppressed,
        "lag_ms": v.lag_ms, "format_version": v.format_version, "rung": v.rung,
        "threshold_version": v.threshold_version})
}

pub fn record_from_json(v: &Value) -> Result<Record, String> {
    let kind = match v["kind"].as_str().ok_or("kind")? {
        "sample" => Kind::Sample,
        "run" => Kind::Run,
        "summary" => Kind::Summary,
        "missing" => Kind::Missing,
        k => return Err(format!("kind {k}")),
    };
    let u = |k: &str| v[k].as_u64().ok_or(format!("field {k}"));
    let f = |k: &str| f_from_json(&v[k]);
    Ok(Record {
        series: id_from_json(&v["series"])?,
        kind,
        t0: v["t0"].as_i64().ok_or("t0")?,
        t1: v["t1"].as_i64().ok_or("t1")?,
        a: v["a"].as_i64().ok_or("a")?,
        v: f("v")?,
        sum: f("sum")?,
        min: f("min")?,
        max: f("max")?,
        verdict: Verdict {
            confidence: u("confidence")? as u8,
            action: u("action")? as u8,
            flags: u("flags")? as u16,
            suppressed: u("suppressed")? as u32,
            lag_ms: u("lag_ms")? as u32,
            format_version: u("format_version")? as u8,
            rung: u("rung")? as u8,
            threshold_version: u("threshold_version")? as u16,
        },
    })
}

/// Field-by-field equality; floats by bit pattern with all NaNs equal.
pub fn records_equal(a: &Record, b: &Record) -> bool {
    let fe = |x: f64, y: f64| (x.is_nan() && y.is_nan()) || x.to_bits() == y.to_bits();
    a.series == b.series && a.kind == b.kind && a.t0 == b.t0 && a.t1 == b.t1 && a.a == b.a
        && fe(a.v, b.v) && fe(a.sum, b.sum) && fe(a.min, b.min) && fe(a.max, b.max)
        && a.verdict == b.verdict
}

/// Run the reference core over a JSONL input stream; returns output records.
pub fn run_filter(input: &str) -> Result<Vec<Record>, String> {
    let mut core = Core::new(Config::default());
    let mut out = Vec::new();
    let mut first = true;
    for (n, line) in input.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let ev = parse_event(line).map_err(|e| format!("line {}: {e}", n + 1))?;
        match ev {
            Event::Config(c) => {
                if !first {
                    return Err("config must be the first line".into());
                }
                core = Core::new(c);
            }
            Event::Series(id, c) => {
                core.configure(id, c);
            }
            Event::Sample(s) => core.observe(&s, &mut |r| out.push(*r)),
            Event::Tick(t) => core.tick(t, &mut |r| out.push(*r)),
        }
        first = false;
    }
    core.flush(&mut |r| out.push(*r));
    Ok(out)
}

pub fn records_to_jsonl(rs: &[Record]) -> String {
    let mut s = String::new();
    for r in rs {
        s.push_str(&record_to_json(r).to_string());
        s.push('\n');
    }
    s
}

pub fn parse_records(text: &str) -> Result<Vec<Record>, String> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| record_from_json(&serde_json::from_str(l).map_err(|e| e.to_string())?))
        .collect()
}

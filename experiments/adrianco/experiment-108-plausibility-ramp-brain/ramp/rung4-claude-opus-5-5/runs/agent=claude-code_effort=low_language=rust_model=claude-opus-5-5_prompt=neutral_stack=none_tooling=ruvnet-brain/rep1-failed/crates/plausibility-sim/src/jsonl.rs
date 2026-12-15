//! JSON Lines codec for the hot-path input stream and output records (ADR 4,
//! SPEC.md §7). Floats are JSON numbers or the strings "NaN", "+Inf", "-Inf";
//! series ids are always decimal strings.

use plausibility_core::{
    Action, Config, Record, RecordKind, Sample, ValueKind, Verdict, FORMAT_VERSION, RUNG_NAMES,
};
use serde_json::{json, Map, Value};

#[derive(Clone, Debug)]
pub enum Op {
    Reset(Config),
    Sample { sample: Sample, name: Option<String>, version: u32 },
    Cold { series: u64, flags: u16, valid_until_ns: i64 },
    Tick(i64),
    Flush,
}

pub fn f64_to_json(v: f64) -> Value {
    if v.is_nan() {
        json!("NaN")
    } else if v == f64::INFINITY {
        json!("+Inf")
    } else if v == f64::NEG_INFINITY {
        json!("-Inf")
    } else {
        json!(v)
    }
}

pub fn f64_from_json(v: &Value) -> Result<f64, String> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| format!("bad number {n}")),
        Value::String(s) => match s.as_str() {
            "NaN" => Ok(f64::NAN),
            "+Inf" => Ok(f64::INFINITY),
            "-Inf" => Ok(f64::NEG_INFINITY),
            _ => Err(format!("bad float string {s}")),
        },
        _ => Err(format!("bad float {v}")),
    }
}

fn u64_field(m: &Map<String, Value>, k: &str) -> Result<u64, String> {
    match m.get(k) {
        Some(Value::String(s)) => s.parse().map_err(|e| format!("{k}: {e}")),
        Some(Value::Number(n)) => n.as_u64().ok_or_else(|| format!("{k}: not u64")),
        None => Ok(0),
        _ => Err(format!("{k}: bad type")),
    }
}

fn i64_field(m: &Map<String, Value>, k: &str) -> Result<i64, String> {
    match m.get(k) {
        Some(Value::String(s)) => s.parse().map_err(|e| format!("{k}: {e}")),
        Some(Value::Number(n)) => n.as_i64().ok_or_else(|| format!("{k}: not i64")),
        _ => Err(format!("{k}: missing")),
    }
}

pub fn config_to_json(c: &Config) -> Value {
    json!({
        "max_series": c.max_series, "window_ns": c.window_ns, "budget": c.budget,
        "global_budget": c.global_budget, "sample_keep": c.sample_keep,
        "value_limit": f64_to_json(c.value_limit), "overflow_limit": f64_to_json(c.overflow_limit),
        "max_step": f64_to_json(c.max_step), "ewma_shift": c.ewma_shift, "warmup": c.warmup,
        "infrequent_num": c.infrequent_num, "infrequent_den": c.infrequent_den,
        "stale_factor": c.stale_factor, "delay_factor": c.delay_factor,
        "delay_slack_ns": c.delay_slack_ns, "max_lag_ns": c.max_lag_ns,
        "cold_enabled": c.cold_enabled, "threshold_version": c.threshold_version,
    })
}

pub fn config_from_json(v: &Value) -> Result<Config, String> {
    let d = Config::default();
    let m = v.as_object().ok_or("config not object")?;
    let gi = |k: &str, def: i64| m.get(k).and_then(|x| x.as_i64()).unwrap_or(def);
    let gf = |k: &str, def: f64| m.get(k).map(f64_from_json).transpose().map(|o| o.unwrap_or(def));
    Ok(Config {
        max_series: gi("max_series", d.max_series as i64) as usize,
        window_ns: gi("window_ns", d.window_ns),
        budget: gi("budget", d.budget as i64) as u32,
        global_budget: gi("global_budget", d.global_budget as i64) as u32,
        sample_keep: gi("sample_keep", d.sample_keep as i64) as u32,
        value_limit: gf("value_limit", d.value_limit)?,
        overflow_limit: gf("overflow_limit", d.overflow_limit)?,
        max_step: gf("max_step", d.max_step)?,
        ewma_shift: gi("ewma_shift", d.ewma_shift as i64) as u32,
        warmup: gi("warmup", d.warmup as i64) as u32,
        infrequent_num: gi("infrequent_num", d.infrequent_num),
        infrequent_den: gi("infrequent_den", d.infrequent_den),
        stale_factor: gi("stale_factor", d.stale_factor),
        delay_factor: gi("delay_factor", d.delay_factor),
        delay_slack_ns: gi("delay_slack_ns", d.delay_slack_ns),
        max_lag_ns: gi("max_lag_ns", d.max_lag_ns),
        cold_enabled: m.get("cold_enabled").and_then(|x| x.as_bool()).unwrap_or(d.cold_enabled),
        threshold_version: gi("threshold_version", d.threshold_version as i64) as u16,
    })
}

pub fn op_to_json(op: &Op) -> Value {
    match op {
        Op::Reset(c) => json!({"op": "reset", "config": config_to_json(c)}),
        Op::Sample { sample: s, name, version } => {
            let mut v = json!({
                "op": "sample", "series": s.series.to_string(), "seq": s.seq,
                "event_ns": s.event_ns, "arrival_ns": s.arrival_ns,
                "value": f64_to_json(s.value),
                "kind": match s.kind { ValueKind::Gauge => "gauge", ValueKind::Counter => "counter" },
                "version": version,
            });
            if let Some(n) = name {
                v["name"] = json!(n);
            }
            v
        }
        Op::Cold { series, flags, valid_until_ns } => json!({
            "op": "cold", "series": series.to_string(), "flags": flags, "valid_until_ns": valid_until_ns,
        }),
        Op::Tick(t) => json!({"op": "tick", "now_ns": t}),
        Op::Flush => json!({"op": "flush"}),
    }
}

pub fn op_from_json(line: &str) -> Result<Op, String> {
    let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
    let m = v.as_object().ok_or("not an object")?;
    match m.get("op").and_then(|x| x.as_str()) {
        Some("reset") => Ok(Op::Reset(config_from_json(m.get("config").unwrap_or(&json!({})))?)),
        Some("sample") => Ok(Op::Sample {
            sample: Sample {
                series: u64_field(m, "series")?,
                seq: u64_field(m, "seq")?,
                event_ns: i64_field(m, "event_ns")?,
                arrival_ns: i64_field(m, "arrival_ns")?,
                value: f64_from_json(m.get("value").ok_or("value missing")?)?,
                kind: match m.get("kind").and_then(|x| x.as_str()) {
                    Some("counter") => ValueKind::Counter,
                    _ => ValueKind::Gauge,
                },
            },
            name: m.get("name").and_then(|x| x.as_str()).map(String::from),
            version: m.get("version").and_then(|x| x.as_u64()).unwrap_or(1) as u32,
        }),
        Some("cold") => Ok(Op::Cold {
            series: u64_field(m, "series")?,
            flags: m.get("flags").and_then(|x| x.as_u64()).unwrap_or(0) as u16,
            valid_until_ns: i64_field(m, "valid_until_ns")?,
        }),
        Some("tick") => Ok(Op::Tick(i64_field(m, "now_ns")?)),
        Some("flush") => Ok(Op::Flush),
        other => Err(format!("unknown op {other:?}")),
    }
}

pub fn record_to_json(r: &Record) -> Value {
    let v = &r.verdict;
    json!({
        "kind": r.kind.name(), "series": r.series.to_string(),
        "first_ns": r.first_ns, "last_ns": r.last_ns,
        "value": f64_to_json(r.value), "count": r.count,
        "sum": f64_to_json(r.sum), "min": f64_to_json(r.min), "max": f64_to_json(r.max),
        "confidence": v.confidence, "flags": v.flags, "action": v.action.name(),
        "suppressed": v.suppressed, "lag_ms": v.lag_ms, "rung": RUNG_NAMES[v.rung as usize],
        "format_version": v.format_version, "threshold_version": v.threshold_version,
    })
}

pub fn record_from_json(line: &str) -> Result<Record, String> {
    let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
    let m = v.as_object().ok_or("not an object")?;
    let s = |k: &str| m.get(k).and_then(|x| x.as_str()).ok_or(format!("{k} missing"));
    let n = |k: &str| m.get(k).and_then(|x| x.as_u64()).ok_or(format!("{k} missing"));
    let f = |k: &str| f64_from_json(m.get(k).ok_or(format!("{k} missing"))?);
    let kind = match s("kind")? {
        "sample" => RecordKind::Sample,
        "run" => RecordKind::Run,
        "summary" => RecordKind::Summary,
        "missing" => RecordKind::Missing,
        k => return Err(format!("bad kind {k}")),
    };
    let action = match s("action")? {
        "pass" => Action::Pass,
        "annotate" => Action::Annotate,
        "dedup" => Action::Dedup,
        "summarise" => Action::Summarise,
        "sample" => Action::Sample,
        a => return Err(format!("bad action {a}")),
    };
    let rs = s("rung")?;
    let rung = RUNG_NAMES.iter().position(|x| *x == rs).ok_or("bad rung")? as u8;
    Ok(Record {
        kind,
        series: u64_field(m, "series")?,
        first_ns: i64_field(m, "first_ns")?,
        last_ns: i64_field(m, "last_ns")?,
        value: f("value")?,
        count: n("count")? as u32,
        sum: f("sum")?,
        min: f("min")?,
        max: f("max")?,
        verdict: Verdict {
            confidence: n("confidence")? as u8,
            action,
            flags: n("flags")? as u16,
            suppressed: n("suppressed")? as u32,
            lag_ms: n("lag_ms")? as u32,
            format_version: m.get("format_version").and_then(|x| x.as_u64()).unwrap_or(FORMAT_VERSION as u64) as u8,
            rung,
            threshold_version: n("threshold_version")? as u16,
        },
    })
}

/// Field-by-field equality with f64 compared by bit pattern, all NaNs equal.
pub fn records_equal(a: &Record, b: &Record) -> bool {
    fn feq(x: f64, y: f64) -> bool {
        (x.is_nan() && y.is_nan()) || x.to_bits() == y.to_bits()
    }
    a.kind == b.kind
        && a.series == b.series
        && a.first_ns == b.first_ns
        && a.last_ns == b.last_ns
        && feq(a.value, b.value)
        && a.count == b.count
        && feq(a.sum, b.sum)
        && feq(a.min, b.min)
        && feq(a.max, b.max)
        && a.verdict == b.verdict
}

/// Run a stream of ops through the reference core.
pub fn run_ops(ops: &[Op]) -> Vec<Record> {
    use plausibility_core::Filter;
    let mut f = Filter::new(Config::default());
    let mut out = Vec::new();
    for op in ops {
        match op {
            Op::Reset(c) => f = Filter::new(*c),
            Op::Sample { sample, .. } => f.observe(sample, |r| out.push(*r)),
            Op::Cold { series, flags, valid_until_ns } => {
                f.apply_cold(*series, *flags, *valid_until_ns);
            }
            Op::Tick(t) => f.tick(*t, |r| out.push(*r)),
            Op::Flush => f.flush(|r| out.push(*r)),
        }
    }
    out
}

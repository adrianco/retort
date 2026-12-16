//! JSON Lines wire format (ADR 4, SPEC.md section 6): input events and output
//! records. Std-only; flat objects, so a tiny purpose-built parser suffices.
//! This is the offline replay path, not the per-sample hot path.

use crate::engine::{Params, RecKind, Record, Sample, Core};
use crate::table::{Kind, SeriesPatch, TablePatch};
use crate::verdict::{Action, Verdict};

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Table(TablePatch),
    Series { id: u64, name: Option<String>, patch: SeriesPatch },
    Sample(Sample),
    Tick(i64),
    Flush,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
}

pub fn parse_object(line: &str) -> Result<Vec<(String, Val)>, String> {
    let b = line.as_bytes();
    let mut i = 0;
    let ws = |i: &mut usize| {
        while *i < b.len() && (b[*i] == b' ' || b[*i] == b'\t' || b[*i] == b'\r') {
            *i += 1;
        }
    };
    ws(&mut i);
    if i >= b.len() || b[i] != b'{' {
        return Err("expected '{'".into());
    }
    i += 1;
    let mut out = Vec::new();
    loop {
        ws(&mut i);
        if i < b.len() && b[i] == b'}' {
            return Ok(out);
        }
        let key = parse_string(b, &mut i)?;
        ws(&mut i);
        if i >= b.len() || b[i] != b':' {
            return Err("expected ':'".into());
        }
        i += 1;
        ws(&mut i);
        if i >= b.len() {
            return Err("unexpected end".into());
        }
        let val = match b[i] {
            b'"' => Val::Str(parse_string(b, &mut i)?),
            b't' if line[i..].starts_with("true") => {
                i += 4;
                Val::Bool(true)
            }
            b'f' if line[i..].starts_with("false") => {
                i += 5;
                Val::Bool(false)
            }
            b'n' if line[i..].starts_with("null") => {
                i += 4;
                Val::Null
            }
            _ => {
                let st = i;
                while i < b.len() && !matches!(b[i], b',' | b'}' | b' ' | b'\t' | b'\r') {
                    i += 1;
                }
                if st == i {
                    return Err("empty value".into());
                }
                Val::Num(line[st..i].to_string())
            }
        };
        out.push((key, val));
        ws(&mut i);
        if i < b.len() && b[i] == b',' {
            i += 1;
        } else if i < b.len() && b[i] == b'}' {
            return Ok(out);
        } else {
            return Err("expected ',' or '}'".into());
        }
    }
}

fn parse_string(b: &[u8], i: &mut usize) -> Result<String, String> {
    if *i >= b.len() || b[*i] != b'"' {
        return Err("expected string".into());
    }
    *i += 1;
    let mut s: Vec<u8> = Vec::new();
    while *i < b.len() {
        match b[*i] {
            b'"' => {
                *i += 1;
                return String::from_utf8(s).map_err(|e| e.to_string());
            }
            b'\\' => {
                *i += 1;
                if *i >= b.len() {
                    break;
                }
                match b[*i] {
                    b'n' => s.push(b'\n'),
                    b't' => s.push(b'\t'),
                    b'r' => s.push(b'\r'),
                    b'u' => {
                        let hex = std::str::from_utf8(b.get(*i + 1..*i + 5).ok_or("bad \\u")?)
                            .map_err(|e| e.to_string())?;
                        let cp = u32::from_str_radix(hex, 16).map_err(|e| e.to_string())?;
                        let ch = char::from_u32(cp).unwrap_or('\u{fffd}');
                        let mut buf = [0u8; 4];
                        s.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        *i += 4;
                    }
                    c => s.push(c),
                }
                *i += 1;
            }
            c => {
                s.push(c);
                *i += 1;
            }
        }
    }
    Err("unterminated string".into())
}

pub fn get<'a>(o: &'a [(String, Val)], k: &str) -> Option<&'a Val> {
    o.iter().find(|(n, _)| n == k).map(|(_, v)| v)
}

pub fn parse_f64_str(s: &str) -> Result<f64, String> {
    match s {
        "NaN" => Ok(f64::NAN),
        "+Inf" | "Inf" => Ok(f64::INFINITY),
        "-Inf" => Ok(f64::NEG_INFINITY),
        _ => s.parse::<f64>().map_err(|e| format!("bad number {s:?}: {e}")),
    }
}

pub fn as_f64(v: &Val) -> Result<f64, String> {
    match v {
        Val::Num(s) | Val::Str(s) => parse_f64_str(s),
        _ => Err("expected number".into()),
    }
}

pub fn as_i64(v: &Val) -> Result<i64, String> {
    match v {
        Val::Num(s) | Val::Str(s) => s
            .parse::<i64>()
            .or_else(|_| s.parse::<f64>().map(|f| f as i64))
            .map_err(|_| format!("bad integer {s:?}")),
        _ => Err("expected integer".into()),
    }
}

pub fn as_u64(v: &Val) -> Result<u64, String> {
    match v {
        Val::Num(s) | Val::Str(s) => s.parse::<u64>().map_err(|_| format!("bad unsigned {s:?}")),
        _ => Err("expected unsigned integer".into()),
    }
}

fn series_patch(o: &[(String, Val)]) -> Result<SeriesPatch, String> {
    let mut p = SeriesPatch::default();
    if let Some(v) = get(o, "kind") {
        p.kind = Some(match v {
            Val::Str(s) if s == "gauge" => Kind::Gauge,
            Val::Str(s) if s == "counter" => Kind::Counter,
            _ => return Err("kind must be gauge or counter".into()),
        });
    }
    if let Some(v) = get(o, "expected_interval_ns") {
        p.expected_interval_ns = Some(as_i64(v)?);
    }
    if let Some(v) = get(o, "stale_ns") {
        p.stale_ns = Some(as_i64(v)?);
    }
    if let Some(v) = get(o, "max_interval_ns") {
        p.max_interval_ns = Some(as_i64(v)?);
    }
    if let Some(v) = get(o, "lag_limit_ns") {
        p.lag_limit_ns = Some(as_i64(v)?);
    }
    if let Some(v) = get(o, "budget") {
        p.budget = Some(as_u64(v)?.min(u32::MAX as u64) as u32);
    }
    if let Some(v) = get(o, "min") {
        p.min = Some(as_f64(v)?);
    }
    if let Some(v) = get(o, "max") {
        p.max = Some(as_f64(v)?);
    }
    if let Some(v) = get(o, "max_step") {
        p.max_step = Some(as_f64(v)?);
    }
    if let Some(v) = get(o, "overflow_at") {
        p.overflow_at = Some(as_f64(v)?);
    }
    if let Some(v) = get(o, "cold_flags") {
        p.cold_flags = Some(as_u64(v)? as u16);
    }
    Ok(p)
}

pub fn parse_event(line: &str) -> Result<Event, String> {
    let o = parse_object(line)?;
    let t = match get(&o, "t") {
        Some(Val::Str(s)) => s.as_str(),
        _ => return Err("missing \"t\"".into()),
    };
    match t {
        "sample" => {
            let need = |k: &str| get(&o, k).ok_or_else(|| format!("sample missing {k}"));
            let seq = match get(&o, "seq") {
                None | Some(Val::Null) => None,
                Some(v) => Some(as_u64(v)?),
            };
            Ok(Event::Sample(Sample {
                series: as_u64(need("series")?)?,
                seq,
                event_ns: as_i64(need("event_ns")?)?,
                arrival_ns: as_i64(need("arrival_ns")?)?,
                value: as_f64(need("value")?)?,
            }))
        }
        "tick" => Ok(Event::Tick(as_i64(get(&o, "now_ns").ok_or("tick missing now_ns")?)?)),
        "flush" => Ok(Event::Flush),
        "series" => Ok(Event::Series {
            id: as_u64(get(&o, "series").ok_or("series missing id")?)?,
            name: match get(&o, "name") {
                Some(Val::Str(s)) => Some(s.clone()),
                _ => None,
            },
            patch: series_patch(&o)?,
        }),
        "table" => {
            let mut p = TablePatch::default();
            if let Some(v) = get(&o, "version") {
                p.version = Some(as_u64(v)? as u16);
            }
            if let Some(v) = get(&o, "window_ns") {
                p.window_ns = Some(as_i64(v)?);
            }
            if let Some(v) = get(&o, "global_budget") {
                p.global_budget = Some(as_u64(v)?.min(u32::MAX as u64) as u32);
            }
            if let Some(v) = get(&o, "sample_keep") {
                p.sample_keep = Some(as_u64(v)?.min(u32::MAX as u64) as u32);
            }
            if let Some(Val::Bool(b)) = get(&o, "cold_enabled") {
                p.cold_enabled = Some(*b);
            }
            if let Some(v) = get(&o, "cold_valid_until_ns") {
                p.cold_valid_until_ns = Some(as_i64(v)?);
            }
            p.defaults = series_patch(&o)?;
            Ok(Event::Table(p))
        }
        other => Err(format!("unknown event type {other:?}")),
    }
}

// ---------- formatting ----------

pub fn fmt_f64(v: f64) -> String {
    if v.is_nan() {
        "\"NaN\"".into()
    } else if v == f64::INFINITY {
        "\"+Inf\"".into()
    } else if v == f64::NEG_INFINITY {
        "\"-Inf\"".into()
    } else {
        format!("{}", v)
    }
}

pub fn fmt_id(id: u64) -> String {
    if id > (1u64 << 53) {
        format!("\"{}\"", id)
    } else {
        format!("{}", id)
    }
}

pub fn format_sample(s: &Sample) -> String {
    let seq = match s.seq {
        Some(q) => format!(",\"seq\":{}", q),
        None => String::new(),
    };
    format!(
        "{{\"t\":\"sample\",\"series\":{}{},\"event_ns\":{},\"arrival_ns\":{},\"value\":{}}}",
        fmt_id(s.series),
        seq,
        s.event_ns,
        s.arrival_ns,
        fmt_f64(s.value)
    )
}

pub fn format_tick(now_ns: i64) -> String {
    format!("{{\"t\":\"tick\",\"now_ns\":{}}}", now_ns)
}

pub fn format_record(r: &Record) -> String {
    let v = &r.verdict;
    format!(
        "{{\"kind\":\"{}\",\"series\":{},\"first_ns\":{},\"last_ns\":{},\"event_ns\":{},\"count\":{},\
\"value\":{},\"sum\":{},\"min\":{},\"max\":{},\"p50\":{},\"p99\":{},\
\"confidence\":{},\"action\":\"{}\",\"flags\":{},\"suppressed\":{},\"lag_ms\":{},\
\"format_version\":{},\"rung\":{},\"threshold_version\":{}}}",
        r.kind.name(),
        fmt_id(r.series),
        r.first_ns,
        r.last_ns,
        r.event_ns,
        r.count,
        fmt_f64(r.value),
        fmt_f64(r.sum),
        fmt_f64(r.min),
        fmt_f64(r.max),
        fmt_f64(r.p50),
        fmt_f64(r.p99),
        v.confidence,
        v.action.name(),
        v.flags,
        v.suppressed,
        v.lag_ms,
        v.format_version,
        v.rung,
        v.threshold_version
    )
}

pub fn parse_record(line: &str) -> Result<Record, String> {
    let o = parse_object(line)?;
    let g = |k: &str| get(&o, k).ok_or_else(|| format!("record missing {k}"));
    let kind = match g("kind")? {
        Val::Str(s) => match s.as_str() {
            "sample" => RecKind::Sample,
            "run" => RecKind::Run,
            "summary" => RecKind::Summary,
            "missing" => RecKind::Missing,
            k => return Err(format!("bad kind {k}")),
        },
        _ => return Err("bad kind".into()),
    };
    let action = match g("action")? {
        Val::Str(s) => (0..5u8)
            .filter_map(Action::from_u8)
            .find(|a| a.name() == s)
            .ok_or("bad action")?,
        _ => return Err("bad action".into()),
    };
    Ok(Record {
        kind,
        series: as_u64(g("series")?)?,
        first_ns: as_i64(g("first_ns")?)?,
        last_ns: as_i64(g("last_ns")?)?,
        event_ns: as_i64(g("event_ns")?)?,
        count: as_u64(g("count")?)? as u32,
        value: as_f64(g("value")?)?,
        sum: as_f64(g("sum")?)?,
        min: as_f64(g("min")?)?,
        max: as_f64(g("max")?)?,
        p50: as_f64(g("p50")?)?,
        p99: as_f64(g("p99")?)?,
        verdict: Verdict {
            confidence: as_u64(g("confidence")?)? as u8,
            action,
            flags: as_u64(g("flags")?)? as u16,
            suppressed: as_u64(g("suppressed")?)? as u32,
            lag_ms: as_u64(g("lag_ms")?)? as u32,
            format_version: as_u64(g("format_version")?)? as u8,
            rung: as_u64(g("rung")?)? as u8,
            threshold_version: as_u64(g("threshold_version")?)? as u16,
        },
    })
}

/// Replay a whole JSONL input text through a fresh `Core`, returning every
/// output record. End of input flushes pending runs and summaries.
pub fn replay(input: &str, params: Params) -> Result<Vec<Record>, String> {
    let mut core = Core::new(params);
    let mut out = Vec::new();
    replay_into(&mut core, input, &mut |r| out.push(*r))?;
    Ok(out)
}

pub fn replay_into(core: &mut Core, input: &str, sink: &mut dyn FnMut(&Record)) -> Result<(), String> {
    let mut f = |r: &Record| sink(r);
    for (n, line) in input.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match parse_event(line).map_err(|e| format!("line {}: {}", n + 1, e))? {
            Event::Table(p) => core.set_table(&p),
            Event::Series { id, patch, .. } => {
                core.configure_series(id, &patch);
            }
            Event::Sample(s) => {
                core.observe(&s, &mut f);
            }
            Event::Tick(t) => core.tick(t, &mut f),
            Event::Flush => core.flush(&mut f),
        }
    }
    core.flush(&mut f);
    Ok(())
}

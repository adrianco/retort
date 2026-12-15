//! JSON Lines corpus format (ADR 4, SPEC.md §3–4). A tiny dependency-free
//! JSON reader/writer sufficient for flat objects plus arrays.
pub mod json;
use json::Json;
use plausibility_core::*;
use std::fmt::Write as _;

#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Params(Params),
    Config(u64, SeriesConfig),
    Cold { series: u64, flags: u16, valid_until_ns: i64, version: u16 },
    Sample(Sample),
    Tick(i64),
    Flush(i64),
}

pub fn fmt_f64(v: f64) -> String {
    if v.is_nan() { "\"NaN\"".into() } else if v == f64::INFINITY { "\"+Inf\"".into() } else if v == f64::NEG_INFINITY { "\"-Inf\"".into() } else {
        let s = format!("{:?}", v); // shortest round-trip, may use exponent
        s
    }
}

fn cfg_fields(s: &mut String, c: &SeriesConfig) {
    write!(s, ",\"interval_ns\":{},\"max_lag_ns\":{},\"min\":{},\"max\":{},\"max_step\":{},\"counter\":{},\"budget\":{}",
        c.interval_ns, c.max_lag_ns, fmt_f64(c.min), fmt_f64(c.max), fmt_f64(c.max_step), c.counter, c.budget).unwrap();
}

pub fn write_input(i: &Input) -> String {
    let mut s = String::new();
    match i {
        Input::Params(p) => {
            write!(s, "{{\"t\":\"params\",\"window_ns\":{},\"global_budget\":{},\"max_series\":{},\"sample_keep\":{},\"stale_factor\":{},\"infrequent_factor\":{},\"cold_enabled\":{}",
                p.window_ns, p.global_budget, p.max_series, p.sample_keep, p.stale_factor, p.infrequent_factor, p.cold_enabled).unwrap();
            cfg_fields(&mut s, &p.default_config);
            s.push('}');
        }
        Input::Config(id, c) => { write!(s, "{{\"t\":\"config\",\"series\":\"{}\"", id).unwrap(); cfg_fields(&mut s, c); s.push('}'); }
        Input::Cold { series, flags, valid_until_ns, version } => {
            write!(s, "{{\"t\":\"cold\",\"series\":\"{}\",\"flags\":{},\"valid_until_ns\":{},\"version\":{}}}", series, flags, valid_until_ns, version).unwrap();
        }
        Input::Sample(x) => {
            write!(s, "{{\"t\":\"sample\",\"series\":\"{}\",\"event_ns\":{},\"arrival_ns\":{},\"seq\":{},\"value\":{}}}", x.series, x.event_ns, x.arrival_ns, x.seq, fmt_f64(x.value)).unwrap();
        }
        Input::Tick(t) => { write!(s, "{{\"t\":\"tick\",\"now_ns\":{}}}", t).unwrap(); }
        Input::Flush(t) => { write!(s, "{{\"t\":\"flush\",\"now_ns\":{}}}", t).unwrap(); }
    }
    s
}

fn get_cfg(o: &Json, d: &SeriesConfig) -> Result<SeriesConfig, String> {
    Ok(SeriesConfig {
        interval_ns: o.opt_i64("interval_ns")?.unwrap_or(d.interval_ns),
        max_lag_ns: o.opt_i64("max_lag_ns")?.unwrap_or(d.max_lag_ns),
        min: o.opt_f64("min")?.unwrap_or(d.min),
        max: o.opt_f64("max")?.unwrap_or(d.max),
        max_step: o.opt_f64("max_step")?.unwrap_or(d.max_step),
        counter: o.opt_bool("counter")?.unwrap_or(d.counter),
        budget: o.opt_u64("budget")?.map(|v| v as u32).unwrap_or(d.budget),
    })
}

/// Parse one input line. `defaults` supplies the default series config.
pub fn parse_input(line: &str, defaults: &SeriesConfig) -> Result<Input, String> {
    let o = json::parse(line)?;
    let t = o.get("t").and_then(|v| v.as_str()).ok_or("missing t")?;
    Ok(match t {
        "params" => {
            let d = Params::default();
            Input::Params(Params {
                window_ns: o.opt_i64("window_ns")?.unwrap_or(d.window_ns),
                global_budget: o.opt_u64("global_budget")?.map(|v| v as u32).unwrap_or(d.global_budget),
                max_series: o.opt_u64("max_series")?.map(|v| v as u32).unwrap_or(d.max_series),
                sample_keep: o.opt_u64("sample_keep")?.map(|v| v as u32).unwrap_or(d.sample_keep),
                stale_factor: o.opt_u64("stale_factor")?.map(|v| v as u32).unwrap_or(d.stale_factor),
                infrequent_factor: o.opt_u64("infrequent_factor")?.map(|v| v as u32).unwrap_or(d.infrequent_factor),
                cold_enabled: o.opt_bool("cold_enabled")?.unwrap_or(d.cold_enabled),
                default_config: get_cfg(&o, &d.default_config)?,
            })
        }
        "config" => Input::Config(o.req_u64("series")?, get_cfg(&o, defaults)?),
        "cold" => Input::Cold { series: o.req_u64("series")?, flags: o.req_u64("flags")? as u16, valid_until_ns: o.req_i64("valid_until_ns")?, version: o.opt_u64("version")?.unwrap_or(0) as u16 },
        "sample" => Input::Sample(Sample { series: o.req_u64("series")?, event_ns: o.req_i64("event_ns")?, arrival_ns: o.req_i64("arrival_ns")?, seq: o.opt_u64("seq")?.unwrap_or(0), value: o.req_f64("value")? }),
        "tick" => Input::Tick(o.req_i64("now_ns")?),
        "flush" => Input::Flush(o.req_i64("now_ns")?),
        _ => return Err(format!("unknown record type {t}")),
    })
}

pub fn write_output(o: &Output) -> String {
    let v = &o.verdict;
    format!("{{\"series\":\"{}\",\"kind\":\"{}\",\"time_ns\":{},\"first_ns\":{},\"last_ns\":{},\"value\":{},\"count\":{},\"sum\":{},\"min\":{},\"max\":{},\"confidence\":{},\"flags\":{},\"action\":\"{}\",\"suppressed\":{},\"lag_ms\":{},\"rung\":\"{}\",\"format_version\":{},\"threshold_version\":{}}}",
        o.series, o.kind.name(), o.time_ns, o.first_ns, o.last_ns, fmt_f64(o.value), o.count, fmt_f64(o.sum), fmt_f64(o.min), fmt_f64(o.max),
        v.confidence, v.flags, v.action.name(), v.suppressed, v.lag_ms, v.rung.name(), v.format_version, v.threshold_version)
}

pub fn parse_output(line: &str) -> Result<Output, String> {
    let o = json::parse(line)?;
    let s = |k: &str| o.get(k).and_then(|v| v.as_str()).ok_or(format!("missing {k}"));
    Ok(Output {
        series: o.req_u64("series")?,
        kind: Kind::from_name(s("kind")?).ok_or("bad kind")?,
        time_ns: o.req_i64("time_ns")?, first_ns: o.req_i64("first_ns")?, last_ns: o.req_i64("last_ns")?,
        value: o.req_f64("value")?, count: o.req_u64("count")? as u32, sum: o.req_f64("sum")?, min: o.req_f64("min")?, max: o.req_f64("max")?,
        verdict: Verdict {
            confidence: o.req_u64("confidence")? as u8,
            flags: o.req_u64("flags")? as u16,
            action: Action::from_name(s("action")?).ok_or("bad action")?,
            suppressed: o.req_u64("suppressed")? as u32,
            lag_ms: o.req_u64("lag_ms")? as u32,
            rung: Rung::from_name(s("rung")?).ok_or("bad rung")?,
            format_version: o.req_u64("format_version")? as u8,
            threshold_version: o.req_u64("threshold_version")? as u16,
        },
    })
}

fn feq(a: f64, b: f64) -> bool { (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits() }

/// Field-by-field equality, floats by bit pattern with all NaNs equal.
pub fn outputs_equal(a: &Output, b: &Output) -> bool {
    a.series == b.series && a.kind == b.kind && a.time_ns == b.time_ns && a.first_ns == b.first_ns && a.last_ns == b.last_ns
        && feq(a.value, b.value) && a.count == b.count && feq(a.sum, b.sum) && feq(a.min, b.min) && feq(a.max, b.max) && a.verdict == b.verdict
}

/// Run a stream of input lines through a fresh filter.
pub fn run_stream<'a, I: IntoIterator<Item = &'a Input>>(inputs: I) -> Vec<Output> {
    let mut filter: Option<Filter> = None;
    let mut out = Vec::new();
    for inp in inputs {
        if let Input::Params(p) = inp { filter = Some(Filter::new(*p)); continue; }
        let f = filter.get_or_insert_with(|| Filter::new(Params::default()));
        let mut sink = |o: &Output| out.push(*o);
        match inp {
            Input::Params(_) => unreachable!(),
            Input::Config(id, c) => { f.configure(*id, *c); }
            Input::Cold { series, flags, valid_until_ns, version } => { f.set_cold(*series, *flags, *valid_until_ns, *version); }
            Input::Sample(s) => f.observe(s, &mut sink),
            Input::Tick(t) => f.tick(*t, &mut sink),
            Input::Flush(t) => f.flush(*t, &mut sink),
        }
    }
    out
}

/// Parse a whole JSONL text of inputs, tracking defaults from `params`.
pub fn parse_inputs(text: &str) -> Result<Vec<Input>, String> {
    let mut defaults = SeriesConfig::default();
    let mut v = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() { continue; }
        let i = parse_input(line, &defaults).map_err(|e| format!("line {}: {e}", n + 1))?;
        if let Input::Params(p) = &i { defaults = p.default_config; }
        v.push(i);
    }
    Ok(v)
}

pub fn parse_outputs(text: &str) -> Result<Vec<Output>, String> {
    text.lines().filter(|l| !l.trim().is_empty()).enumerate().map(|(n, l)| parse_output(l).map_err(|e| format!("line {}: {e}", n + 1))).collect()
}

/// Compare two output lists; returns the first mismatch description.
pub fn compare(expected: &[Output], actual: &[Output]) -> Result<(), String> {
    for (i, (e, a)) in expected.iter().zip(actual).enumerate() {
        if !outputs_equal(e, a) { return Err(format!("record {i} differs:\n expected {}\n actual   {}", write_output(e), write_output(a))); }
    }
    if expected.len() != actual.len() { return Err(format!("record count differs: expected {} actual {}", expected.len(), actual.len())); }
    Ok(())
}

/// SHA-256 (for the corpus manifest), dependency-free.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
        0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
        0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
        0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2];
    let mut h: [u32; 8] = [0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19];
    let mut msg = data.to_vec();
    let bitlen = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 { msg.push(0); }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 { w[i] = u32::from_be_bytes([chunk[4*i], chunk[4*i+1], chunk[4*i+2], chunk[4*i+3]]); }
        for i in 16..64 {
            let s0 = w[i-15].rotate_right(7) ^ w[i-15].rotate_right(18) ^ (w[i-15] >> 3);
            let s1 = w[i-2].rotate_right(17) ^ w[i-2].rotate_right(19) ^ (w[i-2] >> 10);
            w[i] = w[i-16].wrapping_add(s0).wrapping_add(w[i-7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 { h[i] = h[i].wrapping_add(v[i]); }
    }
    h.iter().map(|x| format!("{:08x}", x)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sha256_known() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }
    #[test]
    fn input_roundtrip() {
        let d = SeriesConfig::default();
        let inputs = vec![
            Input::Params(Params::default()),
            Input::Config(18446744073709551615, SeriesConfig { counter: true, max_step: 0.1, ..d }),
            Input::Cold { series: 3, flags: 2, valid_until_ns: -5, version: 9 },
            Input::Sample(Sample { series: 1, event_ns: -1, arrival_ns: 2, seq: 3, value: f64::NAN }),
            Input::Sample(Sample { series: 1, event_ns: -1, arrival_ns: 2, seq: 3, value: f64::NEG_INFINITY }),
            Input::Sample(Sample { series: 1, event_ns: -1, arrival_ns: 2, seq: 3, value: 1e-310 }),
            Input::Tick(5), Input::Flush(6),
        ];
        for i in &inputs {
            let line = write_input(i);
            let back = parse_input(&line, &d).unwrap();
            match (i, &back) {
                (Input::Sample(a), Input::Sample(b)) => assert!(a.value.to_bits() == b.value.to_bits() || (a.value.is_nan() && b.value.is_nan())),
                _ => assert_eq!(i, &back, "{line}"),
            }
        }
    }
    #[test]
    fn output_roundtrip() {
        let o = Output { series: 7, kind: Kind::Summary, time_ns: 1, first_ns: 0, last_ns: 1, value: 0.1, count: 3, sum: 1e300, min: -0.0, max: f64::NAN,
            verdict: Verdict { confidence: 3, action: Action::Summarise, flags: 0x800, suppressed: 2, lag_ms: 4, format_version: 1, rung: Rung::Summarise, threshold_version: 2 } };
        let back = parse_output(&write_output(&o)).unwrap();
        assert!(outputs_equal(&o, &back));
        assert!(back.min.is_sign_negative());
    }
}

//! Minimal JSON parser: objects, arrays, strings, numbers (kept as text so
//! integers above 2^53 and floats both round correctly), booleans, null.
#[derive(Clone, Debug, PartialEq)]
pub enum Json { Null, Bool(bool), Num(String), Str(String), Arr(Vec<Json>), Obj(Vec<(String, Json)>) }

impl Json {
    pub fn get(&self, k: &str) -> Option<&Json> {
        if let Json::Obj(v) = self { v.iter().find(|(kk, _)| kk == k).map(|(_, v)| v) } else { None }
    }
    pub fn as_str(&self) -> Option<&str> { if let Json::Str(s) = self { Some(s) } else { None } }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(n) => n.parse().ok(),
            Json::Str(s) => match s.as_str() { "NaN" => Some(f64::NAN), "+Inf" | "Inf" => Some(f64::INFINITY), "-Inf" => Some(f64::NEG_INFINITY), _ => s.parse().ok() },
            _ => None,
        }
    }
    pub fn as_i64(&self) -> Option<i64> { match self { Json::Num(n) | Json::Str(n) => n.parse().ok(), _ => None } }
    pub fn as_u64(&self) -> Option<u64> { match self { Json::Num(n) | Json::Str(n) => n.parse().ok(), _ => None } }
    pub fn as_bool(&self) -> Option<bool> { if let Json::Bool(b) = self { Some(*b) } else { None } }
    pub fn as_arr(&self) -> Option<&[Json]> { if let Json::Arr(a) = self { Some(a) } else { None } }
    fn opt<T>(&self, k: &str, f: impl Fn(&Json) -> Option<T>) -> Result<Option<T>, String> {
        match self.get(k) { None | Some(Json::Null) => Ok(None), Some(v) => f(v).map(Some).ok_or(format!("bad field {k}")) }
    }
    pub fn opt_i64(&self, k: &str) -> Result<Option<i64>, String> { self.opt(k, Json::as_i64) }
    pub fn opt_u64(&self, k: &str) -> Result<Option<u64>, String> { self.opt(k, Json::as_u64) }
    pub fn opt_f64(&self, k: &str) -> Result<Option<f64>, String> { self.opt(k, Json::as_f64) }
    pub fn opt_bool(&self, k: &str) -> Result<Option<bool>, String> { self.opt(k, Json::as_bool) }
    pub fn req_i64(&self, k: &str) -> Result<i64, String> { self.opt_i64(k)?.ok_or(format!("missing {k}")) }
    pub fn req_u64(&self, k: &str) -> Result<u64, String> { self.opt_u64(k)?.ok_or(format!("missing {k}")) }
    pub fn req_f64(&self, k: &str) -> Result<f64, String> { self.opt_f64(k)?.ok_or(format!("missing {k}")) }
}

pub fn parse(s: &str) -> Result<Json, String> {
    let b = s.as_bytes();
    let mut i = 0;
    let v = value(b, &mut i)?;
    ws(b, &mut i);
    if i != b.len() { return Err(format!("trailing data at {i}")); }
    Ok(v)
}

fn ws(b: &[u8], i: &mut usize) { while *i < b.len() && matches!(b[*i], b' ' | b'\t' | b'\n' | b'\r') { *i += 1; } }

fn value(b: &[u8], i: &mut usize) -> Result<Json, String> {
    ws(b, i);
    if *i >= b.len() { return Err("unexpected end".into()); }
    match b[*i] {
        b'{' => {
            *i += 1; let mut v = Vec::new();
            ws(b, i);
            if *i < b.len() && b[*i] == b'}' { *i += 1; return Ok(Json::Obj(v)); }
            loop {
                ws(b, i);
                let k = string(b, i)?;
                ws(b, i);
                if *i >= b.len() || b[*i] != b':' { return Err("expected :".into()); }
                *i += 1;
                v.push((k, value(b, i)?));
                ws(b, i);
                match b.get(*i) { Some(b',') => *i += 1, Some(b'}') => { *i += 1; return Ok(Json::Obj(v)); } _ => return Err("expected , or }".into()) }
            }
        }
        b'[' => {
            *i += 1; let mut v = Vec::new();
            ws(b, i);
            if *i < b.len() && b[*i] == b']' { *i += 1; return Ok(Json::Arr(v)); }
            loop {
                v.push(value(b, i)?);
                ws(b, i);
                match b.get(*i) { Some(b',') => *i += 1, Some(b']') => { *i += 1; return Ok(Json::Arr(v)); } _ => return Err("expected , or ]".into()) }
            }
        }
        b'"' => Ok(Json::Str(string(b, i)?)),
        b't' if b[*i..].starts_with(b"true") => { *i += 4; Ok(Json::Bool(true)) }
        b'f' if b[*i..].starts_with(b"false") => { *i += 5; Ok(Json::Bool(false)) }
        b'n' if b[*i..].starts_with(b"null") => { *i += 4; Ok(Json::Null) }
        _ => {
            let st = *i;
            while *i < b.len() && matches!(b[*i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') { *i += 1; }
            if st == *i { return Err(format!("unexpected char at {st}")); }
            Ok(Json::Num(String::from_utf8_lossy(&b[st..*i]).into_owned()))
        }
    }
}

fn string(b: &[u8], i: &mut usize) -> Result<String, String> {
    if b.get(*i) != Some(&b'"') { return Err("expected string".into()); }
    *i += 1;
    let mut out = Vec::new();
    while *i < b.len() {
        let c = b[*i]; *i += 1;
        match c {
            b'"' => return String::from_utf8(out).map_err(|e| e.to_string()),
            b'\\' => {
                let e = *b.get(*i).ok_or("bad escape")?; *i += 1;
                match e {
                    b'n' => out.push(b'\n'), b't' => out.push(b'\t'), b'r' => out.push(b'\r'),
                    b'u' => {
                        let h = std::str::from_utf8(b.get(*i..*i + 4).ok_or("bad \\u")?).map_err(|e| e.to_string())?;
                        let cp = u32::from_str_radix(h, 16).map_err(|e| e.to_string())?; *i += 4;
                        let ch = char::from_u32(cp).unwrap_or('\u{FFFD}');
                        let mut buf = [0u8; 4]; out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                    }
                    other => out.push(other),
                }
            }
            _ => out.push(c),
        }
    }
    Err("unterminated string".into())
}

/// Escape a string for JSON output.
pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c { '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"), '\n' => o.push_str("\\n"), c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)), c => o.push(c) }
    }
    o.push('"');
    o
}

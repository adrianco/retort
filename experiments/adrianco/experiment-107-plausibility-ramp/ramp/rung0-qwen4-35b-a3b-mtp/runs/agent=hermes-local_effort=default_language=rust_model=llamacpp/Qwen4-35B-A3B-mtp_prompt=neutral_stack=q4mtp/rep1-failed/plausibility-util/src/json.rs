//! Dependency-free JSON value model, strict parser and canonical serializer.
//!
//! Used by the corpus tooling, the simulator's I/O and the cold/control paths.
//! NOT part of the hot path.
//!
//! Number handling follows SPEC.md §9: a reader must round any number form to
//! the nearest double. Rust's `str::parse::<f64>()` is correctly rounded
//! (Ryu), so numbers are parsed directly from their text. Special floats are
//! carried as the JSON strings `"NaN"`, `"+Inf"`, `"-Inf"`.

use std::fmt::Write as _;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    I64(i64),
    U64(u64),
    F64(f64),
    Str(String),
    Array(Vec<Json>),
    /// Object preserving insertion order (deterministic serialisation).
    Object(Vec<(String, Json)>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct JsonError {
    pub msg: String,
    pub offset: usize,
}

impl Json {
    pub fn get<'a>(&'a self, key: &str) -> Option<&'a Json> {
        match self {
            Json::Object(kv) => kv.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    /// Coerce to i64, accepting I64/U64 (in range) and decimal strings.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Json::I64(v) => Some(*v),
            Json::U64(v) => i64::try_from(*v).ok(),
            Json::Str(s) => s.trim().parse::<i64>().ok(),
            Json::F64(v) if v.fract() == 0.0 && v.abs() < 9.22e18 => Some(*v as i64),
            _ => None,
        }
    }

    /// Coerce to u64, accepting U64/I64 (non-negative) and decimal strings.
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Json::U64(v) => Some(*v),
            Json::I64(v) if *v >= 0 => Some(*v as u64),
            Json::Str(s) => s.trim().parse::<u64>().ok(),
            _ => None,
        }
    }

    /// Coerce to f64 per SPEC.md §9: JSON numbers round correctly, and the
    /// special strings "NaN", "+Inf", "-Inf" (also accepting "Inf", "infinity")
    /// map to the corresponding doubles.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::F64(v) => Some(*v),
            Json::I64(v) => Some(*v as f64),
            Json::U64(v) => Some(*v as f64),
            Json::Str(s) => match s.as_str() {
                "NaN" | "nan" => Some(f64::NAN),
                "+Inf" | "Inf" | "inf" | "+inf" | "infinity" => Some(f64::INFINITY),
                "-Inf" | "-inf" | "-infinity" => Some(f64::NEG_INFINITY),
                _ => s.trim().parse::<f64>().ok(),
            },
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            Json::Str(s) => match s.as_str() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(a) => Some(a),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Json::Null)
    }

    pub fn set(&mut self, key: &str, value: Json) {
        if let Json::Object(kv) = self {
            if let Some(slot) = kv.iter_mut().find(|(k, _)| k == key) {
                slot.1 = value;
                return;
            }
            kv.push((key.to_string(), value));
        }
    }

    /// Canonical compact serialisation (SPEC.md §9: no whitespace).
    pub fn to_string_canonical(&self) -> String {
        let mut s = String::new();
        write_json(&mut s, self);
        s
    }
}

fn write_json(out: &mut String, v: &Json) {
    match v {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::I64(n) => {
            let _ = write!(out, "{n}");
        }
        Json::U64(n) => {
            let _ = write!(out, "{n}");
        }
        Json::F64(x) => write_f64(out, *x),
        Json::Str(s) => write_str(out, s),
        Json::Array(a) => {
            out.push('[');
            for (i, item) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_json(out, item);
            }
            out.push(']');
        }
        Json::Object(kv) => {
            out.push('{');
            for (i, (k, val)) in kv.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_str(out, k);
                out.push(':');
                write_json(out, val);
            }
            out.push('}');
        }
    }
}

fn write_f64(out: &mut String, x: f64) {
    if x.is_nan() {
        write_str(out, "NaN");
    } else if x == f64::INFINITY {
        write_str(out, "+Inf");
    } else if x == f64::NEG_INFINITY {
        write_str(out, "-Inf");
    } else {
        // Shortest round-trip representation; ensure a decimal point or
        // exponent so it re-parses as a float, not an integer.
        let mut buf = format!("{x}");
        if !buf.contains('.') && !buf.contains('e') && !buf.contains('E') {
            buf.push_str(".0");
        }
        out.push_str(&buf);
    }
}

fn write_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

pub fn parse(input: &str) -> Result<Json, JsonError> {
    let b = input.as_bytes();
    let mut p = Parser { b, i: 0 };
    p.ws();
    let v = p.value()?;
    p.ws();
    if p.i != b.len() {
        return Err(p.err("trailing characters"));
    }
    Ok(v)
}

/// Parse a JSON Lines document: one JSON value per line, blank lines skipped.
pub fn parse_lines(input: &str) -> Result<Vec<Json>, JsonError> {
    let mut out = Vec::new();
    for (ln, line) in input.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        match parse(line) {
            Ok(v) => out.push(v),
            Err(e) => {
                return Err(JsonError {
                    msg: format!("line {}: {}", ln + 1, e.msg),
                    offset: e.offset,
                })
            }
        }
    }
    Ok(out)
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Parser<'a> {
    fn err(&self, msg: &str) -> JsonError {
        JsonError {
            msg: msg.to_string(),
            offset: self.i,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let c = self.peek();
        if c.is_some() {
            self.i += 1;
        }
        c
    }

    fn eat(&mut self, c: u8) -> Result<(), JsonError> {
        if self.peek() == Some(c) {
            self.i += 1;
            Ok(())
        } else {
            Err(self.err(&format!("expected '{}'", c as char)))
        }
    }

    fn ws(&mut self) {
        while matches!(
            self.peek(),
            Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r')
        ) {
            self.i += 1;
        }
    }

    fn value(&mut self) -> Result<Json, JsonError> {
        match self.peek() {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b't') => {
                self.literal("true")?;
                Ok(Json::Bool(true))
            }
            Some(b'f') => {
                self.literal("false")?;
                Ok(Json::Bool(false))
            }
            Some(b'n') => {
                self.literal("null")?;
                Ok(Json::Null)
            }
            Some(c) if c == b'-' || c.is_ascii_digit() => self.number(),
            _ => Err(self.err("unexpected character")),
        }
    }

    fn literal(&mut self, lit: &str) -> Result<(), JsonError> {
        for &c in lit.as_bytes() {
            if self.bump() != Some(c) {
                return Err(self.err("invalid literal"));
            }
        }
        Ok(())
    }

    fn object(&mut self) -> Result<Json, JsonError> {
        self.eat(b'{')?;
        let mut kv: Vec<(String, Json)> = Vec::new();
        self.ws();
        if self.peek() == Some(b'}') {
            self.bump();
            return Ok(Json::Object(kv));
        }
        loop {
            self.ws();
            let key = self.string()?;
            self.ws();
            self.eat(b':')?;
            self.ws();
            let val = self.value()?;
            if let Some(slot) = kv.iter_mut().find(|(k, _)| *k == key) {
                slot.1 = val;
            } else {
                kv.push((key, val));
            }
            self.ws();
            match self.peek() {
                Some(b',') => {
                    self.bump();
                }
                Some(b'}') => {
                    self.bump();
                    break;
                }
                _ => return Err(self.err("expected ',' or '}'")),
            }
        }
        Ok(Json::Object(kv))
    }

    fn array(&mut self) -> Result<Json, JsonError> {
        self.eat(b'[')?;
        let mut a = Vec::new();
        self.ws();
        if self.peek() == Some(b']') {
            self.bump();
            return Ok(Json::Array(a));
        }
        loop {
            self.ws();
            a.push(self.value()?);
            self.ws();
            match self.peek() {
                Some(b',') => {
                    self.bump();
                }
                Some(b']') => {
                    self.bump();
                    break;
                }
                _ => return Err(self.err("expected ',' or ']'")),
            }
        }
        Ok(Json::Array(a))
    }

    fn string(&mut self) -> Result<String, JsonError> {
        self.eat(b'"')?;
        let mut s = String::new();
        loop {
            let c = match self.bump() {
                Some(c) => c,
                None => return Err(self.err("unterminated string")),
            };
            match c {
                b'"' => break,
                b'\\' => {
                    let e = match self.bump() {
                        Some(e) => e,
                        None => return Err(self.err("unterminated escape")),
                    };
                    match e {
                        b'"' => s.push('"'),
                        b'\\' => s.push('\\'),
                        b'/' => s.push('/'),
                        b'b' => s.push('\u{08}'),
                        b'f' => s.push('\u{0c}'),
                        b'n' => s.push('\n'),
                        b'r' => s.push('\r'),
                        b't' => s.push('\t'),
                        b'u' => {
                            let cp = self.hex4()?;
                            if (0xD800..0xDC00).contains(&cp) {
                                // high surrogate; expect a low surrogate
                                if self.bump() != Some(b'\\') || self.bump() != Some(b'u') {
                                    return Err(self.err("bad surrogate pair"));
                                }
                                let lo = self.hex4()?;
                                if !(0xDC00..0xE000).contains(&lo) {
                                    return Err(self.err("bad surrogate pair"));
                                }
                                let combined = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                                if let Some(ch) = char::from_u32(combined) {
                                    s.push(ch);
                                }
                            } else if let Some(ch) = char::from_u32(cp) {
                                s.push(ch);
                            }
                        }
                        _ => return Err(self.err("invalid escape")),
                    }
                }
                c if c < 0x80 => s.push(c as char),
                _ => {
                    // invalid: multi-byte UTF-8 not allowed raw in strict JSON
                    // strings per the encoder, but be lenient on read.
                    self.i -= 1;
                    let start = self.i;
                    // consume the UTF-8 sequence
                    let len = utf8_len(self.b[start]);
                    self.i = (start + len).min(self.b.len());
                    if let Ok(chunk) = std::str::from_utf8(&self.b[start..self.i]) {
                        s.push_str(chunk);
                    }
                }
            }
        }
        Ok(s)
    }

    fn hex4(&mut self) -> Result<u32, JsonError> {
        let mut v: u32 = 0;
        for _ in 0..4 {
            let c = self.bump().ok_or_else(|| self.err("short \\u"))?;
            let d = (c as char)
                .to_digit(16)
                .ok_or_else(|| self.err("bad \\u hex"))?;
            v = v * 16 + d;
        }
        Ok(v)
    }

    fn number(&mut self) -> Result<Json, JsonError> {
        let start = self.i;
        if self.peek() == Some(b'-') {
            self.bump();
        }
        // integer part
        match self.peek() {
            Some(b'0') => {
                self.bump();
            }
            Some(c) if c.is_ascii_digit() => {
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    self.bump();
                }
            }
            _ => return Err(self.err("invalid number")),
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.bump();
            if !matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                return Err(self.err("invalid fraction"));
            }
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.bump();
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            is_float = true;
            self.bump();
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.bump();
            }
            if !matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                return Err(self.err("invalid exponent"));
            }
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.bump();
            }
        }
        let text =
            std::str::from_utf8(&self.b[start..self.i]).map_err(|_| self.err("non-utf8 number"))?;
        if !is_float {
            if let Ok(v) = text.parse::<i64>() {
                return Ok(Json::I64(v));
            }
            if let Ok(v) = text.parse::<u64>() {
                return Ok(Json::U64(v));
            }
        }
        let f = text
            .parse::<f64>()
            .map_err(|_| self.err("number out of range"))?;
        Ok(Json::F64(f))
    }
}

fn utf8_len(b: u8) -> usize {
    if b < 0x80 {
        1
    } else if b >> 5 == 0b110 {
        2
    } else if b >> 4 == 0b1110 {
        3
    } else if b >> 3 == 0b11110 {
        4
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_primitives() {
        // Canonical text round-trips for inputs already in canonical form.
        for s in ["null", "true", "false", "0", "-5", "42", "1.5", "-250.0"] {
            let v = parse(s).unwrap();
            assert_eq!(v.to_string_canonical(), s, "for {s}");
        }
    }

    #[test]
    fn exponent_notation_preserves_value() {
        // -0.25e3 canonicalises to -250.0; the *value* must be preserved.
        let v = parse("-0.25e3").unwrap();
        assert_eq!(v.as_f64().unwrap().to_bits(), (-250.0f64).to_bits());
        assert_eq!(v.to_string_canonical(), "-250.0");
        // re-parsing the canonical form yields the identical double
        let v2 = parse(&v.to_string_canonical()).unwrap();
        assert_eq!(
            v2.as_f64().unwrap().to_bits(),
            v.as_f64().unwrap().to_bits()
        );
    }

    #[test]
    fn float_gets_decimal_point() {
        assert_eq!(Json::F64(1.0).to_string_canonical(), "1.0");
        assert_eq!(Json::F64(2.5).to_string_canonical(), "2.5");
        assert_eq!(Json::F64(f64::NAN).to_string_canonical(), "\"NaN\"");
        assert_eq!(Json::F64(f64::INFINITY).to_string_canonical(), "\"+Inf\"");
        assert_eq!(
            Json::F64(f64::NEG_INFINITY).to_string_canonical(),
            "\"-Inf\""
        );
    }

    #[test]
    fn special_strings_coerce() {
        assert!(parse("\"NaN\"").unwrap().as_f64().unwrap().is_nan());
        assert_eq!(parse("\"+Inf\"").unwrap().as_f64(), Some(f64::INFINITY));
        assert_eq!(parse("\"-Inf\"").unwrap().as_f64(), Some(f64::NEG_INFINITY));
        assert_eq!(parse("1.5").unwrap().as_f64(), Some(1.5));
    }

    #[test]
    fn object_and_array() {
        let v = parse(r#"{"a":1,"b":[true,null,"x"],"c":{"d":2}}"#).unwrap();
        assert_eq!(v.get("a").unwrap().as_i64(), Some(1));
        assert_eq!(v.get("b").unwrap().as_array().unwrap().len(), 3);
        assert_eq!(v.get("c").unwrap().get("d").unwrap().as_i64(), Some(2));
        assert_eq!(
            v.to_string_canonical(),
            r#"{"a":1,"b":[true,null,"x"],"c":{"d":2}}"#
        );
    }

    #[test]
    fn big_u64_series_id() {
        let v = parse("18446744073709551615").unwrap();
        assert_eq!(v.as_u64(), Some(u64::MAX));
        // as a string too
        let v2 = parse("\"18446744073709551615\"").unwrap();
        assert_eq!(v2.as_u64(), Some(u64::MAX));
    }

    #[test]
    fn escapes_and_surrogates() {
        let v = parse(r#""a\nb\u00e9\ud83d\ude00""#).unwrap();
        assert_eq!(v.as_str().unwrap(), "a\nb\u{e9}\u{1f600}");
    }

    #[test]
    fn correct_double_rounding() {
        // 0.1 must round to the nearest double, matching Rust/Go/Lean.
        let v = parse("0.1").unwrap();
        assert_eq!(v.as_f64().unwrap(), 0.1f64);
        assert_eq!(v.as_f64().unwrap().to_bits(), 0.1f64.to_bits());
        // a value needing full precision
        let v = parse("1.7976931348623157e308").unwrap();
        assert_eq!(v.as_f64().unwrap(), f64::MAX);
    }

    #[test]
    fn lines() {
        let doc = "{\"a\":1}\n\n{\"a\":2}\n";
        let vs = parse_lines(doc).unwrap();
        assert_eq!(vs.len(), 2);
        assert_eq!(vs[0].get("a").unwrap().as_i64(), Some(1));
        assert_eq!(vs[1].get("a").unwrap().as_i64(), Some(2));
    }

    #[test]
    fn rejects_trailing() {
        assert!(parse("1 2").is_err());
        assert!(parse("{bad}").is_err());
    }
}

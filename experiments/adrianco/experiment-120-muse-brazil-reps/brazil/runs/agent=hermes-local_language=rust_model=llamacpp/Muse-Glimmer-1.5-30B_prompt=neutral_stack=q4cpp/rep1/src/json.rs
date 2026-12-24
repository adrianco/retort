//! Minimal JSON value, parser and serializer (no external crates).

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(String), // raw literal, preserved
    String(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

impl Json {
    pub fn obj() -> Json {
        Json::Object(BTreeMap::new())
    }
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(m) => m.get(key),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::String(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Json::Number(n) => n
                .parse::<i64>()
                .ok()
                .or_else(|| n.parse::<f64>().ok().map(|f| f as i64)),
            Json::String(s) => s.parse::<i64>().ok(),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Number(n) => n.parse::<f64>().ok(),
            Json::String(s) => s.parse::<f64>().ok(),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn is_truthy(&self) -> bool {
        !matches!(self, Json::Null)
    }
    pub fn arr(&self) -> Option<&[Json]> {
        match self {
            Json::Array(a) => Some(a),
            _ => None,
        }
    }
    pub fn push(&mut self, key: impl Into<String>, val: Json) {
        if let Json::Object(m) = self {
            m.insert(key.into(), val);
        }
    }
}

pub fn parse(text: &str) -> Result<Json, String> {
    let mut p = Parser {
        chars: text.chars().peekable(),
    };
    let v = p.value()?;
    p.skip_ws();
    if p.chars.peek().is_some() {
        return Err("trailing characters after JSON value".into());
    }
    Ok(v)
}

pub fn stringify(v: &Json) -> String {
    let mut out = String::new();
    write_value(v, &mut out);
    out
}

fn escape_into(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_value(v: &Json, out: &mut String) {
    match v {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Number(n) => out.push_str(n),
        Json::String(s) => escape_into(s, out),
        Json::Array(a) => {
            out.push('[');
            for (i, item) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(item, out);
            }
            out.push(']');
        }
        Json::Object(m) => {
            out.push('{');
            for (i, (k, val)) in m.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                escape_into(k, out);
                out.push(':');
                write_value(val, out);
            }
            out.push('}');
        }
    }
}

struct Parser<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
}

impl<'a> Parser<'a> {
    fn skip_ws(&mut self) {
        while matches!(self.chars.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.chars.next();
        }
    }
    fn value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        match self.chars.peek() {
            Some('{') => self.object(),
            Some('[') => self.array(),
            Some('"') => Ok(Json::String(self.string()?)),
            Some('t') => {
                self.literal("true")?;
                Ok(Json::Bool(true))
            }
            Some('f') => {
                self.literal("false")?;
                Ok(Json::Bool(false))
            }
            Some('n') => {
                self.literal("null")?;
                Ok(Json::Null)
            }
            Some(c) if *c == '-' || c.is_ascii_digit() => self.number(),
            Some(c) => Err(format!("unexpected character {c:?}")),
            None => Err("unexpected end of input".into()),
        }
    }
    fn literal(&mut self, lit: &str) -> Result<(), String> {
        for expected in lit.chars() {
            match self.chars.next() {
                Some(c) if c == expected => {}
                _ => return Err(format!("invalid literal, expected {lit}")),
            }
        }
        Ok(())
    }
    fn number(&mut self) -> Result<Json, String> {
        let mut s = String::new();
        while let Some(c) = self.chars.peek() {
            if c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E') {
                s.push(self.chars.next().unwrap());
            } else {
                break;
            }
        }
        if s.is_empty() {
            return Err("invalid number".into());
        }
        Ok(Json::Number(s))
    }
    fn string(&mut self) -> Result<String, String> {
        if self.chars.next() != Some('"') {
            return Err("expected string".into());
        }
        let mut out = String::new();
        loop {
            match self.chars.next() {
                Some('"') => return Ok(out),
                Some('\\') => match self.chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('/') => out.push('/'),
                    Some('b') => out.push('\u{0008}'),
                    Some('f') => out.push('\u{000c}'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('u') => {
                        let mut code = 0u32;
                        for _ in 0..4 {
                            let c = self.chars.next().ok_or("bad \\u escape")?;
                            code = code * 16 + c.to_digit(16).ok_or("bad \\u escape")?;
                        }
                        if (0xD800..0xDC00).contains(&code) {
                            // surrogate pair
                            if self.chars.next() == Some('\\') && self.chars.next() == Some('u') {
                                let mut lo = 0u32;
                                for _ in 0..4 {
                                    let c = self.chars.next().ok_or("bad \\u escape")?;
                                    lo = lo * 16 + c.to_digit(16).ok_or("bad \\u escape")?;
                                }
                                let cp = 0x10000 + (((code - 0xD800) << 10) | (lo - 0xDC00));
                                out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                            } else {
                                out.push('\u{fffd}');
                            }
                        } else {
                            out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        }
                    }
                    Some(c) => return Err(format!("invalid escape \\{c}")),
                    None => return Err("unterminated string".into()),
                },
                Some(c) => out.push(c),
                None => return Err("unterminated string".into()),
            }
        }
    }
    fn array(&mut self) -> Result<Json, String> {
        if self.chars.next() != Some('[') {
            return Err("expected '['".into());
        }
        let mut items = Vec::new();
        loop {
            self.skip_ws();
            if self.chars.peek() == Some(&']') {
                self.chars.next();
                return Ok(Json::Array(items));
            }
            items.push(self.value()?);
            self.skip_ws();
            match self.chars.next() {
                Some(',') => continue,
                Some(']') => return Ok(Json::Array(items)),
                _ => return Err("expected ',' or ']' in array".into()),
            }
        }
    }
    fn object(&mut self) -> Result<Json, String> {
        if self.chars.next() != Some('{') {
            return Err("expected '{'".into());
        }
        let mut map = BTreeMap::new();
        loop {
            self.skip_ws();
            if self.chars.peek() == Some(&'}') {
                self.chars.next();
                return Ok(Json::Object(map));
            }
            self.skip_ws();
            let key = self.string()?;
            self.skip_ws();
            if self.chars.next() != Some(':') {
                return Err("expected ':' in object".into());
            }
            let val = self.value()?;
            map.insert(key, val);
            self.skip_ws();
            match self.chars.next() {
                Some(',') => continue,
                Some('}') => return Ok(Json::Object(map)),
                _ => return Err("expected ',' or '}' in object".into()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let v = parse(r#"{"a":[1,2.5,"x\nç","é"],"b":true,"c":null}"#).unwrap();
        assert_eq!(v.get("a").unwrap().arr().unwrap().len(), 4);
        let s = stringify(&v);
        assert_eq!(parse(&s).unwrap(), v);
    }
}

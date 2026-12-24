//! Minimal JSON value type, parser and serializer.
//! Only what the MCP stdio transport and tool dispatch need.

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Arr(Vec<Value>),
    Obj(Vec<(String, Value)>),
}

impl Value {
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            Value::Float(f) => Some(*f as i64),
            Value::Str(s) => s
                .trim()
                .parse::<i64>()
                .ok()
                .or_else(|| s.trim().parse::<f64>().ok().map(|f| f as i64)),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_arr(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Arr(a) => Some(a),
            _ => None,
        }
    }
    /// String argument or `None` when absent / not a string.
    pub fn arg_str<'a>(&'a self, key: &str) -> Option<&'a str> {
        self.get(key)
            .and_then(Value::as_str)
            .map(|s| if s.trim().is_empty() { None } else { Some(s) }.unwrap_or(""))
            .filter(|s| !s.trim().is_empty())
    }
    pub fn arg_i64(&self, key: &str) -> Option<i64> {
        self.get(key).and_then(Value::as_i64)
    }
    pub fn arg_usize(&self, key: &str) -> Option<usize> {
        self.arg_i64(key)
            .and_then(|i| if i >= 0 { Some(i as usize) } else { None })
    }
    pub fn arg_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(Value::as_bool)
    }
}

pub fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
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
    out
}

pub fn to_json(v: &Value) -> String {
    match v {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => {
            if f.is_finite() && f.fract() == 0.0 {
                format!("{:.1}", f)
            } else {
                format!("{}", f)
            }
        }
        Value::Str(s) => format!("\"{}\"", escape_json(s)),
        Value::Arr(items) => format!(
            "[{}]",
            items.iter().map(to_json).collect::<Vec<_>>().join(",")
        ),
        Value::Obj(pairs) => format!(
            "{{{}}}",
            pairs
                .iter()
                .map(|(k, val)| format!("\"{}\":{}", escape_json(k), to_json(val)))
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}

pub fn s(v: impl Into<String>) -> Value {
    Value::Str(v.into())
}
pub fn i(v: i64) -> Value {
    Value::Int(v)
}
pub fn f(v: f64) -> Value {
    Value::Float(v)
}
pub fn obj(pairs: Vec<(&str, Value)>) -> Value {
    Value::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
pub fn arr(items: Vec<Value>) -> Value {
    Value::Arr(items)
}

struct Parser<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
}

impl<'a> Parser<'a> {
    fn ws(&mut self) {
        while matches!(
            self.chars.peek(),
            Some(' ') | Some('\t') | Some('\n') | Some('\r')
        ) {
            self.chars.next();
        }
    }
    fn expect(&mut self, c: char) -> Result<(), String> {
        self.ws();
        match self.chars.next() {
            Some(x) if x == c => Ok(()),
            other => Err(format!("expected '{}', got {:?}", c, other)),
        }
    }
    fn value(&mut self) -> Result<Value, String> {
        self.ws();
        match self.chars.peek().copied() {
            Some('{') => {
                self.chars.next();
                let mut pairs = Vec::new();
                self.ws();
                if self.chars.peek() == Some(&'}') {
                    self.chars.next();
                    return Ok(Value::Obj(pairs));
                }
                loop {
                    let key = self.string()?;
                    self.expect(':')?;
                    let val = self.value()?;
                    pairs.push((key, val));
                    self.ws();
                    match self.chars.next() {
                        Some(',') => continue,
                        Some('}') => break,
                        other => return Err(format!("bad object at {:?}", other)),
                    }
                }
                Ok(Value::Obj(pairs))
            }
            Some('[') => {
                self.chars.next();
                let mut items = Vec::new();
                self.ws();
                if self.chars.peek() == Some(&']') {
                    self.chars.next();
                    return Ok(Value::Arr(items));
                }
                loop {
                    items.push(self.value()?);
                    self.ws();
                    match self.chars.next() {
                        Some(',') => continue,
                        Some(']') => break,
                        other => return Err(format!("bad array at {:?}", other)),
                    }
                }
                Ok(Value::Arr(items))
            }
            Some('"') => Ok(Value::Str(self.string()?)),
            Some('t') => {
                self.lit("true")?;
                Ok(Value::Bool(true))
            }
            Some('f') => {
                self.lit("false")?;
                Ok(Value::Bool(false))
            }
            Some('n') => {
                self.lit("null")?;
                Ok(Value::Null)
            }
            Some(c) if c == '-' || c.is_ascii_digit() => self.number(),
            other => Err(format!("unexpected {:?}", other)),
        }
    }
    fn lit(&mut self, word: &str) -> Result<(), String> {
        for c in word.chars() {
            if self.chars.next() != Some(c) {
                return Err(format!("bad literal, expected {}", word));
            }
        }
        Ok(())
    }
    fn string(&mut self) -> Result<String, String> {
        self.ws();
        if self.chars.next() != Some('"') {
            return Err("expected string".into());
        }
        let mut out = String::new();
        loop {
            match self.chars.next() {
                None => return Err("unterminated string".into()),
                Some('"') => break,
                Some('\\') => match self.chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('/') => out.push('/'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('b') => out.push('\u{0008}'),
                    Some('f') => out.push('\u{000c}'),
                    Some('u') => {
                        let hex: String = (0..4).filter_map(|_| self.chars.next()).collect();
                        let code = u32::from_str_radix(&hex, 16)
                            .map_err(|_| "bad \\u escape".to_string())?;
                        // Combine surrogate pairs.
                        if (0xD800..0xDC00).contains(&code) {
                            if self.chars.next() == Some('\\') && self.chars.next() == Some('u') {
                                let hex2: String =
                                    (0..4).filter_map(|_| self.chars.next()).collect();
                                if let Ok(lo) = u32::from_str_radix(&hex2, 16) {
                                    if (0xDC00..0xE000).contains(&lo) {
                                        let cp = 0x10000 + ((code - 0xD800) << 10) + (lo - 0xDC00);
                                        out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                                        continue;
                                    }
                                }
                            }
                        }
                        out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                    }
                    other => return Err(format!("bad escape {:?}", other)),
                },
                Some(c) => out.push(c),
            }
        }
        Ok(out)
    }
    fn number(&mut self) -> Result<Value, String> {
        let mut txt = String::new();
        let mut is_float = false;
        while let Some(c) = self.chars.peek().copied() {
            if c.is_ascii_digit() || c == '-' || c == '+' || c == 'e' || c == 'E' {
                txt.push(c);
                self.chars.next();
            } else if c == '.' {
                is_float = true;
                txt.push(c);
                self.chars.next();
            } else {
                break;
            }
        }
        if is_float || txt.contains('e') || txt.contains('E') {
            txt.parse::<f64>()
                .map(Value::Float)
                .map_err(|e| e.to_string())
        } else {
            txt.parse::<i64>()
                .map(Value::Int)
                .map_err(|e| e.to_string())
        }
    }
}

pub fn parse_json(text: &str) -> Result<Value, String> {
    let mut p = Parser {
        chars: text.chars().peekable(),
    };
    let v = p.value()?;
    p.ws();
    if p.chars.peek().is_some() {
        return Err("trailing data after JSON value".into());
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let v = parse_json(r#"{"a":[1,2.5,"x\né",true,null],"b":{"c":"d"}}"#).unwrap();
        assert_eq!(v.get("a").unwrap().as_arr().unwrap().len(), 5);
        assert_eq!(
            v.get("a").unwrap().as_arr().unwrap()[2].as_str(),
            Some("x\né")
        );
        assert!(to_json(&v).contains("\\n"));
    }
}

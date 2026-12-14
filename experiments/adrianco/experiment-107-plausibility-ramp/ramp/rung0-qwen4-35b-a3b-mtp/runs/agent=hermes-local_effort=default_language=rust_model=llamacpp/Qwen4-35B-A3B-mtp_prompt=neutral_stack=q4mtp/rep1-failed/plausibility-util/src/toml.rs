//! A small, dependency-free TOML subset parser sufficient for the Plausibility
//! scenario files (SPEC.md §10). It supports:
//!
//! - comments (`#` to end of line) and blank lines
//! - `key = value` assignments with bare or quoted (basic/literal) string keys
//! - `[table.headers]` and `[[array.of.tables]]` with dotted names
//! - values: basic strings (with `\` escapes), literal strings, integers
//!   (decimal, `_` separators), floats (incl. `inf`/`nan`), booleans, arrays
//!   (possibly multi-line and nested, trailing comma allowed), and inline
//!   tables `{ k = v, ... }`
//!
//! It is deliberately not a complete TOML 1.0 implementation; anything the
//! scenario grammar does not use is rejected rather than guessed.

#[derive(Debug, Clone, PartialEq)]
pub enum TomlValue {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Array(Vec<TomlValue>),
    Table(Vec<(String, TomlValue)>),
}

impl TomlValue {
    pub fn get(&self, key: &str) -> Option<&TomlValue> {
        match self {
            TomlValue::Table(kv) => kv.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn get_path(&self, path: &[&str]) -> Option<&TomlValue> {
        let mut cur = self;
        for seg in path {
            cur = cur.get(seg)?;
        }
        Some(cur)
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            TomlValue::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            TomlValue::Int(v) => Some(*v),
            TomlValue::Float(v) if v.fract() == 0.0 => Some(*v as i64),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            TomlValue::Float(v) => Some(*v),
            TomlValue::Int(v) => Some(*v as f64),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            TomlValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[TomlValue]> {
        match self {
            TomlValue::Array(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_table_array(&self) -> &[TomlValue] {
        match self {
            TomlValue::Array(a) => a,
            _ => &[],
        }
    }

    pub fn is_table(&self) -> bool {
        matches!(self, TomlValue::Table(_))
    }
}

#[derive(Debug)]
pub struct TomlError {
    pub msg: String,
    pub line: usize,
}

pub fn parse(input: &str) -> Result<TomlValue, TomlError> {
    let mut p = P {
        b: input.as_bytes(),
        i: 0,
        line: 1,
    };
    let mut root = TomlValue::Table(Vec::new());
    let mut cur: Cur = Cur::Root;

    loop {
        p.skip_trivia();
        if p.i >= p.b.len() {
            break;
        }
        if p.peek() == Some(b'[') {
            p.bump();
            let is_array = p.peek() == Some(b'[');
            if is_array {
                p.bump();
            }
            let name = p.parse_table_name()?;
            p.skip_inline_ws();
            if p.peek() != Some(b']') {
                return Err(p.err("expected ']' in table header"));
            }
            p.bump();
            if is_array {
                if p.peek() != Some(b']') {
                    return Err(p.err("expected ']]' for array of tables"));
                }
                p.bump();
            }
            p.finish_line()?;
            if is_array {
                push_array_table(&mut root, &name);
                cur = Cur::ArrayTable(name);
            } else {
                let _ = table_at(&mut root, &name);
                cur = Cur::Table(name);
            }
            continue;
        }
        let key = p.parse_key()?;
        p.skip_inline_ws();
        if p.peek() != Some(b'=') {
            return Err(p.err("expected '=' after key"));
        }
        p.bump();
        p.skip_inline_ws();
        let val = p.parse_value()?;
        p.finish_line()?;
        assign_kv(&mut root, &cur, &key, val);
    }

    Ok(root)
}

enum Cur {
    Root,
    Table(Vec<String>),
    ArrayTable(Vec<String>),
}

// ---------------------------------------------------------------------------
// tree navigation (recursive mutable descent; creates intermediate tables)
// ---------------------------------------------------------------------------

fn table_at<'a>(v: &'a mut TomlValue, path: &[String]) -> &'a mut TomlValue {
    if !matches!(v, TomlValue::Table(_)) {
        *v = TomlValue::Table(Vec::new());
    }
    if path.is_empty() {
        return v;
    }
    let kv = match v {
        TomlValue::Table(kv) => kv,
        _ => unreachable!(),
    };
    let seg = &path[0];
    let pos = kv.iter().position(|(k, _)| k == seg);
    let pos = match pos {
        Some(p) => p,
        None => {
            kv.push((seg.clone(), TomlValue::Table(Vec::new())));
            kv.len() - 1
        }
    };
    table_at(&mut kv[pos].1, &path[1..])
}

fn array_at<'a>(parent: &'a mut TomlValue, key: &str) -> &'a mut Vec<TomlValue> {
    if !matches!(parent, TomlValue::Table(_)) {
        *parent = TomlValue::Table(Vec::new());
    }
    let kv = match parent {
        TomlValue::Table(kv) => kv,
        _ => unreachable!(),
    };
    let pos = kv.iter().position(|(k, _)| k == key);
    let pos = match pos {
        Some(p) => p,
        None => {
            kv.push((key.to_string(), TomlValue::Array(Vec::new())));
            kv.len() - 1
        }
    };
    if !matches!(kv[pos].1, TomlValue::Array(_)) {
        kv[pos].1 = TomlValue::Array(Vec::new());
    }
    match &mut kv[pos].1 {
        TomlValue::Array(a) => a,
        _ => unreachable!(),
    }
}

fn array_at_path<'a>(root: &'a mut TomlValue, path: &[String]) -> &'a mut Vec<TomlValue> {
    assert!(!path.is_empty(), "array-of-tables header needs a name");
    if path.len() == 1 {
        array_at(root, &path[0])
    } else {
        let parent = table_at(root, &path[..path.len() - 1]);
        array_at(parent, &path[path.len() - 1])
    }
}

fn push_array_table(root: &mut TomlValue, path: &[String]) {
    let arr = array_at_path(root, path);
    arr.push(TomlValue::Table(Vec::new()));
}

fn push_or_replace(kv: &mut Vec<(String, TomlValue)>, key: &str, val: TomlValue) {
    match kv.iter_mut().position(|(k, _)| k == key) {
        Some(p) => kv[p].1 = val,
        None => kv.push((key.to_string(), val)),
    }
}

fn assign_kv(root: &mut TomlValue, cur: &Cur, key: &str, val: TomlValue) {
    match cur {
        Cur::Root => {
            if let TomlValue::Table(kv) = root {
                push_or_replace(kv, key, val);
            }
        }
        Cur::Table(path) => {
            let tbl = table_at(root, path);
            if let TomlValue::Table(kv) = tbl {
                push_or_replace(kv, key, val);
            }
        }
        Cur::ArrayTable(path) => {
            let arr = array_at_path(root, path);
            if let Some(last) = arr.last_mut() {
                if let TomlValue::Table(kv) = last {
                    push_or_replace(kv, key, val);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// scanner / parser
// ---------------------------------------------------------------------------

struct P<'a> {
    b: &'a [u8],
    i: usize,
    line: usize,
}

impl<'a> P<'a> {
    fn err(&self, msg: &str) -> TomlError {
        TomlError {
            msg: msg.to_string(),
            line: self.line,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let c = self.peek();
        if let Some(c) = c {
            self.i += 1;
            if c == b'\n' {
                self.line += 1;
            }
        }
        c
    }

    fn skip_inline_ws(&mut self) {
        while matches!(self.peek(), Some(b' ') | Some(b'\t')) {
            self.i += 1;
        }
    }

    fn skip_trivia(&mut self) {
        loop {
            match self.peek() {
                Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r') => {
                    self.bump();
                }
                Some(b'#') => {
                    while !matches!(self.peek(), None | Some(b'\n')) {
                        self.bump();
                    }
                }
                _ => break,
            }
        }
    }

    fn finish_line(&mut self) -> Result<(), TomlError> {
        self.skip_inline_ws();
        if self.peek() == Some(b'#') {
            while !matches!(self.peek(), None | Some(b'\n')) {
                self.bump();
            }
        }
        match self.peek() {
            None | Some(b'\n') | Some(b'\r') => Ok(()),
            _ => Err(self.err("unexpected trailing characters")),
        }
    }

    fn parse_table_name(&mut self) -> Result<Vec<String>, TomlError> {
        let mut parts = Vec::new();
        loop {
            self.skip_inline_ws();
            let seg = match self.peek() {
                Some(b'"') => self.parse_basic_string()?,
                Some(b'\'') => self.parse_literal_string()?,
                _ => self.parse_bare_key()?,
            };
            parts.push(seg);
            self.skip_inline_ws();
            if self.peek() == Some(b'.') {
                self.bump();
                continue;
            }
            break;
        }
        Ok(parts)
    }

    fn parse_key(&mut self) -> Result<String, TomlError> {
        self.skip_inline_ws();
        let seg = match self.peek() {
            Some(b'"') => self.parse_basic_string()?,
            Some(b'\'') => self.parse_literal_string()?,
            _ => self.parse_bare_key()?,
        };
        Ok(seg)
    }

    fn parse_bare_key(&mut self) -> Result<String, TomlError> {
        let start = self.i;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
        {
            self.bump();
        }
        if self.i == start {
            return Err(self.err("empty key"));
        }
        Ok(String::from_utf8_lossy(&self.b[start..self.i]).into_owned())
    }

    fn parse_basic_string(&mut self) -> Result<String, TomlError> {
        self.bump(); // '"'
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
                        b'n' => s.push('\n'),
                        b't' => s.push('\t'),
                        b'r' => s.push('\r'),
                        b'"' => s.push('"'),
                        b'\\' => s.push('\\'),
                        b'0' => s.push('\0'),
                        b'u' => {
                            let cp = self.hex(4)?;
                            if let Some(ch) = char::from_u32(cp) {
                                s.push(ch);
                            }
                        }
                        b'U' => {
                            let cp = self.hex(8)?;
                            if let Some(ch) = char::from_u32(cp) {
                                s.push(ch);
                            }
                        }
                        _ => return Err(self.err("invalid escape")),
                    }
                }
                b'\n' => return Err(self.err("newline in basic string")),
                _ => {
                    self.i -= 1;
                    let start = self.i;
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

    fn parse_literal_string(&mut self) -> Result<String, TomlError> {
        self.bump(); // '\''
        let start = self.i;
        loop {
            match self.peek() {
                Some(b'\'') => {
                    let s = String::from_utf8_lossy(&self.b[start..self.i]).into_owned();
                    self.bump();
                    return Ok(s);
                }
                None => return Err(self.err("unterminated literal string")),
                _ => {
                    self.bump();
                }
            }
        }
    }

    fn hex(&mut self, n: usize) -> Result<u32, TomlError> {
        let mut v: u32 = 0;
        for _ in 0..n {
            let c = self
                .bump()
                .ok_or_else(|| self.err("short unicode escape"))?;
            let d = (c as char)
                .to_digit(16)
                .ok_or_else(|| self.err("bad hex digit"))?;
            v = v * 16 + d;
        }
        Ok(v)
    }

    fn parse_value(&mut self) -> Result<TomlValue, TomlError> {
        match self.peek() {
            Some(b'"') => Ok(TomlValue::Str(self.parse_basic_string()?)),
            Some(b'\'') => Ok(TomlValue::Str(self.parse_literal_string()?)),
            Some(b'[') => self.parse_array(),
            Some(b'{') => self.parse_inline_table(),
            Some(b't') => {
                self.literal("true")?;
                Ok(TomlValue::Bool(true))
            }
            Some(b'f') => {
                self.literal("false")?;
                Ok(TomlValue::Bool(false))
            }
            _ => self.parse_number(),
        }
    }

    fn literal(&mut self, lit: &str) -> Result<(), TomlError> {
        for &c in lit.as_bytes() {
            if self.bump() != Some(c) {
                return Err(self.err("invalid literal"));
            }
        }
        Ok(())
    }

    fn parse_array(&mut self) -> Result<TomlValue, TomlError> {
        self.bump(); // '['
        let mut items = Vec::new();
        loop {
            self.skip_trivia();
            if self.peek() == Some(b']') {
                self.bump();
                break;
            }
            let v = self.parse_value()?;
            items.push(v);
            self.skip_trivia();
            match self.peek() {
                Some(b',') => {
                    self.bump();
                }
                Some(b']') => {
                    self.bump();
                    break;
                }
                _ => return Err(self.err("expected ',' or ']' in array")),
            }
        }
        Ok(TomlValue::Array(items))
    }

    fn parse_inline_table(&mut self) -> Result<TomlValue, TomlError> {
        self.bump(); // '{'
        let mut kv: Vec<(String, TomlValue)> = Vec::new();
        self.skip_inline_ws();
        if self.peek() == Some(b'}') {
            self.bump();
            return Ok(TomlValue::Table(kv));
        }
        loop {
            self.skip_inline_ws();
            let key = self.parse_key()?;
            self.skip_inline_ws();
            if self.peek() != Some(b'=') {
                return Err(self.err("expected '=' in inline table"));
            }
            self.bump();
            self.skip_inline_ws();
            let val = self.parse_value()?;
            kv.push((key, val));
            self.skip_inline_ws();
            match self.peek() {
                Some(b',') => {
                    self.bump();
                }
                Some(b'}') => {
                    self.bump();
                    break;
                }
                _ => return Err(self.err("expected ',' or '}' in inline table")),
            }
        }
        Ok(TomlValue::Table(kv))
    }

    fn parse_number(&mut self) -> Result<TomlValue, TomlError> {
        let start = self.i;
        let mut negative = false;
        if matches!(self.peek(), Some(b'+') | Some(b'-')) {
            negative = self.peek() == Some(b'-');
            self.bump();
        }
        // inf / nan words
        if matches!(self.peek(), Some(b'i') | Some(b'n')) {
            let word = self.parse_word();
            let val = match word.as_str() {
                "inf" => {
                    if negative {
                        f64::NEG_INFINITY
                    } else {
                        f64::INFINITY
                    }
                }
                "nan" => f64::NAN,
                _ => return Err(self.err("unknown word value")),
            };
            return Ok(TomlValue::Float(val));
        }
        let mut is_float = false;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit() || c == b'_') {
            self.bump();
        }
        if self.peek() == Some(b'.') {
            is_float = true;
            self.bump();
            while matches!(self.peek(), Some(c) if c.is_ascii_digit() || c == b'_') {
                self.bump();
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            is_float = true;
            self.bump();
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.bump();
            }
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.bump();
            }
        }
        let text: String = self.b[start..self.i]
            .iter()
            .filter(|&&c| c != b'_')
            .map(|&c| c as char)
            .collect();
        if text.is_empty() || text == "+" || text == "-" {
            return Err(self.err("invalid number"));
        }
        if is_float {
            let f: f64 = text.parse().map_err(|_| self.err("invalid float"))?;
            Ok(TomlValue::Float(f))
        } else {
            let n: i64 = text.parse().map_err(|_| self.err("integer out of range"))?;
            Ok(TomlValue::Int(n))
        }
    }

    fn parse_word(&mut self) -> String {
        let start = self.i;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic()) {
            self.bump();
        }
        String::from_utf8_lossy(&self.b[start..self.i]).into_owned()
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
    fn simple_keys_and_types() {
        let doc = "\
# comment
seed = 42
ratio = 0.25
flag = true
name = \"zone-a\"
lit = 'raw\\nstring'
";
        let v = parse(doc).unwrap();
        assert_eq!(v.get("seed").unwrap().as_i64(), Some(42));
        assert_eq!(v.get("ratio").unwrap().as_f64(), Some(0.25));
        assert_eq!(v.get("flag").unwrap().as_bool(), Some(true));
        assert_eq!(v.get("name").unwrap().as_str(), Some("zone-a"));
        assert_eq!(v.get("lit").unwrap().as_str(), Some("raw\\nstring"));
    }

    #[test]
    fn tables_and_subtables() {
        let doc = "\
[load]
base_rate_hz = 10
diurnal = true

[thresholds]
version = 1
budget = 100
";
        let v = parse(doc).unwrap();
        assert_eq!(
            v.get_path(&["load", "base_rate_hz"]).unwrap().as_i64(),
            Some(10)
        );
        assert_eq!(
            v.get_path(&["thresholds", "budget"]).unwrap().as_i64(),
            Some(100)
        );
    }

    #[test]
    fn array_of_tables() {
        let doc = "\
[[series]]
series_id = \"1\"
name = \"api.requests\"

[[series]]
series_id = \"2\"
name = \"api.errors\"
";
        let v = parse(doc).unwrap();
        let arr = v.get("series").unwrap().as_table_array();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0].get("name").unwrap().as_str(), Some("api.requests"));
        assert_eq!(arr[1].get("series_id").unwrap().as_str(), Some("2"));
    }

    #[test]
    fn arrays_and_nested() {
        let doc = "\
nums = [1, 2, 3]
strs = [\"a\", \"b\"]
nested = [[1, 2], [3]]
multi = [
  1,
  2,  # comment inside
  3,
]
";
        let v = parse(doc).unwrap();
        assert_eq!(v.get("nums").unwrap().as_array().unwrap().len(), 3);
        assert_eq!(
            v.get("nums").unwrap().as_array().unwrap()[2].as_i64(),
            Some(3)
        );
        assert_eq!(
            v.get("strs").unwrap().as_array().unwrap()[0].as_str(),
            Some("a")
        );
        assert_eq!(v.get("nested").unwrap().as_array().unwrap().len(), 2);
        assert_eq!(v.get("multi").unwrap().as_array().unwrap().len(), 3);
    }

    #[test]
    fn inline_table() {
        let doc = "point = { x = 1, y = 2 }";
        let v = parse(doc).unwrap();
        let pt = v.get("point").unwrap();
        assert_eq!(pt.get("x").unwrap().as_i64(), Some(1));
        assert_eq!(pt.get("y").unwrap().as_i64(), Some(2));
    }

    #[test]
    fn special_floats() {
        let doc = "a = inf\nb = -inf\nc = nan";
        let v = parse(doc).unwrap();
        assert_eq!(v.get("a").unwrap().as_f64(), Some(f64::INFINITY));
        assert_eq!(v.get("b").unwrap().as_f64(), Some(f64::NEG_INFINITY));
        assert!(v.get("c").unwrap().as_f64().unwrap().is_nan());
    }

    #[test]
    fn underscores_in_ints() {
        let doc = "big = 1_000_000";
        let v = parse(doc).unwrap();
        assert_eq!(v.get("big").unwrap().as_i64(), Some(1_000_000));
    }

    #[test]
    fn rejects_bad() {
        assert!(parse("key = @").is_err());
        assert!(parse("[unclosed\n").is_err());
    }
}

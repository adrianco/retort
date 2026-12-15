//! Tiny TOML subset for scenario files: `key = value` pairs, `[[table]]`
//! arrays of tables, strings, integers, floats, booleans, arrays of scalars,
//! `#` comments.
#[derive(Clone, Debug, PartialEq)]
pub enum Val { Str(String), Int(i64), Float(f64), Bool(bool), Arr(Vec<Val>) }

impl Val {
    pub fn as_i64(&self) -> Option<i64> { match self { Val::Int(i) => Some(*i), _ => None } }
    pub fn as_f64(&self) -> Option<f64> { match self { Val::Int(i) => Some(*i as f64), Val::Float(f) => Some(*f), _ => None } }
    pub fn as_str(&self) -> Option<&str> { match self { Val::Str(s) => Some(s), _ => None } }
    pub fn as_bool(&self) -> Option<bool> { match self { Val::Bool(b) => Some(*b), _ => None } }
}

pub type Table = Vec<(String, Val)>;

#[derive(Debug, Default)]
pub struct Doc { pub root: Table, pub arrays: Vec<(String, Table)> }

pub fn get<'a>(t: &'a Table, k: &str) -> Option<&'a Val> { t.iter().find(|(kk, _)| kk == k).map(|(_, v)| v) }

fn strip_comment(l: &str) -> &str {
    let mut in_str = false;
    for (i, c) in l.char_indices() {
        match c { '"' => in_str = !in_str, '#' if !in_str => return &l[..i], _ => {} }
    }
    l
}

fn parse_val(s: &str) -> Result<Val, String> {
    let s = s.trim();
    if let Some(r) = s.strip_prefix('"') { return r.strip_suffix('"').map(|x| Val::Str(x.to_string())).ok_or(format!("bad string {s}")); }
    if s == "true" { return Ok(Val::Bool(true)); }
    if s == "false" { return Ok(Val::Bool(false)); }
    if let Some(r) = s.strip_prefix('[') {
        let r = r.strip_suffix(']').ok_or("bad array")?;
        return r.split(',').map(str::trim).filter(|x| !x.is_empty()).map(parse_val).collect::<Result<_, _>>().map(Val::Arr);
    }
    let c = s.replace('_', "");
    if let Ok(i) = c.parse::<i64>() { return Ok(Val::Int(i)); }
    c.parse::<f64>().map(Val::Float).map_err(|_| format!("bad value {s}"))
}

pub fn parse(text: &str) -> Result<Doc, String> {
    let mut d = Doc::default();
    for (n, raw) in text.lines().enumerate() {
        let l = strip_comment(raw).trim();
        if l.is_empty() { continue; }
        if let Some(name) = l.strip_prefix("[[").and_then(|x| x.strip_suffix("]]")) {
            d.arrays.push((name.trim().to_string(), Vec::new()));
            continue;
        }
        let (k, v) = l.split_once('=').ok_or(format!("line {}: expected key = value", n + 1))?;
        let v = parse_val(v).map_err(|e| format!("line {}: {e}", n + 1))?;
        let t = match d.arrays.last_mut() { Some((_, t)) => t, None => &mut d.root };
        t.push((k.trim().to_string(), v));
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_subset() {
        let d = parse("name = \"x # y\" # c\nseed = 1_000\nf = 2.5\n[[injection]]\nhazard = \"missing\"\nseries = [1, 2]\nderived = true\n").unwrap();
        assert_eq!(get(&d.root, "name").unwrap().as_str(), Some("x # y"));
        assert_eq!(get(&d.root, "seed").unwrap().as_i64(), Some(1000));
        assert_eq!(get(&d.root, "f").unwrap().as_f64(), Some(2.5));
        assert_eq!(d.arrays.len(), 1);
        assert_eq!(get(&d.arrays[0].1, "series"), Some(&Val::Arr(vec![Val::Int(1), Val::Int(2)])));
    }
}

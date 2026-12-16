//! Scenario files: a small TOML subset (key = value, `[[injection]]` tables, `#` comments).

#[derive(Clone, Debug)]
pub struct Injection {
    pub hazard: u8,
    pub signal: String,
    pub start_s: f64,
    pub end_s: f64,
    pub param: f64,
}

#[derive(Clone, Debug)]
pub struct Scenario {
    pub name: String,
    pub seed: u64,
    pub duration_s: u64,
    pub injections: Vec<Injection>,
}

pub const HAZARD_NAMES: [&str; 10] = [
    "missing", "zeroed", "overflowed", "corrupted", "out_of_order",
    "too_rapid", "infrequent", "delayed", "coordination", "degradation",
];

pub fn hazard_from_name(n: &str) -> Option<u8> {
    HAZARD_NAMES.iter().position(|h| *h == n).map(|i| i as u8 + 1)
}

fn unquote(v: &str) -> String {
    v.trim().trim_matches('"').to_string()
}

pub fn parse(text: &str) -> Result<Scenario, String> {
    let mut sc = Scenario { name: String::new(), seed: 1, duration_s: 300, injections: vec![] };
    let mut cur: Option<Injection> = None;
    let push = |cur: &mut Option<Injection>, sc: &mut Scenario| -> Result<(), String> {
        if let Some(i) = cur.take() {
            if i.hazard == 0 || i.signal.is_empty() {
                return Err("injection needs hazard and signal".into());
            }
            sc.injections.push(i);
        }
        Ok(())
    };
    for (ln, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        if line == "[[injection]]" {
            push(&mut cur, &mut sc)?;
            cur = Some(Injection { hazard: 0, signal: String::new(), start_s: 0.0, end_s: 0.0, param: 0.0 });
            continue;
        }
        let (k, v) = line.split_once('=').ok_or(format!("line {}: expected key = value", ln + 1))?;
        let (k, v) = (k.trim(), v.trim());
        let num = |v: &str| v.parse::<f64>().map_err(|e| format!("line {}: {}", ln + 1, e));
        match (&mut cur, k) {
            (None, "name") => sc.name = unquote(v),
            (None, "seed") => sc.seed = v.parse().map_err(|e| format!("line {}: {}", ln + 1, e))?,
            (None, "duration_s") => sc.duration_s = v.parse().map_err(|e| format!("line {}: {}", ln + 1, e))?,
            (Some(i), "hazard") => {
                i.hazard = hazard_from_name(&unquote(v)).ok_or(format!("line {}: unknown hazard", ln + 1))?
            }
            (Some(i), "signal") => i.signal = unquote(v),
            (Some(i), "start_s") => i.start_s = num(v)?,
            (Some(i), "end_s") => i.end_s = num(v)?,
            (Some(i), "param") => i.param = num(v)?,
            _ => return Err(format!("line {}: unexpected key {}", ln + 1, k)),
        }
    }
    push(&mut cur, &mut sc)?;
    if sc.name.is_empty() {
        return Err("scenario needs a name".into());
    }
    Ok(sc)
}

/// Glob with `*` wildcards.
pub fn matches(pattern: &str, name: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == name;
    }
    let mut rest = name;
    for (i, p) in parts.iter().enumerate() {
        if i == 0 {
            if !rest.starts_with(p) {
                return false;
            }
            rest = &rest[p.len()..];
        } else if i == parts.len() - 1 {
            return rest.ends_with(p);
        } else {
            match rest.find(p) {
                Some(pos) => rest = &rest[pos + p.len()..],
                None => return false,
            }
        }
    }
    true
}

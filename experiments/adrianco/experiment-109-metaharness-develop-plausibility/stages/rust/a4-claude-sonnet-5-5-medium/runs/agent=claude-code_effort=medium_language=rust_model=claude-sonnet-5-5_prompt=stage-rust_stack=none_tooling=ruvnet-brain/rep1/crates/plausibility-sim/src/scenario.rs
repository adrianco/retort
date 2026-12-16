//! Scenario files: a small TOML subset (`key = "str" | int`, `[[inject]]` tables).

use std::collections::BTreeMap;

pub const HAZARD_NAMES: [&str; 10] = [
    "missing", "zeroed", "overflowed", "corrupted", "out-of-order", "too-rapid", "infrequent",
    "delayed", "coordination", "degraded",
];

/// Hazards 1..=10 decided on the hot path (4 is bounds-only on the hot path).
pub const COLD_HAZARDS: [u8; 3] = [2, 9, 10];

pub fn hazard_from_name(n: &str) -> Option<u8> {
    HAZARD_NAMES.iter().position(|h| *h == n).map(|i| i as u8 + 1)
}

#[derive(Clone, Debug)]
pub struct Injection {
    pub hazard: u8,
    /// Signal selector: exact name or glob with `*`.
    pub signal: String,
    pub start_s: i64,
    pub end_s: i64,
    pub repeat: i64,
    pub period_s: i64,
    pub params: BTreeMap<String, i64>,
}

impl Injection {
    pub fn param(&self, k: &str, default: i64) -> i64 {
        self.params.get(k).copied().unwrap_or(default)
    }
}

#[derive(Clone, Debug)]
pub struct Scenario {
    pub name: String,
    pub description: String,
    pub seed: u64,
    pub duration_s: i64,
    pub interval_ms: i64,
    pub injections: Vec<Injection>,
}

pub fn glob_match(pat: &str, s: &str) -> bool {
    fn go(p: &[u8], s: &[u8]) -> bool {
        match p.first() {
            None => s.is_empty(),
            Some(b'*') => (0..=s.len()).any(|i| go(&p[1..], &s[i..])),
            Some(c) => s.first() == Some(c) && go(&p[1..], &s[1..]),
        }
    }
    go(pat.as_bytes(), s.as_bytes())
}

pub fn parse_scenario(text: &str) -> Result<Scenario, String> {
    let mut sc = Scenario {
        name: String::new(),
        description: String::new(),
        seed: 1,
        duration_s: 300,
        interval_ms: 1000,
        injections: Vec::new(),
    };
    let mut cur: Option<Injection> = None;
    let mut signal_set = false;
    for (n, raw) in text.lines().enumerate() {
        let line = match raw.find('#') {
            // a '#' inside a quoted string is not supported; scenarios do not need it
            Some(i) if !raw[..i].contains('"') || raw[..i].matches('"').count() % 2 == 0 => &raw[..i],
            _ => raw,
        }
        .trim();
        if line.is_empty() {
            continue;
        }
        let err = |m: &str| format!("line {}: {}", n + 1, m);
        if line == "[[inject]]" {
            if let Some(i) = cur.take() {
                sc.injections.push(i);
            }
            cur = Some(Injection {
                hazard: 0,
                signal: String::new(),
                start_s: 0,
                end_s: 0,
                repeat: 1,
                period_s: 0,
                params: BTreeMap::new(),
            });
            signal_set = false;
            continue;
        }
        let (k, v) = line.split_once('=').ok_or_else(|| err("expected key = value"))?;
        let (k, v) = (k.trim(), v.trim());
        let sval = || -> Result<String, String> {
            v.strip_prefix('"')
                .and_then(|x| x.strip_suffix('"'))
                .map(|x| x.to_string())
                .ok_or_else(|| err("expected quoted string"))
        };
        let ival = || v.parse::<i64>().map_err(|_| err("expected integer"));
        match (&mut cur, k) {
            (None, "name") => sc.name = sval()?,
            (None, "description") => sc.description = sval()?,
            (None, "seed") => sc.seed = ival()? as u64,
            (None, "duration_s") => sc.duration_s = ival()?,
            (None, "interval_ms") => sc.interval_ms = ival()?,
            (None, _) => return Err(err(&format!("unknown key {k}"))),
            (Some(i), "hazard") => {
                let h = sval()?;
                i.hazard = hazard_from_name(&h).ok_or_else(|| err(&format!("unknown hazard {h}")))?;
            }
            (Some(i), "signal") => {
                i.signal = sval()?;
                signal_set = true;
            }
            (Some(i), "start_s") => i.start_s = ival()?,
            (Some(i), "end_s") => i.end_s = ival()?,
            (Some(i), "repeat") => i.repeat = ival()?,
            (Some(i), "period_s") => i.period_s = ival()?,
            (Some(i), other) => {
                i.params.insert(other.to_string(), ival()?);
            }
        }
        let _ = signal_set;
    }
    if let Some(i) = cur.take() {
        sc.injections.push(i);
    }
    if sc.name.is_empty() {
        return Err("scenario needs a name".into());
    }
    if sc.interval_ms <= 0 || sc.duration_s <= 0 {
        return Err("interval_ms and duration_s must be positive".into());
    }
    for i in &sc.injections {
        if i.hazard == 0 || i.signal.is_empty() || i.end_s <= i.start_s || i.repeat < 1 {
            return Err(format!("incomplete injection in scenario {}", sc.name));
        }
    }
    Ok(sc)
}

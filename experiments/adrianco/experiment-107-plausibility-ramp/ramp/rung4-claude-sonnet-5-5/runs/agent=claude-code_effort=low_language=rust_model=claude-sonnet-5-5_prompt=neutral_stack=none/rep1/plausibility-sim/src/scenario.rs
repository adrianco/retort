//! Scenario files: a TOML subset (`key = value`, `[[inject]]` tables).
#[derive(Clone, Debug)]
pub struct Injection {
    pub hazard: u8,
    pub series: String,
    pub start_s: f64,
    pub end_s: f64,
    pub param: f64,
    pub derived: bool,
}

#[derive(Clone, Debug)]
pub struct Scenario {
    pub name: String,
    pub seed: u64,
    pub duration_s: i64,
    pub injections: Vec<Injection>,
}

pub fn hazard_from_name(n: &str) -> Option<u8> {
    Some(match n {
        "missing" => 1,
        "zeroed" => 2,
        "overflowed" => 3,
        "corrupted" => 4,
        "out_of_order" => 5,
        "too_rapid" => 6,
        "too_infrequent" => 7,
        "delayed" => 8,
        "coordination" => 9,
        "degradation" => 10,
        _ => return None,
    })
}
pub const HAZARD_NAMES: [&str; 10] = [
    "missing", "zeroed", "overflowed", "corrupted", "out_of_order", "too_rapid", "too_infrequent", "delayed",
    "coordination", "degradation",
];

pub fn parse(text: &str) -> Result<Scenario, String> {
    let mut sc = Scenario { name: "unnamed".into(), seed: 1, duration_s: 120, injections: vec![] };
    let mut cur: Option<Injection> = None;
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        if line == "[[inject]]" {
            if let Some(i) = cur.take() {
                sc.injections.push(i);
            }
            cur = Some(Injection { hazard: 0, series: String::new(), start_s: 0.0, end_s: 0.0, param: 0.0, derived: false });
            continue;
        }
        let (k, v) = line.split_once('=').ok_or(format!("line {}: expected key = value", n + 1))?;
        let (k, v) = (k.trim(), v.trim().trim_matches('"'));
        let bad = |what: &str| format!("line {}: bad {}", n + 1, what);
        match (&mut cur, k) {
            (None, "name") => sc.name = v.into(),
            (None, "seed") => sc.seed = v.parse().map_err(|_| bad("seed"))?,
            (None, "duration_s") => sc.duration_s = v.parse().map_err(|_| bad("duration_s"))?,
            (Some(i), "hazard") => i.hazard = hazard_from_name(v).ok_or_else(|| bad("hazard"))?,
            (Some(i), "series") => i.series = v.into(),
            (Some(i), "start_s") => i.start_s = v.parse().map_err(|_| bad("start_s"))?,
            (Some(i), "end_s") => i.end_s = v.parse().map_err(|_| bad("end_s"))?,
            (Some(i), "param") => i.param = v.parse().map_err(|_| bad("param"))?,
            (Some(i), "derived") => i.derived = v == "true",
            _ => return Err(format!("line {}: unknown key {}", n + 1, k)),
        }
    }
    if let Some(i) = cur.take() {
        sc.injections.push(i);
    }
    for i in &sc.injections {
        if i.hazard == 0 || i.series.is_empty() || i.end_s <= i.start_s {
            return Err("injection needs hazard, series and start_s < end_s".into());
        }
    }
    Ok(sc)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses() {
        let s = parse("name = \"x\"\nseed = 7\n[[inject]]\nhazard = \"delayed\"\nseries = \"api.a.*\"\nstart_s = 1\nend_s = 5\nparam = 5\n").unwrap();
        assert_eq!(s.seed, 7);
        assert_eq!(s.injections[0].hazard, 8);
    }
    #[test]
    fn rejects_bad() {
        assert!(parse("[[inject]]\nhazard = \"nope\"\n").is_err());
        assert!(parse("[[inject]]\nhazard = \"missing\"\nseries = \"a\"\nstart_s = 5\nend_s = 2\n").is_err());
    }
}

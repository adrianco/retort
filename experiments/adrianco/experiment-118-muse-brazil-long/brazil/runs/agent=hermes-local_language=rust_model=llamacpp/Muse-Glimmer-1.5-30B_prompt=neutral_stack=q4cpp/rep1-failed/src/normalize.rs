//! Team-name and date normalization.
//!
//! The six source files disagree on spelling: state suffixes ("Palmeiras-SP"),
//! parenthetical country codes ("Barcelona-EQU"), full legal names
//! ("Sport Club Corinthians Paulista"), accentless spellings ("Sao Paulo"),
//! and DD/MM/YYYY vs ISO dates. Everything downstream compares the
//! *canonical* form produced here, so a query for "Palmeiras" matches all
//! of them.

/// Fold accented Latin characters to their ASCII base.
pub fn fold_accents(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            'ñ' | 'Ñ' => 'n',
            'ý' | 'ÿ' | 'Ý' | 'Ÿ' => 'y',
            other => other,
        })
        .collect()
}

/// Lowercase, fold accents, collapse whitespace/punctuation to single spaces.
pub fn normalize_text(s: &str) -> String {
    let folded = fold_accents(s).to_lowercase();
    let mut out = String::with_capacity(folded.len());
    let mut last_space = true; // trim leading space
    for ch in folded.chars() {
        if ch.is_alphanumeric() {
            out.push(ch);
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    while out.ends_with(' ') {
        out.pop();
    }
    out
}

/// Strip a trailing state suffix ("-SP", " - RJ") or a trailing parenthetical
/// country code ("(URU)", "-EQU") from a raw team name.
fn strip_suffixes(name: &str) -> String {
    let mut n = name.trim().to_string();
    // Parenthetical suffix: "Nacional (URU)", "Boavista ... - RJ" handled below.
    if let Some(pos) = n.rfind('(') {
        if n.trim_end().ends_with(')') && pos > 0 {
            n = n[..pos].trim().to_string();
        }
    }
    // Dash suffix of 2-3 letters at the end: "-SP", " - MG", "-EQU".
    if let Some(dash) = n.rfind('-') {
        let tail: Vec<char> = n[dash + 1..].trim().chars().collect();
        if (2..=3).contains(&tail.len()) && tail.iter().all(|c| c.is_ascii_alphabetic()) {
            n = n[..dash].trim().to_string();
        }
    }
    n
}

const DROP_PREFIXES: &[&str] = &[
    "sport club",
    "esporte clube",
    "associacao atletica",
    "associacao",
    "clube de regatas",
    "sociedade esportiva",
    "associacao desportiva",
    "atletico clube",
    "clube athletico",
];

/// Canonical key used for equality matching between query text and data.
///
/// Examples: "Palmeiras-SP", "palmeiras", "Sociedade Esportiva Palmeiras"
/// and "Palmeiras" all -> "palmeiras"; "São Paulo FC" / "Sao Paulo" ->
/// "sao paulo"; "Athletico-PR" / "Athletico Paranaense" -> "athletico paranaense".
pub fn canonical_team(raw: &str) -> String {
    let stripped = strip_suffixes(raw);
    let mut norm = normalize_text(&stripped);
    // Drop legal-form prefixes (repeatedly, e.g. "Sport Club ...").
    loop {
        let mut dropped = false;
        for p in DROP_PREFIXES {
            if let Some(rest) = norm.strip_prefix(&format!("{p} ")) {
                norm = rest.to_string();
                dropped = true;
                break;
            }
        }
        if !dropped {
            break;
        }
    }
    // Drop a trailing bare "fc"/"ec"/"sa" token.
    for suffix in [" fc", " ec", " sa", " s.c"] {
        if norm.ends_with(suffix) {
            norm.truncate(norm.len() - suffix.len());
        }
    }
    alias(&norm)
}

/// Alias table: many-to-one canonical names for known clubs.
fn alias(norm: &str) -> String {
    let out: &str = match norm {
        // São Paulo variants
        "sao paulo" | "sao paulo fc" | "saopaulo" => "sao paulo",
        // Atlético Mineiro vs Atlético-PR vs Atlético-GO etc.
        "atletico mineiro" | "atletico mg" | "gallo" | "galo" => "atletico mineiro",
        "atletico paranaense"
        | "atletico pr"
        | "athletico paranaense"
        | "athletico pr"
        | "athletico" => "athletico paranaense",
        "atletico goianiense" | "atletico go" => "atletico goianiense",
        "atletico" => "atletico", // ambiguous; keep as-is
        // Corinthians legal name
        "corinthians paulista" => "corinthians",
        // Flamengo / Fluminense / Botafogo legal forms
        "flamengo" | "club de regatas do flamengo" => "flamengo",
        "fluminense" | "fluminense fc" => "fluminense",
        "botafogo" | "botafogo de futebol e regatas" | "botafogo fr" => "botafogo",
        "vasco" | "vasco da gama" | "club de regatas vasco da gama" => "vasco",
        "gremio" | "gremio fbpa" | "gremio porto alegrense" => "gremio",
        "internacional" | "sport club internacional" => "internacional",
        "cruzeiro" | "cruzeiro esporte clube" => "cruzeiro",
        "santos" | "santos fc" | "santos futebol clube" => "santos",
        "palmeiras" | "palmeiras sa" => "palmeiras",
        "sport" | "sport recife" | "sport clube do recife" => "sport",
        "bahia" | "esporte clube bahia" => "bahia",
        "fortaleza" | "fortaleza esporte clube" => "fortaleza",
        "ceara" | "ceara sporting club" => "ceara",
        _ => norm,
    };
    out.to_string()
}

/// Does `query` refer to the team whose raw name is `raw`?
pub fn team_matches(query: &str, raw: &str) -> bool {
    if query.trim().is_empty() || raw.trim().is_empty() {
        return false;
    }
    let qc = canonical_team(query);
    let rc = canonical_team(raw);
    if qc == rc {
        return true;
    }
    // Fall back to substring on normalized (non-canonical) forms, so
    // "Corinthians Paulista" still matches "Corinthians".
    let qn = normalize_text(query);
    let rn = normalize_text(raw);
    qn.len() >= 3 && (rn.contains(&qn) || qn.contains(&rn))
}

/// A parsed calendar date, comparable and ISO-formattable.
#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, serde::Serialize, serde::Deserialize,
)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Date {
    pub fn new(year: i32, month: u32, day: u32) -> Option<Date> {
        if !(1..=12).contains(&month) || day < 1 || day > 31 || year < 1900 || year > 2100 {
            return None;
        }
        Some(Date { year, month, day })
    }
    pub fn iso(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Parse "2023-09-24", "2023-09-24 18:30:00", "29/03/2003", "2003/03/29".
pub fn parse_date(raw: &str) -> Option<Date> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let date_part = s.split([' ', 'T']).next()?.trim();
    let parts: Vec<&str> = date_part.split(|c| c == '-' || c == '/').collect();
    if parts.len() != 3 {
        return None;
    }
    let (a, b, c): (i32, i32, i32) = (
        parts[0].parse().ok()?,
        parts[1].parse().ok()?,
        parts[2].parse().ok()?,
    );
    // Year first (ISO / YYYY/MM/DD) or year last (DD/MM/YYYY).
    let (y, m, d) = if a > 31 {
        (a, b, c)
    } else if c > 31 {
        (c, b, a)
    } else {
        return None; // ambiguous, reject rather than guess
    };
    Date::new(y, m as u32, d as u32)
}

/// Parse an integer written as "2", "2.0", or "" (None). Used for goal /
/// stat columns, some files write floats.
pub fn parse_int(raw: &str) -> Option<i64> {
    let s = raw.trim().trim_matches('"');
    if s.is_empty() || s == "-" {
        return None;
    }
    if let Ok(v) = s.parse::<i64>() {
        return Some(v);
    }
    s.parse::<f64>().ok().map(|v| v as i64)
}

/// Canonical competition name for a source file / tournament value.
pub fn canonical_competition(source: &str, tournament: &str) -> String {
    match source {
        "Brasileirao_Matches.csv" | "novo_campeonato_brasileiro.csv" => "Brasileirão".to_string(),
        "Brazilian_Cup_Matches.csv" => "Copa do Brasil".to_string(),
        "Libertadores_Matches.csv" => "Copa Libertadores".to_string(),
        _ => {
            let t = normalize_text(tournament);
            match t.as_str() {
                "serie a" => "Brasileirão".to_string(),
                "copa do brasil" => "Copa do Brasil".to_string(),
                "copa libertadores" | "libertadores" => "Copa Libertadores".to_string(),
                other => {
                    // Title-case fallback, preserving original accents is not
                    // possible from the normalized form, so keep original trimmed.
                    let _ = other;
                    tournament.trim().to_string()
                }
            }
        }
    }
}

/// Does a competition query ("brasileirao", "Serie A", "libertadores",
/// "copa do brasil") match a canonical competition name?
pub fn competition_matches(query: &str, canonical: &str) -> bool {
    let q = normalize_text(query);
    let c = normalize_text(canonical);
    if q.is_empty() || c.is_empty() {
        return false;
    }
    q == c
        || c.contains(&q)
        || q.contains(&c)
        || (q == "serie a" && c == "brasileirao")
        || (q == "brasileirao" && c == "serie a")
        || (q == "libertadores" && c == "copa libertadores")
        || (q == "copa libertadores" && c == "libertadores")
        || (q == "copa do brasil" && c == "copa do brasil")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_variants() {
        assert_eq!(canonical_team("Palmeiras-SP"), "palmeiras");
        assert_eq!(canonical_team("Palmeiras"), "palmeiras");
        assert_eq!(canonical_team("São Paulo FC"), "sao paulo");
        assert_eq!(canonical_team("Sao Paulo"), "sao paulo");
        assert_eq!(
            canonical_team("Sport Club Corinthians Paulista"),
            "corinthians"
        );
        assert_eq!(canonical_team("Athletico-PR"), "athletico paranaense");
        assert_eq!(
            canonical_team("Athletico Paranaense"),
            "athletico paranaense"
        );
        assert_eq!(canonical_team("Nacional (URU)"), "nacional");
        assert_eq!(canonical_team("Barcelona-EQU"), "barcelona");
        assert_eq!(canonical_team("América - MG"), "america");
        assert_eq!(canonical_team("Grêmio"), "gremio");
    }
    #[test]
    fn dates() {
        assert_eq!(
            parse_date("2023-09-24 18:30:00").unwrap().iso(),
            "2023-09-24"
        );
        assert_eq!(parse_date("29/03/2003").unwrap().iso(), "2003-03-29");
        assert_eq!(parse_date("2003/03/29").unwrap().iso(), "2003-03-29");
        assert!(parse_date("not a date").is_none());
        assert!(parse_date("2023-13-01").is_none());
    }
    #[test]
    fn ints_and_competitions() {
        assert_eq!(parse_int("2.0"), Some(2));
        assert_eq!(parse_int(""), None);
        assert!(competition_matches("Serie A", "Brasileirão"));
        assert!(competition_matches("libertadores", "Copa Libertadores"));
        assert!(!competition_matches("Serie B", "Brasileirão"));
    }
}

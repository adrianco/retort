//! Team-name normalization and date parsing.
//! Handles state suffixes ("Palmeiras-SP", "Palmeiras - SP"), parenthetical
//! country tags ("Nacional (URU)"), generic club words ("Sport Club ..."),
//! accent-insensitivity ("São Paulo" == "Sao Paulo") and known aliases
//! ("Vasco da Gama" == "Vasco", "Athletico Paranaense" == "Athletico-PR").

pub fn strip_accents(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => out.push('a'),
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => out.push('A'),
            'è' | 'é' | 'ê' | 'ë' => out.push('e'),
            'È' | 'É' | 'Ê' | 'Ë' => out.push('E'),
            'ì' | 'í' | 'î' | 'ï' => out.push('i'),
            'Ì' | 'Í' | 'Î' | 'Ï' => out.push('I'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => out.push('o'),
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' => out.push('O'),
            'ù' | 'ú' | 'û' | 'ü' => out.push('u'),
            'Ù' | 'Ú' | 'Û' | 'Ü' => out.push('U'),
            'ý' | 'ÿ' => out.push('y'),
            'Ý' | 'Ÿ' => out.push('Y'),
            'ç' => out.push('c'),
            'Ç' => out.push('C'),
            'ñ' => out.push('n'),
            'Ñ' => out.push('N'),
            'ø' => out.push('o'),
            'æ' => out.push_str("ae"),
            'ß' => out.push_str("ss"),
            c => out.push(c),
        }
    }
    out
}

/// Normalize a team name for comparison. Returns a space-joined token string.
/// "atletico" is intentionally NOT dropped (it distinguishes Atletico teams
/// when combined with the kept state token, e.g. "atletico mg").
pub fn normalize_team(name: &str) -> String {
    const DROP: &[&str] = &[
        "club", "clube", "esporte", "futebol", "football", "ec", "fc", "sc", "paulista",
    ];
    let lower = strip_accents(&name.to_lowercase());
    let mut tokens: Vec<String> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| t.to_string())
        .filter(|t| !DROP.contains(&t.as_str()))
        // parenthetical country codes like (URU), (EQU) in Libertadores data
        .filter(|t| {
            !matches!(
                t.as_str(),
                "uru" | "equ" | "arg" | "chi" | "col" | "par" | "per" | "ven" | "bol" | "bra"
            )
        })
        .collect();
    // Drop 2-letter state suffixes ("Palmeiras-SP" == "Palmeiras") so the
    // same club collapses to one canonical key across sources, except for
    // Atlético/América where the state is the only disambiguator.
    let keep_state = matches!(
        tokens.first().map(|s| s.as_str()),
        Some("atletico" | "athletico" | "america")
    ) && tokens.len() >= 2
        && tokens[1].len() == 2;
    let mut tokens: Vec<String> = tokens
        .into_iter()
        .filter(|t| keep_state || t.len() != 2)
        .collect();
    if keep_state {
        tokens.truncate(2);
        if tokens[0] == "athletico" {
            tokens[0] = "atletico".into();
        }
    }
    let joined = tokens.join(" ");
    let aliased = match joined.as_str() {
        "vasco da gama" | "vasco gama" => "vasco".to_string(),
        "athletico paranaense" | "atletico paranaense" => "atletico pr".to_string(),
        "atletico mineiro" => "atletico mg".to_string(),
        "atletico goianiense" => "atletico go".to_string(),
        "america mineiro" | "america minas" => "america mg".to_string(),
        "sport recife" => "sport".to_string(), // Sport-PE vs Sport Recife
        _ => joined,
    };
    aliased
}

fn token_set(s: &str) -> std::collections::HashSet<&str> {
    s.split_whitespace().collect()
}

/// Does `query` (raw user input) refer to a team whose normalized form is `candidate_norm`?
/// Subset matching lets "Palmeiras" match "palmeiras sp" and "Atlético-MG"
/// match "atletico mg", while keeping "atletico mg" distinct from "atletico pr".
pub fn team_matches(query: &str, candidate_norm: &str) -> bool {
    if query.trim().is_empty() {
        return false;
    }
    let q = normalize_team(query);
    if q.is_empty() || q == candidate_norm {
        return true;
    }
    let qs = token_set(&q);
    let cs = token_set(candidate_norm);
    if qs.is_subset(&cs) || cs.is_subset(&qs) {
        return true;
    }
    // First-token match for bare single-name queries against multi-word names,
    // e.g. "Bahia" vs "bahia feira" is NOT wanted, so only allow when the
    // candidate's distinctive head token equals and candidate has <= 2 tokens
    // and shares it as its first token.
    if qs.len() == 1 && cs.len() <= 2 {
        if let (Some(q1), Some(c1)) = (qs.iter().next(), candidate_norm.split_whitespace().next()) {
            return *q1 == c1;
        }
    }
    false
}

/// Parse ISO "2023-09-24[ HH:MM:SS]" or Brazilian "29/03/2003[ HH:MM:SS]"
/// into a comparable "YYYY-MM-DD" string. Returns None for "NA"/empty.
pub fn parse_date(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() || t == "NA" {
        return None;
    }
    let date_part = t.split_whitespace().next()?;
    if let Some((y, m, d)) = split3(date_part, '-') {
        return valid_date(y, m, d);
    }
    if let Some((d, m, y)) = split3(date_part, '/') {
        return valid_date(y, m, d);
    }
    None
}

fn split3(s: &str, sep: char) -> Option<(&str, &str, &str)> {
    let mut parts = s.split(sep);
    Some((parts.next()?, parts.next()?, parts.next()?))
}

fn valid_date(y: &str, m: &str, d: &str) -> Option<String> {
    let y: i32 = y.parse().ok()?;
    let m: u32 = m.parse().ok()?;
    let d: u32 = d.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(1900..=2100).contains(&y) {
        return None;
    }
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

pub fn year_of(date: &str) -> Option<i32> {
    date.get(0..4).and_then(|y| y.parse().ok())
}

/// Accent-insensitive, case-insensitive substring check.
pub fn contains_ci(haystack: &str, needle: &str) -> bool {
    if needle.trim().is_empty() {
        return true;
    }
    strip_accents(&haystack.to_lowercase()).contains(&strip_accents(&needle.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suffixes_and_accents() {
        assert_eq!(normalize_team("Palmeiras-SP"), "palmeiras");
        assert!(team_matches("Palmeiras", "palmeiras"));
        assert!(team_matches("São Paulo", "sao paulo"));
        assert!(team_matches("Sao Paulo", "sao paulo sp"));
        assert!(team_matches("Atlético-MG", "atletico mg"));
        assert!(!team_matches("Atlético-MG", "atletico pr"));
        assert!(team_matches("Vasco da Gama", "vasco"));
        assert!(team_matches("Nacional (URU)", "nacional"));
        assert!(team_matches("Sport-PE", "sport"));
        assert!(team_matches("Athletico Paranaense", "atletico pr"));
        assert!(!team_matches("Flamengo", "fluminense rj"));
    }
    #[test]
    fn dates() {
        assert_eq!(parse_date("2023-09-24").as_deref(), Some("2023-09-24"));
        assert_eq!(
            parse_date("2012-05-19 18:30:00").as_deref(),
            Some("2012-05-19")
        );
        assert_eq!(parse_date("29/03/2003").as_deref(), Some("2003-03-29"));
        assert_eq!(parse_date("NA"), None);
        assert_eq!(parse_date("2023-13-01"), None);
    }
}

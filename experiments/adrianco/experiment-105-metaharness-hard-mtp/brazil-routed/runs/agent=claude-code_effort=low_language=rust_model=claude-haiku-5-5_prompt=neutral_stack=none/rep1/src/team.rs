//! Team name normalisation. Handles state suffixes ("Palmeiras-SP",
//! "Atlético (MG)", "... - RJ"), accents, case, full official names and
//! the parenthetical "(antigo ...)" notes found in the cup data.

/// A normalised team reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamRef {
    /// Display name without state suffix, e.g. "Palmeiras".
    pub name: String,
    /// Folded matching key, e.g. "palmeiras" or "atletico".
    pub key: String,
    /// Two/three-letter state or country code, if present.
    pub state: Option<String>,
}

impl TeamRef {
    /// Label in the dataset's own style, e.g. "Palmeiras-SP".
    pub fn label(&self) -> String {
        match &self.state {
            Some(s) => format!("{}-{}", self.name, s),
            None => self.name.clone(),
        }
    }
}

/// Official / long-form names mapped to their short key.
const ALIASES: &[(&str, &str)] = &[
    ("sport club corinthians paulista", "corinthians"),
    ("sociedade esportiva palmeiras", "palmeiras"),
    ("clube de regatas do flamengo", "flamengo"),
    ("sao paulo futebol clube", "sao paulo"),
    ("clube atletico mineiro", "atletico"),
    ("clube atletico paranaense", "atletico"),
    ("club athletico paranaense", "atletico"),
    ("gremio foot ball porto alegrense", "gremio"),
    ("esporte clube bahia", "bahia"),
    ("cruzeiro esporte clube", "cruzeiro"),
    ("fluminense football club", "fluminense"),
    ("sport club do recife", "sport"),
    ("athletico", "atletico"),
];

/// Lower-case, strip Portuguese accents, and collapse non-alphanumerics to single spaces.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = true;
    for c in s.chars().flat_map(|c| c.to_lowercase()) {
        let c = strip_accent(c);
        if c.is_ascii_alphanumeric() {
            out.push(c);
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

fn strip_accent(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

/// Parse a raw team name from any of the datasets.
pub fn parse_team(raw: &str) -> TeamRef {
    let mut base = raw.trim();
    let mut state = None;

    // Trailing "-XX" / " - XX" (2-3 upper-case letters).
    if let Some(idx) = base.rfind('-') {
        let tail = base[idx + 1..].trim();
        if is_state_code(tail) {
            state = Some(tail.to_string());
            base = base[..idx].trim_end();
        }
    }
    // Trailing "(XX)" state code, e.g. "Nacional (URU)".
    if state.is_none() && base.ends_with(')') {
        if let Some(open) = base.rfind('(') {
            let inner = base[open + 1..base.len() - 1].trim();
            if is_state_code(inner) {
                state = Some(inner.to_string());
                base = base[..open].trim_end();
            }
        }
    }
    // Drop explanatory parentheticals such as "(antigo Esporte Clube Barreira)".
    if let Some(open) = base.find('(') {
        base = base[..open].trim_end();
    }

    let folded = fold(base);
    let key = ALIASES
        .iter()
        .find(|(long, _)| *long == folded)
        .map(|(_, short)| short.to_string())
        .unwrap_or(folded);

    TeamRef {
        name: base.to_string(),
        key,
        state,
    }
}

fn is_state_code(s: &str) -> bool {
    (2..=3).contains(&s.len()) && s.chars().all(|c| c.is_ascii_uppercase())
}

/// Whether a dataset team matches a query team.
///
/// Keys must be equal, or the query's words must be a leading run of the
/// team's words (so "Boavista" matches "Boavista Sport Club"). If both sides
/// carry a state, the states must agree (so "Atlético-MG" != "Atlético-PR").
pub fn team_matches(team: &TeamRef, query: &TeamRef) -> bool {
    if query.key.is_empty() {
        return false;
    }
    if let (Some(a), Some(b)) = (&team.state, &query.state) {
        if a != b {
            return false;
        }
    }
    if team.key == query.key {
        return true;
    }
    let team_words: Vec<&str> = team.key.split(' ').collect();
    let query_words: Vec<&str> = query.key.split(' ').collect();
    query_words.len() <= team_words.len()
        && query_words.iter().zip(&team_words).all(|(q, t)| q == t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_state_suffixes_in_every_style() {
        assert_eq!(parse_team("Palmeiras-SP").label(), "Palmeiras-SP");
        assert_eq!(parse_team("Palmeiras-SP").key, "palmeiras");
        assert_eq!(parse_team("Nacional (URU)").state.as_deref(), Some("URU"));
        assert_eq!(parse_team("Barcelona-EQU").name, "Barcelona");
        let boavista = parse_team("Boavista Sport Club (antigo Esporte Clube Barreira) - RJ");
        assert_eq!(boavista.name, "Boavista Sport Club");
        assert_eq!(boavista.state.as_deref(), Some("RJ"));
    }

    #[test]
    fn maps_long_names_and_accents() {
        assert_eq!(parse_team("Sport Club Corinthians Paulista").key, "corinthians");
        assert_eq!(parse_team("São Paulo").key, "sao paulo");
        assert_eq!(parse_team("Grêmio-RS").key, "gremio");
        assert_eq!(parse_team("Athletico-PR").key, "atletico");
    }

    #[test]
    fn matches_variants_and_respects_states() {
        let dataset = parse_team("Palmeiras-SP");
        assert!(team_matches(&dataset, &parse_team("palmeiras")));
        assert!(team_matches(&dataset, &parse_team("Sociedade Esportiva Palmeiras")));
        assert!(!team_matches(&dataset, &parse_team("Flamengo")));

        let mg = parse_team("Atlético-MG");
        let pr = parse_team("Atlético-PR");
        assert!(!team_matches(&pr, &mg));
        assert!(team_matches(&mg, &parse_team("Atletico")));

        let boavista = parse_team("Boavista Sport Club - RJ");
        assert!(team_matches(&boavista, &parse_team("Boavista")));
        assert!(!team_matches(&boavista, &parse_team("")));
    }
}

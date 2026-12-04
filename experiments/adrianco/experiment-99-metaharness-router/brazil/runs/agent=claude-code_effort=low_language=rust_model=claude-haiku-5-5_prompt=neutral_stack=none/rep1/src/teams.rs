//! Team name normalisation.
//!
//! The datasets name the same club in several ways: `Palmeiras-SP`, `Palmeiras`,
//! `Sport Club Corinthians Paulista`, `Boavista Sport Club (antigo ...) - RJ`,
//! `Nacional (URU)`, `São Paulo` / `Sao Paulo`. `parse_team` maps each raw name to a
//! display name and a stable lookup key (lowercase ASCII, no accents, no suffix).

use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// Base names shared by several clubs. Their key keeps the state/country qualifier
/// so that e.g. `Atlético-MG` and `Atlético-PR` stay distinct.
const AMBIGUOUS_BASES: &[&str] = &["atletico", "america", "nacional", "guarani"];

/// Full-name and historical variants mapped to one canonical key (keys are folded).
const ALIASES: &[(&str, &str)] = &[
    ("sport club corinthians paulista", "corinthians"),
    ("sociedade esportiva palmeiras", "palmeiras"),
    ("clube de regatas do flamengo", "flamengo"),
    ("sao paulo futebol clube", "sao paulo"),
    ("gremio foot ball porto alegrense", "gremio"),
    ("athletico paranaense", "athletico"),
    ("club athletico paranaense", "athletico"),
    ("atletico paranaense", "athletico"),
    ("atletico pr", "athletico"),
    ("atletico mineiro", "atletico mg"),
    ("esporte clube bahia", "bahia"),
    ("sport club do recife", "sport"),
    ("vasco", "vasco da gama"),
    ("vasco da gama rj", "vasco da gama"),
    ("fortaleza fc", "fortaleza"),
    ("ec bahia", "bahia"),
    ("cr flamengo", "flamengo"),
    ("sc corinthians", "corinthians"),
    ("sc internacional", "internacional"),
    ("red bull bragantino", "bragantino"),
    ("ec juventude", "juventude"),
    ("atletico goianiense", "atletico go"),
    ("atletico clube goianiense", "atletico go"),
    ("sc recife", "sport"),
];

/// A raw team name resolved to a display name and a lookup key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamName {
    pub display: String,
    pub key: String,
}

/// Lowercases, strips accents and turns punctuation into single spaces.
/// `"São Paulo-SP"` and `"sao paulo sp"` fold to the same text.
pub fn fold_text(input: &str) -> String {
    let decomposed: String = input.nfd().filter(|c| !is_combining_mark(*c)).collect();
    let mapped: String = decomposed
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    mapped.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Normalises a raw team name from any dataset (or a user query).
pub fn parse_team(raw: &str) -> TeamName {
    let trimmed = raw.trim();
    let (before_suffix, state) = split_state_suffix(trimmed);
    let (base, qualifiers) = strip_parentheticals(&before_suffix);

    let collapsed = base.split_whitespace().collect::<Vec<_>>().join(" ");
    let display = if collapsed.is_empty() {
        trimmed.to_string()
    } else {
        collapsed
    };

    let mut key = alias(&fold_text(&display));
    if AMBIGUOUS_BASES.contains(&key.as_str()) {
        let qualifier = state.or_else(|| qualifiers.into_iter().find(|q| q.len() <= 3));
        if let Some(q) = qualifier {
            key = alias(&format!("{key} {}", fold_text(&q)));
        }
    }
    TeamName { display, key }
}

fn alias(key: &str) -> String {
    ALIASES
        .iter()
        .find(|(from, _)| *from == key)
        .map(|(_, to)| (*to).to_string())
        .unwrap_or_else(|| key.to_string())
}

/// Brazilian state codes, used to recognise a bare trailing state (`Vasco da Gama RJ`).
const BRAZIL_STATES: &[&str] = &[
    "AC", "AL", "AP", "AM", "BA", "CE", "DF", "ES", "GO", "MA", "MT", "MS", "MG", "PA", "PB", "PR",
    "PE", "PI", "RJ", "RN", "RS", "RO", "RR", "SC", "SP", "SE", "TO",
];

/// Removes a trailing `-XX` / ` - XX` state or country code (2–3 letters), or a bare
/// trailing Brazilian state code (` RJ`).
fn split_state_suffix(s: &str) -> (String, Option<String>) {
    if let Some(idx) = s.rfind('-') {
        let code = s[idx + 1..].trim();
        if (2..=3).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphabetic()) {
            return (s[..idx].trim_end().to_string(), Some(code.to_string()));
        }
    }
    if let Some(idx) = s.rfind(' ') {
        let code = &s[idx + 1..];
        if BRAZIL_STATES.contains(&code) && idx > 0 {
            return (s[..idx].trim_end().to_string(), Some(code.to_string()));
        }
    }
    (s.to_string(), None)
}

/// Removes `( ... )` groups and returns their contents as qualifiers.
fn strip_parentheticals(s: &str) -> (String, Vec<String>) {
    let mut base = String::new();
    let mut qualifiers = Vec::new();
    let mut in_paren = false;
    let mut buf = String::new();
    for c in s.chars() {
        if in_paren {
            if c == ')' {
                in_paren = false;
                qualifiers.push(std::mem::take(&mut buf).trim().to_string());
            } else {
                buf.push(c);
            }
        } else if c == '(' {
            in_paren = true;
        } else {
            base.push(c);
        }
    }
    if in_paren {
        // Unclosed parenthesis: keep the text rather than silently dropping it.
        base.push('(');
        base.push_str(&buf);
    }
    (base, qualifiers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(raw: &str) -> String {
        parse_team(raw).key
    }

    #[test]
    fn state_suffix_and_plain_name_match() {
        assert_eq!(key("Flamengo-RJ"), key("Flamengo"));
        assert_eq!(key("Palmeiras-SP"), "palmeiras");
    }

    #[test]
    fn accents_are_ignored() {
        assert_eq!(key("São Paulo-SP"), key("Sao Paulo"));
        assert_eq!(key("Grêmio"), "gremio");
        assert_eq!(key("Fortaleza Esporte Clube"), "fortaleza esporte clube");
    }

    #[test]
    fn full_club_names_map_to_short_form() {
        assert_eq!(key("Sport Club Corinthians Paulista"), "corinthians");
        assert_eq!(key("Sociedade Esportiva Palmeiras"), "palmeiras");
    }

    #[test]
    fn parenthetical_qualifiers_are_removed() {
        let parsed = parse_team("Boavista Sport Club (antigo Esporte Clube Barreira) - RJ");
        assert_eq!(parsed.display, "Boavista Sport Club");
        assert_eq!(parsed.key, "boavista sport club");
    }

    #[test]
    fn ambiguous_names_keep_their_state() {
        assert_eq!(key("Atletico-MG"), "atletico mg");
        assert_eq!(key("Atlético Mineiro"), "atletico mg");
        assert_eq!(key("Atlético-PR"), "athletico");
        assert_eq!(key("América - MG"), "america mg");
        assert_ne!(key("America-RN"), key("America-MG"));
        assert_eq!(key("Nacional (URU)"), "nacional uru");
    }

    #[test]
    fn athletico_variants_are_one_team() {
        assert_eq!(key("Athletico-PR"), key("Athletico Paranaense"));
    }

    #[test]
    fn empty_input_gives_empty_key() {
        assert_eq!(key("   "), "");
    }
}

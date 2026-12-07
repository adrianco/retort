//! Team-name parsing and normalisation.
//!
//! The datasets spell the same club in several ways: `"Palmeiras-SP"`,
//! `"Palmeiras"`, `"América - MG"`, `"Sport Club Corinthians Paulista"` or
//! `"Boavista Sport Club (antigo Esporte Clube Barreira) - RJ"`. [`parse_team`]
//! reduces each spelling to a base name plus an optional state code so that
//! names from different files compare equal.

use std::fmt;

/// A normalised team identity: a folded base name plus an optional state (UF).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TeamName {
    pub base: String,
    pub state: Option<String>,
}

impl TeamName {
    /// Stable grouping key (`"flamengo|RJ"` or `"flamengo"` when no state is known).
    pub fn key(&self) -> String {
        match &self.state {
            Some(state) => format!("{}|{}", self.base, state),
            None => self.base.clone(),
        }
    }

    /// Whether `self` (a dataset team) satisfies `query` (a user-supplied team).
    ///
    /// Base names must be equal. A state only discriminates when both sides
    /// have one, so `"Atletico"` matches every Atlético while `"Atletico-MG"`
    /// matches only the Minas Gerais club (and stateless records of the name).
    pub fn matches(&self, query: &TeamName) -> bool {
        self.base == query.base
            && match (&self.state, &query.state) {
                (Some(a), Some(b)) => a == b,
                _ => true,
            }
    }
}

impl fmt::Display for TeamName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let title: Vec<String> = self
            .base
            .split(' ')
            .map(|word| {
                let mut chars = word.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().chain(chars).collect(),
                    None => String::new(),
                }
            })
            .collect();
        write!(f, "{}", title.join(" "))?;
        if let Some(state) = &self.state {
            write!(f, "-{state}")?;
        }
        Ok(())
    }
}

/// Folds text for accent-, case- and whitespace-insensitive comparison.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match fold_accent(ch) {
            Some(plain) => out.push(plain),
            None => out.extend(ch.to_lowercase()),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fold_accent(ch: char) -> Option<char> {
    Some(match ch {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
        'ç' | 'Ç' => 'c',
        'ñ' | 'Ñ' => 'n',
        _ => return None,
    })
}

/// Brazilian state codes; a bare trailing code is only read as a state when it is one of these.
const UF_CODES: &[&str] = &[
    "AC", "AL", "AP", "AM", "BA", "CE", "DF", "ES", "GO", "MA", "MT", "MS", "MG", "PA", "PB", "PR",
    "PE", "PI", "RJ", "RN", "RS", "RO", "RR", "SC", "SP", "SE", "TO",
];

/// Known name variants mapped to `(base, default_state)`. Keys are folded.
const ALIASES: &[(&str, &str, Option<&str>)] = &[
    ("fortaleza fc", "fortaleza", None),
    ("ec bahia", "bahia", None),
    ("athletico paranaense", "atletico", Some("PR")),
    ("sport club corinthians paulista", "corinthians", None),
    ("sociedade esportiva palmeiras", "palmeiras", None),
    ("clube de regatas do flamengo", "flamengo", None),
    ("sao paulo futebol clube", "sao paulo", None),
    ("sport club internacional", "internacional", None),
    ("gremio foot-ball porto alegrense", "gremio", None),
    ("cruzeiro esporte clube", "cruzeiro", None),
    ("fluminense football club", "fluminense", None),
    ("botafogo de futebol e regatas", "botafogo", None),
    ("vasco da gama", "vasco", None),
    ("athletico", "atletico", Some("PR")),
    ("atletico paranaense", "atletico", Some("PR")),
    ("atletico goianiense", "atletico", Some("GO")),
    ("red bull bragantino", "bragantino", None),
    ("ec juventude", "juventude", Some("RS")),
    ("atletico mineiro", "atletico", Some("MG")),
    ("america mineiro", "america", Some("MG")),
];

/// Parses any dataset spelling of a team name into a [`TeamName`].
pub fn parse_team(raw: &str) -> TeamName {
    let without_notes = strip_parentheticals(raw);
    let (name_part, suffix_state) = split_state(without_notes.trim());
    let folded = fold(name_part);
    let folded = folded.trim_matches(|c: char| c == '-' || c == ' ');

    match ALIASES.iter().find(|(from, _, _)| *from == folded) {
        Some((_, base, default_state)) => TeamName {
            base: (*base).to_string(),
            state: suffix_state.or_else(|| default_state.map(str::to_string)),
        },
        None => TeamName {
            base: folded.to_string(),
            state: suffix_state,
        },
    }
}

/// Removes `( ... )` annotations such as `"(URU)"` or `"(antigo ...)"`.
fn strip_parentheticals(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut depth = 0usize;
    for ch in raw.chars() {
        match ch {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

/// Splits a trailing state code: `"Sport-PE"` or `"America - MG"` (any two
/// letters after a hyphen) or `"Botafogo Rj"` (a known UF code after a space).
fn split_state(name: &str) -> (&str, Option<String>) {
    if let Some(idx) = name.rfind('-') {
        let head = name[..idx].trim_end();
        let tail = name[idx + 1..].trim();
        if !head.is_empty() && tail.len() == 2 && tail.chars().all(|c| c.is_ascii_alphabetic()) {
            return (head, Some(tail.to_ascii_uppercase()));
        }
    }
    if let Some(idx) = name.rfind(' ') {
        let head = name[..idx].trim_end();
        let tail = name[idx + 1..].trim();
        if !head.is_empty() && UF_CODES.contains(&tail.to_ascii_uppercase().as_str()) {
            return (head, Some(tail.to_ascii_uppercase()));
        }
    }
    (name, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_state_suffix_when_parsed_then_base_and_state_are_split() {
        let team = parse_team("Palmeiras-SP");
        assert_eq!(team.base, "palmeiras");
        assert_eq!(team.state.as_deref(), Some("SP"));
    }

    #[test]
    fn given_spaced_state_suffix_when_parsed_then_state_is_detected() {
        let team = parse_team("América - MG");
        assert_eq!(team.base, "america");
        assert_eq!(team.state.as_deref(), Some("MG"));
    }

    #[test]
    fn given_accented_name_when_parsed_then_accents_are_folded() {
        assert_eq!(parse_team("Grêmio-RS").base, "gremio");
        assert_eq!(parse_team("São Paulo").base, "sao paulo");
    }

    #[test]
    fn given_long_form_name_when_parsed_then_alias_applies() {
        let team = parse_team("Sport Club Corinthians Paulista");
        assert_eq!(team.base, "corinthians");
        assert_eq!(parse_team("Athletico-PR").key(), "atletico|PR");
    }

    #[test]
    fn given_space_separated_state_when_parsed_then_it_is_detected() {
        let team = parse_team("Vasco Da Gama Rj");
        assert_eq!(team.base, "vasco");
        assert_eq!(team.state.as_deref(), Some("RJ"));
        assert_eq!(parse_team("Fortaleza Fc").base, "fortaleza");
        assert_eq!(parse_team("Atletico Paranaense").key(), "atletico|PR");
    }

    #[test]
    fn given_parenthetical_note_when_parsed_then_it_is_ignored() {
        let team = parse_team("Boavista Sport Club (antigo Esporte Clube Barreira) - RJ");
        assert_eq!(team.base, "boavista sport club");
        assert_eq!(team.state.as_deref(), Some("RJ"));
        assert_eq!(parse_team("Nacional (URU)").base, "nacional");
    }

    #[test]
    fn given_hyphenated_name_without_state_when_parsed_then_hyphen_is_kept() {
        let team = parse_team("Barcelona-EQU");
        assert_eq!(team.base, "barcelona-equ");
        assert_eq!(team.state, None);
    }

    #[test]
    fn given_stateless_query_when_matching_then_any_state_matches() {
        let stored = parse_team("Atletico-GO");
        assert!(stored.matches(&parse_team("Atlético")));
        assert!(!stored.matches(&parse_team("Atletico-MG")));
    }

    #[test]
    fn given_display_when_formatted_then_title_cased_with_state() {
        assert_eq!(parse_team("sao paulo-sp").to_string(), "Sao Paulo-SP");
    }
}

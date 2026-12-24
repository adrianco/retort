//! CSV loading and team/date normalisation for all six datasets.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub date: String, // ISO yyyy-mm-dd, "" when unknown
    pub datetime: String,
    pub home_team: String,
    pub away_team: String,
    pub home_goal: i32,
    pub away_goal: i32,
    pub season: i32,
    pub competition: String, // e.g. "Brasileirao Serie A", "Copa do Brasil", "Serie A"
    pub source: String,      // file stem
    pub round: Option<i32>,
    pub stage: Option<String>,
    pub stadium: Option<String>,
    pub home_corners: Option<f64>,
    pub away_corners: Option<f64>,
    pub home_shots: Option<f64>,
    pub away_shots: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    pub id: i64,
    pub name: String,
    pub age: Option<i32>,
    pub nationality: String,
    pub overall: Option<i32>,
    pub potential: Option<i32>,
    pub club: String,
    pub position: String,
    pub jersey: Option<i32>,
}

#[derive(Debug, Default)]
pub struct Store {
    pub matches: Vec<Match>,
    pub players: Vec<Player>,
    pub files_loaded: Vec<String>,
}

impl Store {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let mut store = Store::default();
        let files: Vec<(&str, fn(&Path, &mut Store) -> Result<(), String>)> = vec![
            ("Brasileirao_Matches.csv", load_brasileirao),
            ("Brazilian_Cup_Matches.csv", load_cup),
            ("Libertadores_Matches.csv", load_libertadores),
            ("BR-Football-Dataset.csv", load_br_football),
            ("novo_campeonato_brasileiro.csv", load_novo),
            ("fifa_data.csv", load_fifa),
        ];
        for (name, loader) in files {
            let path = dir.join(name);
            if !path.exists() {
                return Err(format!("missing data file: {}", path.display()));
            }
            loader(&path, &mut store)?;
            store.files_loaded.push(name.to_string());
        }
        Ok(store)
    }
    pub fn count_by_source(&self, source: &str) -> usize {
        self.matches.iter().filter(|m| m.source == source).count()
    }
}

/// Parse a CSV file into records (first record is the header).
/// Handles quoted fields, embedded commas/quotes, CRLF and a leading BOM.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut records = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' && field.is_empty() {
            in_quotes = true;
        } else if c == ',' {
            row.push(std::mem::take(&mut field));
        } else if c == '\n' {
            row.push(std::mem::take(&mut field));
            if row.iter().any(|f| !f.trim().is_empty()) {
                records.push(std::mem::take(&mut row));
            }
        } else if c == '\r' {
            // CRLF handled by the '\n' that follows.
        } else {
            field.push(c);
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        if row.iter().any(|f| !f.trim().is_empty()) {
            records.push(row);
        }
    }
    records
}

fn read_records(path: &Path) -> Result<Vec<Vec<String>>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    Ok(parse_csv(&text))
}

fn header_map(records: &[Vec<String>]) -> std::collections::HashMap<String, usize> {
    let mut map = std::collections::HashMap::new();
    if let Some(header) = records.first() {
        for (i, h) in header.iter().enumerate() {
            map.insert(h.trim().trim_matches('"').to_string(), i);
        }
    }
    map
}

fn get<'a>(row: &'a [String], map: &std::collections::HashMap<String, usize>) -> Option<&'a str> {
    map.get(row[0].as_str())
        .and_then(|i| row.get(*i))
        .map(|s| s.as_str())
}
fn get_col<'a>(
    row: &'a [String],
    map: &std::collections::HashMap<String, usize>,
    key: &str,
) -> Option<&'a str> {
    map.get(key).and_then(|i| row.get(*i)).map(|s| s.as_str())
}
fn parse_int(s: Option<&str>) -> Option<i32> {
    s.and_then(|v| {
        v.trim()
            .parse::<i32>()
            .ok()
            .or_else(|| v.trim().parse::<f64>().ok().map(|f| f as i32))
    })
}
fn parse_f64(s: Option<&str>) -> Option<f64> {
    s.and_then(|v| v.trim().parse::<f64>().ok())
}

fn base_match(
    home: &str,
    away: &str,
    hg: i32,
    ag: i32,
    season: i32,
    competition: &str,
    source: &str,
) -> Match {
    Match {
        date: String::new(),
        datetime: String::new(),
        home_team: home.to_string(),
        away_team: away.to_string(),
        home_goal: hg,
        away_goal: ag,
        season,
        competition: competition.to_string(),
        source: source.to_string(),
        round: None,
        stage: None,
        stadium: None,
        home_corners: None,
        away_corners: None,
        home_shots: None,
        away_shots: None,
    }
}

fn load_brasileirao(path: &Path, store: &mut Store) -> Result<(), String> {
    let records = read_records(path)?;
    let map = header_map(&records);
    for row in &records[1..] {
        let dt = get_col(row, &map, "datetime").unwrap_or("");
        let mut m = base_match(
            get_col(row, &map, "home_team").unwrap_or(""),
            get_col(row, &map, "away_team").unwrap_or(""),
            parse_int(get_col(row, &map, "home_goal")).unwrap_or(0),
            parse_int(get_col(row, &map, "away_goal")).unwrap_or(0),
            parse_int(get_col(row, &map, "season")).unwrap_or(0),
            "Brasileirao Serie A",
            "Brasileirao_Matches",
        );
        m.datetime = dt.to_string();
        m.date = parse_date(dt).unwrap_or_default();
        m.round = parse_int(get_col(row, &map, "round"));
        store.matches.push(m);
    }
    Ok(())
}

fn load_cup(path: &Path, store: &mut Store) -> Result<(), String> {
    let records = read_records(path)?;
    let map = header_map(&records);
    for row in &records[1..] {
        let dt = get_col(row, &map, "datetime").unwrap_or("");
        let mut m = base_match(
            get_col(row, &map, "home_team").unwrap_or(""),
            get_col(row, &map, "away_team").unwrap_or(""),
            parse_int(get_col(row, &map, "home_goal")).unwrap_or(0),
            parse_int(get_col(row, &map, "away_goal")).unwrap_or(0),
            parse_int(get_col(row, &map, "season")).unwrap_or(0),
            "Copa do Brasil",
            "Brazilian_Cup_Matches",
        );
        m.datetime = dt.to_string();
        m.date = parse_date(dt).unwrap_or_default();
        m.round = parse_int(get_col(row, &map, "round"));
        store.matches.push(m);
    }
    Ok(())
}

fn load_libertadores(path: &Path, store: &mut Store) -> Result<(), String> {
    let records = read_records(path)?;
    let map = header_map(&records);
    for row in &records[1..] {
        let dt = get_col(row, &map, "datetime").unwrap_or("");
        let mut m = base_match(
            get_col(row, &map, "home_team").unwrap_or(""),
            get_col(row, &map, "away_team").unwrap_or(""),
            parse_int(get_col(row, &map, "home_goal")).unwrap_or(0),
            parse_int(get_col(row, &map, "away_goal")).unwrap_or(0),
            parse_int(get_col(row, &map, "season")).unwrap_or(0),
            "Copa Libertadores",
            "Libertadores_Matches",
        );
        m.datetime = dt.to_string();
        m.date = parse_date(dt).unwrap_or_default();
        m.stage = get_col(row, &map, "stage")
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string());
        store.matches.push(m);
    }
    Ok(())
}

fn load_br_football(path: &Path, store: &mut Store) -> Result<(), String> {
    let records = read_records(path)?;
    let map = header_map(&records);
    for row in &records[1..] {
        let date = get_col(row, &map, "date").unwrap_or("");
        let mut m = base_match(
            get_col(row, &map, "home").unwrap_or(""),
            get_col(row, &map, "away").unwrap_or(""),
            parse_int(get_col(row, &map, "home_goal")).unwrap_or(0),
            parse_int(get_col(row, &map, "away_goal")).unwrap_or(0),
            // Season derived from the date's year.
            parse_int(Some(&date[..4.min(date.len())])).unwrap_or(0),
            get_col(row, &map, "tournament").unwrap_or("Unknown"),
            "BR-Football-Dataset",
        );
        m.datetime = format!("{} {}", date, get_col(row, &map, "time").unwrap_or(""));
        m.date = parse_date(date).unwrap_or_default();
        m.home_corners = parse_f64(get_col(row, &map, "home_corner"));
        m.away_corners = parse_f64(get_col(row, &map, "away_corner"));
        m.home_shots = parse_f64(get_col(row, &map, "home_shots"));
        m.away_shots = parse_f64(get_col(row, &map, "away_shots"));
        store.matches.push(m);
    }
    Ok(())
}

fn load_novo(path: &Path, store: &mut Store) -> Result<(), String> {
    let records = read_records(path)?;
    let map = header_map(&records);
    for row in &records[1..] {
        let dt = get_col(row, &map, "Data").unwrap_or("");
        let mut m = base_match(
            get_col(row, &map, "Equipe_mandante").unwrap_or(""),
            get_col(row, &map, "Equipe_visitante").unwrap_or(""),
            parse_int(get_col(row, &map, "Gols_mandante")).unwrap_or(0),
            parse_int(get_col(row, &map, "Gols_visitante")).unwrap_or(0),
            parse_int(get_col(row, &map, "Ano")).unwrap_or(0),
            "Brasileirao Serie A",
            "novo_campeonato_brasileiro",
        );
        m.datetime = dt.to_string();
        m.date = parse_date(dt).unwrap_or_default();
        m.round = parse_int(get_col(row, &map, "Rodada"));
        m.stadium = get_col(row, &map, "Arena")
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string());
        store.matches.push(m);
    }
    Ok(())
}

fn load_fifa(path: &Path, store: &mut Store) -> Result<(), String> {
    let records = read_records(path)?;
    let map = header_map(&records);
    for row in &records[1..] {
        // First column is an unnamed index; header map covers named columns.
        let _ = get(row, &map);
        store.players.push(Player {
            id: get_col(row, &map, "ID")
                .and_then(|v| v.trim().parse::<i64>().ok())
                .unwrap_or(0),
            name: get_col(row, &map, "Name").unwrap_or("").to_string(),
            age: parse_int(get_col(row, &map, "Age")),
            nationality: get_col(row, &map, "Nationality").unwrap_or("").to_string(),
            overall: parse_int(get_col(row, &map, "Overall")),
            potential: parse_int(get_col(row, &map, "Potential")),
            club: get_col(row, &map, "Club").unwrap_or("").to_string(),
            position: get_col(row, &map, "Position").unwrap_or("").to_string(),
            jersey: parse_int(get_col(row, &map, "Jersey Number")),
        });
    }
    Ok(())
}

/// Parse `yyyy-mm-dd[ hh:mm:ss]`, `dd/mm/yyyy` or `dd/mm/yyyy hh:mm`.
/// Returns ISO `yyyy-mm-dd`, or `None` when unrecognised.
pub fn parse_date(input: &str) -> Option<String> {
    let s = input.trim();
    let (date_part, _) = match s.split_once(' ') {
        Some((d, _)) => (d, ()),
        None => (s, ()),
    };
    if let Some((y, rest)) = date_part.split_once('-') {
        let mut parts = rest.split('-');
        let (m, d) = (parts.next()?, parts.next()?);
        if y.len() == 4 && m.len() == 2 && d.len() == 2 {
            return Some(format!("{}-{}-{}", y, m, d));
        }
        return None;
    }
    if let Some((d, rest)) = date_part.split_once('/') {
        let mut parts = rest.split('/');
        let (m, y) = (parts.next()?, parts.next()?);
        if y.len() == 4 {
            return Some(format!("{}-{:0>2}-{:0>2}", y, m, d));
        }
    }
    None
}

/// Lower-case, accent-fold, drop punctuation/parentheticals.
pub fn normalize_text(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let folded = match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            'ñ' | 'Ñ' => 'n',
            _ => c,
        };
        if folded.is_alphanumeric() {
            out.extend(folded.to_lowercase());
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.trim().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// (needle, canonical id, display name). Longer / state-specific needles
/// come first so "atletico mg" beats a generic "atletico".
pub const TEAM_ALIASES: &[(&str, &str, &str)] = &[
    ("atletico mineiro", "atletico mineiro", "Atletico Mineiro"),
    ("atletico mg", "atletico mineiro", "Atletico Mineiro"),
    (
        "athletico paranaense",
        "athletico paranaense",
        "Athletico Paranaense",
    ),
    (
        "atletico pr",
        "athletico paranaense",
        "Athletico Paranaense",
    ),
    ("america mineiro", "america mg", "America-MG"),
    ("america mg", "america mg", "America-MG"),
    ("america rio", "america rn", "America-RN"),
    (
        "sport club corinthians paulista",
        "corinthians",
        "Corinthians",
    ),
    ("corinthians", "corinthians", "Corinthians"),
    ("sao paulo futebol clube", "sao paulo", "Sao Paulo"),
    ("sao paulo fc", "sao paulo", "Sao Paulo"),
    ("sao paulo", "sao paulo", "Sao Paulo"),
    ("palmeiras", "palmeiras", "Palmeiras"),
    ("flamengo", "flamengo", "Flamengo"),
    ("fluminense", "fluminense", "Fluminense"),
    ("botafogo de futebol e regatas", "botafogo", "Botafogo"),
    ("botafogo", "botafogo", "Botafogo"),
    ("gremio fbpa", "gremio", "Gremio"),
    ("gremio", "gremio", "Gremio"),
    ("santos fc", "santos", "Santos"),
    ("santos", "santos", "Santos"),
    ("internacional", "internacional", "Internacional"),
    ("sport club internacional", "internacional", "Internacional"),
    ("cruzeiro", "cruzeiro", "Cruzeiro"),
    ("vasco da gama", "vasco", "Vasco da Gama"),
    ("vasco", "vasco", "Vasco da Gama"),
    ("portuguesa", "portuguesa", "Portuguesa"),
    ("fluminense", "fluminense", "Fluminense"),
    ("sport recife", "sport recife", "Sport Recife"),
    ("sport", "sport recife", "Sport Recife"),
    ("criciuma", "criciuma", "Criciuma"),
    ("coritiba", "coritiba", "Coritiba"),
    ("bahia", "bahia", "Bahia"),
    ("fortaleza", "fortaleza", "Fortaleza"),
    ("ceara", "ceara", "Ceara"),
    ("goias", "goias", "Goias"),
    (
        "atletico goianiense",
        "atletico goianiense",
        "Atletico Goianiense",
    ),
    ("chapecoense", "chapecoense", "Chapecoense"),
    ("avai", "avai", "Avai"),
    ("juventude", "juventude", "Juventude"),
    ("ceara sporting", "ceara", "Ceara"),
    ("figueirense", "figueirense", "Figueirense"),
    ("goyas", "goias", "Goias"),
    ("vasco", "vasco", "Vasco da Gama"),
    ("boca juniors", "boca juniors", "Boca Juniors"),
    ("river plate", "river plate", "River Plate"),
    ("bolivar", "bolivar", "Bolivar"),
    ("nacional", "nacional", "Nacional"),
    ("barcelona", "barcelona", "Barcelona"),
];

fn strip_state_suffix(normalized: &str) -> String {
    // "palmeiras sp" -> "palmeiras"; keep if the remaining name is empty.
    let mut parts: Vec<&str> = normalized.split(' ').collect();
    if parts.len() > 1 {
        let last = parts.last().copied().unwrap_or("");
        if last.len() == 2 && last.chars().all(|c| c.is_ascii_alphabetic()) {
            parts.pop();
        }
    }
    parts.join(" ")
}

/// Canonical team id for a raw name, e.g. "Palmeiras-SP", "São Paulo",
/// "Sport Club Corinthians Paulista" -> "corinthians".
pub fn canonical_team(raw: &str) -> String {
    let norm = normalize_text(raw);
    // State-specific aliases must win before the suffix is dropped.
    for (needle, canon, _) in TEAM_ALIASES {
        if norm == *needle
            || norm.starts_with(&format!("{} ", needle))
            || norm.ends_with(&format!(" {}", needle))
        {
            return canon.to_string();
        }
    }
    let stripped = strip_state_suffix(&norm);
    for (needle, canon, _) in TEAM_ALIASES {
        if stripped == *needle || stripped.starts_with(&format!("{} ", needle)) {
            return canon.to_string();
        }
    }
    stripped
}

pub fn display_team(raw: &str) -> String {
    for (needle, _, display) in TEAM_ALIASES {
        let norm = normalize_text(raw);
        if norm == *needle || norm.starts_with(&format!("{} ", needle)) {
            return display.to_string();
        }
    }
    let canon = canonical_team(raw);
    canon
        .split(' ')
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn teams_match(a: &str, b: &str) -> bool {
    let ca = canonical_team(a);
    let cb = canonical_team(b);
    if ca == cb && !ca.is_empty() {
        return true;
    }
    // Distinct state suffixes (Atletico-MG vs Atletico-PR) are different
    // clubs even though stripping both suffixes makes them look identical.
    let suffix = |raw: &str| -> Option<String> {
        let norm = normalize_text(raw);
        let parts = norm.split(' ');
        let last = parts.clone().rev().next()?;
        if norm.split(' ').count() > 1
            && last.len() == 2
            && last.chars().all(|c| c.is_ascii_alphabetic())
        {
            Some(last.to_string())
        } else {
            None
        }
    };
    if let (Some(sa), Some(sb)) = (suffix(a), suffix(b)) {
        if sa != sb {
            return false;
        }
    }
    let na = strip_state_suffix(&normalize_text(a));
    let nb = strip_state_suffix(&normalize_text(b));
    if na == nb && !na.is_empty() {
        return true;
    }
    // Substring fallback for long, distinctive names ("flamengo" in "cr flamengo").
    (na.len() >= 4 && nb.contains(&na)) || (nb.len() >= 4 && na.contains(&nb))
}

pub fn competition_matches(filter: &str, m: &Match) -> bool {
    let f = normalize_text(filter);
    if f.is_empty() {
        return true;
    }
    let comp = normalize_text(&m.competition);
    if f.contains("copa do brasil") {
        return comp == "copa do brasil";
    }
    if f.contains("libertadores") {
        return comp == "copa libertadores";
    }
    if f.contains("serie b") {
        return comp == "serie b";
    }
    if f.contains("serie c") {
        return comp == "serie c";
    }
    if f.contains("serie a") || f.contains("brasileirao") {
        return m.source == "Brasileirao_Matches"
            || m.source == "novo_campeonato_brasileiro"
            || comp == "serie a";
    }
    if f.contains("br football") || f.contains("extended") || f.contains("br football dataset") {
        return m.source == "BR-Football-Dataset";
    }
    comp.contains(&f) || f.contains(&comp)
}

pub fn is_league_brasileirao(m: &Match) -> bool {
    m.source == "Brasileirao_Matches"
        || m.source == "novo_campeonato_brasileiro"
        || normalize_text(&m.competition) == "serie a"
}

pub fn distinct_teams(matches: &[Match]) -> HashSet<String> {
    let mut set = HashSet::new();
    for m in matches {
        set.insert(canonical_team(&m.home_team));
        set.insert(canonical_team(&m.away_team));
    }
    set
}

pub fn resolve_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("BRAZILIAN_SOCCER_DATA_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    PathBuf::from("data/kaggle")
}

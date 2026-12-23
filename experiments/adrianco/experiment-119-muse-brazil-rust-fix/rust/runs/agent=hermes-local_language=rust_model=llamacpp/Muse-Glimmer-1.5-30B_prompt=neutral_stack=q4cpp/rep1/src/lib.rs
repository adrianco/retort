//! Brazilian soccer knowledge store: loads the six Kaggle CSVs in
//! `data/kaggle/`, normalises team names / dates, de-duplicates matches
//! across overlapping files, and answers match, team, player,
//! competition and aggregate queries. No network access is required.

use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

// ---------- normalisation ----------

/// Lower-case, accent-fold (NFD, drop combining marks), punctuation -> space.
pub fn fold(s: &str) -> String {
    let decomposed: String = s.nfd().filter(|c| !matches!(*c, '\u{300}'..='\u{36f}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}' | '\u{20d0}'..='\u{20ff}' | '\u{fe20}'..='\u{fe2f}')).collect();
    decomposed
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_lowercase().next().unwrap_or(c)
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn alias_map() -> HashMap<&'static str, &'static str> {
    let mut m = HashMap::new();
    let pairs: &[(&str, &str)] = &[
        ("sport club corinthians paulista", "corinthians"),
        ("corinthians paulista", "corinthians"),
        ("sc corinthians paulista", "corinthians"),
        ("corinthians", "corinthians"),
        ("club de regatas do flamengo", "flamengo"),
        ("cr flamengo", "flamengo"),
        ("flamengo", "flamengo"),
        ("sociedade esportiva palmeiras", "palmeiras"),
        ("palmeiras", "palmeiras"),
        ("santos fc", "santos"),
        ("santos", "santos"),
        ("sao paulo fc", "sao paulo"),
        ("saopaulo", "sao paulo"),
        ("sao paulo", "sao paulo"),
        ("vasco da gama", "vasco"),
        ("cr vasco da gama", "vasco"),
        ("vasco", "vasco"),
        ("gremio fbpa", "gremio"),
        ("gremio foot ball porto alegrense", "gremio"),
        ("gremio", "gremio"),
        ("sport club internacional", "internacional"),
        ("sc internacional", "internacional"),
        ("internacional", "internacional"),
        ("atletico mineiro", "atletico mineiro"),
        ("atletico mg", "atletico mineiro"),
        ("atletico pr", "athletico paranaense"),
        ("clube atletico mineiro", "atletico mineiro"),
        ("athletico paranaense", "athletico paranaense"),
        ("atletico paranaense", "athletico paranaense"),
        ("athletico", "athletico paranaense"),
        ("clube athletico paranaense", "athletico paranaense"),
        ("fluminense football club", "fluminense"),
        ("fluminense", "fluminense"),
        ("botafogo fr", "botafogo"),
        ("botafogo de futebol e regatas", "botafogo"),
        ("botafogo", "botafogo"),
        ("cruzeiro esporte clube", "cruzeiro"),
        ("cruzeiro", "cruzeiro"),
        ("sport recife", "sport recife"),
        ("sport", "sport recife"),
        ("ec bahia", "bahia"),
        ("esporte clube bahia", "bahia"),
        ("bahia", "bahia"),
        ("uniao brasileira de futebol", "uniao brasileira"),
        ("flamengo rj", "flamengo"),
        ("palmeiras sp", "palmeiras"),
    ];
    for (k, v) in pairs {
        m.insert(*k, *v);
    }
    m
}

/// Canonical team key: strips state/country suffixes (Palmeiras-SP,
/// Barcelona-EQU, America - MG), accent-folds, resolves known aliases.
/// Falls back to the remaining significant tokens, so "Sport Club
/// Corinthians Paulista" and "Boavista Sport Club (antigo ...)" work.
pub fn canonical_team(raw: &str) -> String {
    let folded = fold(raw);
    if folded.is_empty() {
        return String::new();
    }
    // Alias on the full name first: "Atletico-MG" and "Atletico-PR" must not
    // collapse into a bare "atletico" once the state suffix is dropped.
    if let Some(c) = alias_map().get(folded.as_str()) {
        return c.to_string();
    }
    let mut tokens: Vec<&str> = folded.split_whitespace().collect();
    // Drop a trailing state (2 letters) or country code (3 letters, e.g. URU/EQU)
    // when it follows a longer name.
    if tokens.len() >= 2 {
        let last = tokens[tokens.len() - 1];
        if last.len() == 2 || (last.len() == 3 && last.chars().all(|c| c.is_ascii_alphabetic())) {
            // Only drop 3-letter codes that look like country suffixes, not real
            // name parts; 2-letter state suffixes are always dropped.
            if last.len() == 2
                || [
                    "uru", "equ", "arg", "chi", "par", "per", "col", "bol", "ven", "bra",
                ]
                .contains(&last)
            {
                tokens.pop();
            }
        }
    }
    let joined = tokens.join(" ");
    if let Some(c) = alias_map().get(joined.as_str()) {
        return c.to_string();
    }
    // Fallback: drop leading filler words and trailing generic suffixes.
    let filler = [
        "sport",
        "clube",
        "club",
        "esporte",
        "regatas",
        "football",
        "association",
        "athletic",
        "cr",
        "ec",
        "sc",
        "se",
        "ce",
        "real",
        "sociedade",
    ];
    let mut toks: Vec<&str> = tokens
        .iter()
        .copied()
        .filter(|t| !filler.contains(t))
        .collect();
    while matches!(
        toks.last(),
        Some(&("fc" | "clube" | "club" | "football" | "sport" | "esporte"))
    ) {
        toks.pop();
    }
    if toks.is_empty() {
        joined
    } else {
        toks.join(" ")
    }
}

/// Display form: strip parentheticals and a trailing state/country suffix
/// ("Flamengo-RJ" -> "Flamengo", "America - MG" -> "America").
pub fn display_team(raw: &str) -> String {
    let base = raw
        .split('(')
        .next()
        .unwrap_or(raw)
        .trim()
        .trim_end_matches('-')
        .trim();
    let parts: Vec<&str> = base
        .split(|c| c == '-' || c == ' ')
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() >= 2
        && parts[parts.len() - 1].len() <= 3
        && parts[parts.len() - 1]
            .chars()
            .all(|c| c.is_ascii_alphabetic())
    {
        return parts[..parts.len() - 1].join(" ");
    }
    base.to_string()
}

/// Does a canonical team key match a user-supplied team name?
pub fn team_matches(canonical: &str, query: &str) -> bool {
    let q = canonical_team(query);
    if q.is_empty() {
        return false;
    }
    canonical == q || canonical.contains(&q) || q.contains(canonical)
}

/// Parse "YYYY-MM-DD", "YYYY-MM-DD HH:MM[:SS]", "DD/MM/YYYY" -> "YYYY-MM-DD".
/// Returns None for anything else.
pub fn parse_date(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let date_part = raw.split([' ', 'T']).next()?.trim();
    if date_part.contains('/') {
        let p: Vec<&str> = date_part.split('/').collect();
        if p.len() == 3 && p[0].len() <= 2 && p[1].len() <= 2 && p[2].len() == 4 {
            return Some(format!(
                "{:04}-{:02}-{:02}",
                p[2].parse::<i32>().ok()?,
                p[1].parse::<i32>().ok()?,
                p[0].parse::<i32>().ok()?
            ));
        }
        return None;
    }
    let p: Vec<&str> = date_part.split('-').collect();
    if p.len() == 3
        && p[0].len() == 4
        && p[1].len() == 2
        && p[2].len() == 2
        && p.iter().all(|s| s.chars().all(|c| c.is_ascii_digit()))
    {
        return Some(date_part.to_string());
    }
    None
}

/// Days since civil epoch for a YYYY-MM-DD string (Howard Hinnant's algorithm).
fn days_from_ymd(date: &str) -> Option<i64> {
    let p: Vec<&str> = date.split('-').collect();
    if p.len() != 3 {
        return None;
    }
    let (mut y, m, d) = (
        p[0].parse::<i64>().ok()?,
        p[1].parse::<i64>().ok()?,
        p[2].parse::<i64>().ok()?,
    );
    if m <= 2 {
        y -= 1;
    }
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146097 + doe - 719468)
}

fn parse_int(raw: &str) -> Option<i32> {
    let raw = raw.trim();
    if let Ok(v) = raw.parse::<i32>() {
        return Some(v);
    }
    raw.parse::<f64>().ok().map(|v| v as i32)
}

fn season_of(date: &str, explicit: Option<i32>) -> Option<i32> {
    explicit.or_else(|| date.get(0..4).and_then(|y| y.parse().ok()))
}

pub fn competition_matches(stored: &str, query: &str) -> bool {
    let q = fold(query);
    if q.is_empty() {
        return false;
    }
    if q.contains("libertadores") {
        return stored == "Libertadores";
    }
    if q.contains("copa") || q.contains("brasil") && q.contains("cup") {
        return stored == "Copa do Brasil";
    }
    if q.contains("brasileirao") || q.contains("serie a") || q == "serie" {
        return stored == "Brasileirão" || stored == "Serie A";
    }
    if q.contains("serie b") {
        return stored == "Serie B";
    }
    if q.contains("serie c") {
        return stored == "Serie C";
    }
    fold(stored) == q
}

// ---------- data types ----------

#[derive(Debug, Clone, Serialize)]
pub struct Match {
    pub date: String,
    pub home_team: String,
    pub away_team: String,
    pub home_canonical: String,
    pub away_canonical: String,
    pub home_goal: i32,
    pub away_goal: i32,
    pub season: Option<i32>,
    pub competition: String,
    pub round: Option<String>,
    pub stage: Option<String>,
    pub source: String,
}

impl Match {
    pub fn to_value(&self) -> serde_json::Value {
        serde_json::json!({
            "date": self.date, "home_team": self.home_team, "away_team": self.away_team,
            "home_goal": self.home_goal, "away_goal": self.away_goal,
            "score": format!("{}-{}", self.home_goal, self.away_goal),
            "season": self.season, "competition": self.competition,
            "round": self.round, "stage": self.stage, "source": self.source,
        })
    }
    pub fn describe(&self) -> String {
        let extra = self
            .round
            .as_ref()
            .map(|r| format!(" round {}", r))
            .or_else(|| self.stage.clone().map(|s| format!(" ({})", s)))
            .unwrap_or_default();
        format!(
            "{}: {} {}-{} {}{}",
            self.date, self.home_team, self.home_goal, self.away_goal, self.away_team, extra
        )
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Player {
    pub id: Option<String>,
    pub name: String,
    pub age: Option<i32>,
    pub nationality: String,
    pub overall: Option<i32>,
    pub potential: Option<i32>,
    pub club: String,
    pub position: String,
    pub jersey_number: Option<i32>,
}

impl Player {
    pub fn to_value(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id, "name": self.name, "age": self.age, "nationality": self.nationality,
            "overall": self.overall, "potential": self.potential, "club": self.club,
            "position": self.position, "jersey_number": self.jersey_number,
        })
    }
}

// ---------- CSV loading ----------

fn header_index(headers: &[String]) -> HashMap<String, usize> {
    headers
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let h = h.trim_start_matches('\u{feff}').trim().to_lowercase();
            (h, i)
        })
        .collect()
}
fn get<'a>(rec: &'a csv::StringRecord, idx: &HashMap<String, usize>, names: &[&str]) -> &'a str {
    for n in names {
        if let Some(&i) = idx.get(*n) {
            return rec.get(i).unwrap_or("").trim();
        }
    }
    ""
}
fn present(p: &Path) -> bool {
    p.is_file()
}

fn load_rows(path: &Path) -> Option<(Vec<String>, Vec<csv::StringRecord>)> {
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .has_headers(true)
        .from_path(path)
        .ok()?;
    let headers: Vec<String> = rdr.headers().ok()?.iter().map(|h| h.to_string()).collect();
    let mut rows = Vec::new();
    for r in rdr.records() {
        if let Ok(rec) = r {
            rows.push(rec);
        }
    }
    Some((headers, rows))
}

fn push_match(
    out: &mut Vec<Match>,
    seen: &mut HashMap<(Option<i32>, String, String, i32, i32), Vec<String>>,
    m: Match,
) {
    // BR-Football-Dataset dates are shifted by a timezone (often +1 day)
    // relative to the other files, so de-duplicate on season + teams +
    // score with a +-2 day tolerance instead of an exact date.
    let key = (
        m.season,
        m.home_canonical.clone(),
        m.away_canonical.clone(),
        m.home_goal,
        m.away_goal,
    );
    if let Some(dates) = seen.get(&key) {
        if let Some(day) = days_from_ymd(&m.date) {
            if dates
                .iter()
                .filter_map(|d| days_from_ymd(d))
                .any(|other| (day - other).abs() <= 2)
            {
                return;
            }
        }
    }
    seen.entry(key).or_default().push(m.date.clone());
    out.push(m);
}

fn load_file_matches(
    path: &Path,
    source: &str,
    competition_for: impl Fn(&HashMap<String, usize>, &csv::StringRecord) -> String,
) -> Vec<Match> {
    let Some((headers, rows)) = load_rows(path) else {
        return Vec::new();
    };
    let idx = header_index(&headers);
    let mut out = Vec::new();
    let mut seen: HashMap<(Option<i32>, String, String, i32, i32), Vec<String>> = HashMap::new();
    for rec in &rows {
        let home = get(rec, &idx, &["home_team", "equipe_mandante", "home"]);
        let away = get(rec, &idx, &["away_team", "equipe_visitante", "away"]);
        let hg = parse_int(get(rec, &idx, &["home_goal", "gols_mandante"]));
        let ag = parse_int(get(rec, &idx, &["away_goal", "gols_visitante"]));
        if home.is_empty() || away.is_empty() {
            continue;
        }
        let (Some(hg), Some(ag)) = (hg, ag) else {
            continue;
        };
        let date_raw = get(rec, &idx, &["datetime", "date", "data"]);
        let Some(date) = parse_date(date_raw) else {
            continue;
        };
        let season = parse_int(get(rec, &idx, &["season", "ano"]));
        let round = get(rec, &idx, &["round", "rodada"]);
        let stage = get(rec, &idx, &["stage"]);
        let season = season_of(&date, season);
        push_match(
            &mut out,
            &mut seen,
            Match {
                date,
                home_team: home.to_string(),
                away_team: away.to_string(),
                home_canonical: canonical_team(home),
                away_canonical: canonical_team(away),
                home_goal: hg,
                away_goal: ag,
                season,
                competition: competition_for(&idx, rec),
                round: (!round.is_empty()).then(|| round.to_string()),
                stage: (!stage.is_empty()).then(|| stage.to_string()),
                source: source.to_string(),
            },
        );
    }
    out
}

#[derive(Default, Clone)]
pub struct TeamStats {
    pub played: i32,
    pub wins: i32,
    pub draws: i32,
    pub losses: i32,
    pub gf: i32,
    pub ga: i32,
    pub home_played: i32,
    pub home_wins: i32,
    pub home_draws: i32,
    pub home_losses: i32,
    pub away_played: i32,
    pub away_wins: i32,
    pub away_draws: i32,
    pub away_losses: i32,
}
impl TeamStats {
    pub fn points(&self) -> i32 {
        self.wins * 3 + self.draws
    }
    pub fn win_rate(&self) -> f64 {
        if self.played == 0 {
            0.0
        } else {
            self.wins as f64 * 100.0 / self.played as f64
        }
    }
    pub fn home_win_rate(&self) -> f64 {
        if self.home_played == 0 {
            0.0
        } else {
            self.home_wins as f64 * 100.0 / self.home_played as f64
        }
    }
    pub fn away_win_rate(&self) -> f64 {
        if self.away_played == 0 {
            0.0
        } else {
            self.away_wins as f64 * 100.0 / self.away_played as f64
        }
    }
    pub fn to_value(&self) -> serde_json::Value {
        serde_json::json!({"played": self.played, "wins": self.wins, "draws": self.draws, "losses": self.losses,
            "goals_for": self.gf, "goals_against": self.ga, "points": self.points(), "win_rate": self.win_rate(),
            "home": {"played": self.home_played, "wins": self.home_wins, "draws": self.home_draws, "losses": self.home_losses, "win_rate": self.home_win_rate()},
            "away": {"played": self.away_played, "wins": self.away_wins, "draws": self.away_draws, "losses": self.away_losses, "win_rate": self.away_win_rate()}})
    }
}

pub struct Store {
    pub matches: Vec<Match>,
    pub players: Vec<Player>,
    pub file_counts: HashMap<String, usize>, // rows read per file (pre-dedup for matches)
}

impl Store {
    pub fn load_from_dir(dir: &Path) -> Store {
        let mut file_counts = HashMap::new();
        let mut matches: Vec<Match> = Vec::new();
        let mut seen: HashMap<(Option<i32>, String, String, i32, i32), Vec<String>> =
            HashMap::new();
        let mut ingest =
            |path: &Path,
             source: &str,
             comp: &dyn Fn(&HashMap<String, usize>, &csv::StringRecord) -> String| {
                if !present(path) {
                    file_counts.insert(source.to_string(), 0);
                    return;
                }
                let raw_count = load_rows(path).map(|(_, r)| r.len()).unwrap_or(0);
                file_counts.insert(source.to_string(), raw_count);
                for m in load_file_matches(path, source, comp) {
                    push_match(&mut matches, &mut seen, m);
                }
            };
        ingest(
            &dir.join("Brasileirao_Matches.csv"),
            "Brasileirao_Matches.csv",
            &|_, _| "Brasileirão".to_string(),
        );
        ingest(
            &dir.join("Brazilian_Cup_Matches.csv"),
            "Brazilian_Cup_Matches.csv",
            &|_, _| "Copa do Brasil".to_string(),
        );
        ingest(
            &dir.join("Libertadores_Matches.csv"),
            "Libertadores_Matches.csv",
            &|_, _| "Libertadores".to_string(),
        );
        ingest(
            &dir.join("BR-Football-Dataset.csv"),
            "BR-Football-Dataset.csv",
            &|idx, rec| {
                let t = get(rec, idx, &["tournament"]);
                if t.eq_ignore_ascii_case("Copa do Brasil") {
                    "Copa do Brasil".into()
                } else {
                    t.to_string()
                }
            },
        );
        ingest(
            &dir.join("novo_campeonato_brasileiro.csv"),
            "novo_campeonato_brasileiro.csv",
            &|_, _| "Brasileirão".to_string(),
        );
        matches.sort_by(|a, b| {
            a.date
                .cmp(&b.date)
                .then(a.home_canonical.cmp(&b.home_canonical))
        });

        let mut players = Vec::new();
        let fifa = dir.join("fifa_data.csv");
        if present(&fifa) {
            if let Some((headers, rows)) = load_rows(&fifa) {
                file_counts.insert("fifa_data.csv".to_string(), rows.len());
                let idx = header_index(&headers);
                for rec in &rows {
                    let name = get(rec, &idx, &["name"]);
                    if name.is_empty() {
                        continue;
                    }
                    players.push(Player {
                        id: (!get(rec, &idx, &["id"]).is_empty())
                            .then(|| get(rec, &idx, &["id"]).to_string()),
                        name: name.to_string(),
                        age: parse_int(get(rec, &idx, &["age"])),
                        nationality: get(rec, &idx, &["nationality"]).to_string(),
                        overall: parse_int(get(rec, &idx, &["overall"])),
                        potential: parse_int(get(rec, &idx, &["potential"])),
                        club: get(rec, &idx, &["club"]).to_string(),
                        position: get(rec, &idx, &["position"]).to_string(),
                        jersey_number: parse_int(get(rec, &idx, &["jersey number"])),
                    });
                }
            }
        } else {
            file_counts.insert("fifa_data.csv".to_string(), 0);
        }
        Store {
            matches,
            players,
            file_counts,
        }
    }

    pub fn load_default() -> Store {
        let dir = std::env::var("BRAZILIAN_SOCCER_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/kaggle"));
        Store::load_from_dir(&dir)
    }

    fn filter_matches(
        &self,
        team: Option<&str>,
        opponent: Option<&str>,
        competition: Option<&str>,
        season: Option<i32>,
        from: Option<&str>,
        to: Option<&str>,
    ) -> Vec<&Match> {
        self.matches
            .iter()
            .filter(|m| {
                if let Some(t) = team {
                    if !team_matches(&m.home_canonical, t) && !team_matches(&m.away_canonical, t) {
                        return false;
                    }
                }
                if let Some(o) = opponent {
                    if !team_matches(&m.home_canonical, o) && !team_matches(&m.away_canonical, o) {
                        return false;
                    }
                    if let Some(t) = team {
                        if !(team_matches(&m.home_canonical, t)
                            && team_matches(&m.away_canonical, o))
                            && !(team_matches(&m.away_canonical, t)
                                && team_matches(&m.home_canonical, o))
                        {
                            return false;
                        }
                    }
                }
                if let Some(c) = competition {
                    if !competition_matches(&m.competition, c) {
                        return false;
                    }
                }
                if let Some(s) = season {
                    if m.season != Some(s) {
                        return false;
                    }
                }
                if let Some(f) = from {
                    if m.date.as_str() < f {
                        return false;
                    }
                }
                if let Some(t) = to {
                    if m.date.as_str() > t {
                        return false;
                    }
                }
                true
            })
            .collect()
    }

    pub fn search_matches(
        &self,
        team: Option<&str>,
        opponent: Option<&str>,
        competition: Option<&str>,
        season: Option<i32>,
        date_from: Option<&str>,
        date_to: Option<&str>,
        limit: usize,
    ) -> Vec<&Match> {
        let mut v = self.filter_matches(team, opponent, competition, season, date_from, date_to);
        v.truncate(limit.max(1));
        v
    }

    pub fn last_match_between(&self, a: &str, b: &str) -> Option<&Match> {
        self.matches.iter().rev().find(|m| {
            (team_matches(&m.home_canonical, a) && team_matches(&m.away_canonical, b))
                || (team_matches(&m.away_canonical, a) && team_matches(&m.home_canonical, b))
        })
    }

    pub fn head_to_head(
        &self,
        a: &str,
        b: &str,
        competition: Option<&str>,
        season: Option<i32>,
        limit: usize,
    ) -> serde_json::Value {
        let matches = self.search_matches(Some(a), Some(b), competition, season, None, None, limit);
        let (mut a_wins, mut b_wins, mut draws) = (0, 0, 0);
        for m in &matches {
            if m.home_goal == m.away_goal {
                draws += 1;
            } else if team_matches(&m.home_canonical, a) && m.home_goal > m.away_goal {
                a_wins += 1;
            } else if team_matches(&m.away_canonical, a) && m.away_goal > m.home_goal {
                a_wins += 1;
            } else {
                b_wins += 1;
            }
        }
        serde_json::json!({
            "team_a": a, "team_b": b, "competition": competition, "season": season,
            "count": matches.len(), "team_a_wins": a_wins, "team_b_wins": b_wins, "draws": draws,
            "matches": matches.iter().map(|m| m.to_value()).collect::<Vec<_>>(),
        })
    }

    pub fn team_stats(
        &self,
        team: &str,
        season: Option<i32>,
        competition: Option<&str>,
    ) -> TeamStats {
        let mut s = TeamStats::default();
        for m in self.search_matches(
            Some(team),
            None,
            competition,
            season,
            None,
            None,
            usize::MAX,
        ) {
            let is_home = team_matches(&m.home_canonical, team);
            let (gf, ga) = if is_home {
                (m.home_goal, m.away_goal)
            } else {
                (m.away_goal, m.home_goal)
            };
            s.played += 1;
            s.gf += gf;
            s.ga += ga;
            if is_home {
                s.home_played += 1;
            } else {
                s.away_played += 1;
            }
            match gf.cmp(&ga) {
                std::cmp::Ordering::Greater => {
                    s.wins += 1;
                    if is_home {
                        s.home_wins += 1;
                    } else {
                        s.away_wins += 1;
                    }
                }
                std::cmp::Ordering::Equal => {
                    s.draws += 1;
                    if is_home {
                        s.home_draws += 1;
                    } else {
                        s.away_draws += 1;
                    }
                }
                std::cmp::Ordering::Less => {
                    s.losses += 1;
                    if is_home {
                        s.home_losses += 1;
                    } else {
                        s.away_losses += 1;
                    }
                }
            }
        }
        s
    }

    pub fn standings(&self, season: i32, competition: Option<&str>) -> Vec<serde_json::Value> {
        #[derive(Default)]
        struct Row {
            team: String,
            played: i32,
            w: i32,
            d: i32,
            l: i32,
            gf: i32,
            ga: i32,
        }
        let mut rows: HashMap<String, Row> = HashMap::new();
        for m in self.search_matches(
            None,
            None,
            competition,
            Some(season),
            None,
            None,
            usize::MAX,
        ) {
            for (canon, display, gf, ga) in [
                (&m.home_canonical, &m.home_team, m.home_goal, m.away_goal),
                (&m.away_canonical, &m.away_team, m.away_goal, m.home_goal),
            ] {
                let r = rows.entry(canon.clone()).or_insert_with(|| Row {
                    team: display_team(display),
                    ..Default::default()
                });
                r.played += 1;
                r.gf += gf;
                r.ga += ga;
                match gf.cmp(&ga) {
                    std::cmp::Ordering::Greater => r.w += 1,
                    std::cmp::Ordering::Equal => r.d += 1,
                    std::cmp::Ordering::Less => r.l += 1,
                }
            }
        }
        let mut v: Vec<Row> = rows.into_values().collect();
        v.sort_by(|a, b| {
            let (pa, pb) = (a.w * 3 + a.d, b.w * 3 + b.d);
            pb.cmp(&pa)
                .then(b.w.cmp(&a.w))
                .then((b.gf - b.ga).cmp(&(a.gf - a.ga)))
                .then(b.gf.cmp(&a.gf))
                .then(a.team.cmp(&b.team))
        });
        v.into_iter().enumerate().map(|(i, r)| serde_json::json!({
            "position": i + 1, "team": r.team, "played": r.played, "wins": r.w, "draws": r.d, "losses": r.l,
            "goals_for": r.gf, "goals_against": r.ga, "goal_difference": r.gf - r.ga, "points": r.w * 3 + r.d,
        })).collect()
    }

    pub fn search_players(
        &self,
        name: Option<&str>,
        nationality: Option<&str>,
        club: Option<&str>,
        position: Option<&str>,
        min_overall: Option<i32>,
        limit: usize,
    ) -> Vec<&Player> {
        let mut v: Vec<&Player> = self
            .players
            .iter()
            .filter(|p| {
                if let Some(n) = name {
                    if !fold(&p.name).contains(&fold(n)) {
                        return false;
                    }
                }
                if let Some(n) = nationality {
                    if !fold(&p.nationality).contains(&fold(n)) {
                        return false;
                    }
                }
                if let Some(c) = club {
                    if !team_matches(&canonical_team(&p.club), c)
                        && !fold(&p.club).contains(&fold(c))
                    {
                        return false;
                    }
                }
                if let Some(pos) = position {
                    if fold(&p.position) != fold(pos) {
                        return false;
                    }
                }
                if let Some(min) = min_overall {
                    if p.overall.map_or(true, |o| o < min) {
                        return false;
                    }
                }
                true
            })
            .collect();
        v.sort_by(|a, b| {
            b.overall
                .unwrap_or(0)
                .cmp(&a.overall.unwrap_or(0))
                .then(a.name.cmp(&b.name))
        });
        v.truncate(limit.max(1));
        v
    }

    pub fn biggest_wins(
        &self,
        competition: Option<&str>,
        season: Option<i32>,
        limit: usize,
    ) -> Vec<&Match> {
        let mut v = self.search_matches(None, None, competition, season, None, None, usize::MAX);
        v.sort_by(|a, b| {
            (b.home_goal - b.away_goal)
                .abs()
                .cmp(&(a.home_goal - a.away_goal).abs())
                .then((b.home_goal + b.away_goal).cmp(&(a.home_goal + a.away_goal)))
                .then(a.date.cmp(&b.date))
        });
        v.truncate(limit.max(1));
        v
    }

    pub fn competition_stats(
        &self,
        competition: Option<&str>,
        season: Option<i32>,
    ) -> serde_json::Value {
        let ms = self.search_matches(None, None, competition, season, None, None, usize::MAX);
        let total_goals: i32 = ms.iter().map(|m| m.home_goal + m.away_goal).sum();
        let home_wins = ms.iter().filter(|m| m.home_goal > m.away_goal).count();
        let away_wins = ms.iter().filter(|m| m.away_goal > m.home_goal).count();
        let draws = ms.len() - home_wins - away_wins;
        serde_json::json!({
            "competition": competition, "season": season, "matches": ms.len(),
            "total_goals": total_goals,
            "average_goals_per_match": if ms.is_empty() { 0.0 } else { total_goals as f64 / ms.len() as f64 },
            "home_wins": home_wins, "away_wins": away_wins, "draws": draws,
            "home_win_rate": if ms.is_empty() { 0.0 } else { home_wins as f64 * 100.0 / ms.len() as f64 },
            "away_win_rate": if ms.is_empty() { 0.0 } else { away_wins as f64 * 100.0 / ms.len() as f64 },
        })
    }

    pub fn dataset_info(&self) -> serde_json::Value {
        let mut files: Vec<_> = self
            .file_counts
            .iter()
            .map(|(k, v)| serde_json::json!({"file": k, "rows_read": v}))
            .collect();
        files.sort_by_key(|f| f["file"].as_str().unwrap_or("").to_string());
        serde_json::json!({ "files": files, "matches_loaded_deduped": self.matches.len(), "players_loaded": self.players.len() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalisation() {
        assert_eq!(canonical_team("Palmeiras-SP"), "palmeiras");
        assert_eq!(canonical_team("Flamengo-RJ"), "flamengo");
        assert_eq!(canonical_team("São Paulo"), "sao paulo");
        assert_eq!(canonical_team("Grêmio"), "gremio");
        assert_eq!(
            canonical_team("Sport Club Corinthians Paulista"),
            "corinthians"
        );
        assert_eq!(canonical_team("Barcelona-EQU"), "barcelona");
        assert_eq!(canonical_team("Athletico-PR"), "athletico paranaense");
        assert_eq!(canonical_team("Atletico-MG"), "atletico mineiro");
        assert_eq!(canonical_team("Atletico-PR"), "athletico paranaense");
        assert_ne!(canonical_team("Atletico-MG"), canonical_team("Atletico-PR"));
        assert!(team_matches(&canonical_team("Palmeiras-SP"), "Palmeiras"));
        assert!(team_matches(&canonical_team("Sport-PE"), "Sport"));
    }
    #[test]
    fn dates() {
        assert_eq!(parse_date("2023-09-24").unwrap(), "2023-09-24");
        assert_eq!(parse_date("2012-05-19 18:30:00").unwrap(), "2012-05-19");
        assert_eq!(parse_date("29/03/2003").unwrap(), "2003-03-29");
        assert!(parse_date("not a date").is_none());
    }
    #[test]
    fn competition_filtering() {
        assert!(competition_matches("Brasileirão", "brasileirao"));
        assert!(competition_matches("Serie A", "Serie A"));
        assert!(!competition_matches("Libertadores", "brasileirao"));
        assert!(competition_matches("Copa do Brasil", "Copa do Brasil"));
    }
}

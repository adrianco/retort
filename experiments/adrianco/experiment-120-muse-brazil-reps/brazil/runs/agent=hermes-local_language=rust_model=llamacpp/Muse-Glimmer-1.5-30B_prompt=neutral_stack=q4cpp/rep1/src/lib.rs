//! Brazilian Soccer MCP server library.
//! Loads all six Kaggle CSVs into a unified match/player model, normalizes
//! team names and dates, and answers match/team/player/competition/stat
//! queries. Zero external crates: CSV and JSON are hand-rolled.

pub mod csv;
pub mod json;
pub mod normalize;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use csv::{get, header_index, parse_csv, parse_int};
use normalize::{contains_ci, parse_date, team_matches, year_of};

// ---------------------------------------------------------------- models

#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub date: String, // YYYY-MM-DD, "" when unknown (e.g. NA in Libertadores)
    pub home: String,
    pub away: String,
    pub home_norm: String,
    pub away_norm: String,
    pub home_goal: i64,
    pub away_goal: i64,
    pub season: Option<i32>,
    pub competition: String, // display: Brasileirao | Copa do Brasil | Copa Libertadores | Serie B | Serie C
    pub competition_key: String, // brasileirao | copa_do_brasil | libertadores | serie_b | serie_c
    pub round: Option<String>,
    pub stage: Option<String>,
    pub venue: Option<String>,
    pub source: String, // file name
}

impl Match {
    pub fn outcome(&self) -> &'static str {
        if self.home_goal > self.away_goal {
            "home"
        } else if self.home_goal < self.away_goal {
            "away"
        } else {
            "draw"
        }
    }
    pub fn dedup_key(&self) -> String {
        // No date: overlapping sources sometimes record the same fixture on
        // different dates. Home/away orientation + season + competition keep
        // return legs and cup second legs distinct.
        format!(
            "{}|{:?}|{}|{}|{}|{:?}",
            self.competition_key,
            self.season,
            self.home_norm,
            self.away_norm,
            format!("{}-{}", self.home_goal, self.away_goal),
            self.stage.as_deref().unwrap_or("")
        )
    }
    pub fn to_json(&self) -> json::Json {
        let mut o = json::Json::obj();
        o.push("date", json::Json::String(self.date.clone()));
        o.push("home_team", json::Json::String(self.home.clone()));
        o.push("away_team", json::Json::String(self.away.clone()));
        o.push("home_goal", num(self.home_goal));
        o.push("away_goal", num(self.away_goal));
        o.push("competition", json::Json::String(self.competition.clone()));
        if let Some(s) = self.season {
            o.push("season", num(s as i64));
        }
        if let Some(r) = &self.round {
            o.push("round", json::Json::String(r.clone()));
        }
        if let Some(st) = &self.stage {
            o.push("stage", json::Json::String(st.clone()));
        }
        if let Some(v) = &self.venue {
            o.push("venue", json::Json::String(v.clone()));
        }
        o.push("source", json::Json::String(self.source.clone()));
        o
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    pub id: String,
    pub name: String,
    pub age: Option<i64>,
    pub nationality: String,
    pub overall: Option<i64>,
    pub potential: Option<i64>,
    pub club: String,
    pub position: String,
    pub jersey: Option<i64>,
}

impl Player {
    pub fn to_json(&self) -> json::Json {
        let mut o = json::Json::obj();
        o.push("id", json::Json::String(self.id.clone()));
        o.push("name", json::Json::String(self.name.clone()));
        if let Some(a) = self.age {
            o.push("age", num(a));
        }
        o.push("nationality", json::Json::String(self.nationality.clone()));
        if let Some(v) = self.overall {
            o.push("overall", num(v));
        }
        if let Some(v) = self.potential {
            o.push("potential", num(v));
        }
        o.push("club", json::Json::String(self.club.clone()));
        o.push("position", json::Json::String(self.position.clone()));
        if let Some(j) = self.jersey {
            o.push("jersey_number", num(j));
        }
        o
    }
}

fn num(v: i64) -> json::Json {
    json::Json::Number(v.to_string())
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TeamStats {
    pub team: String,
    pub matches: i64,
    pub wins: i64,
    pub draws: i64,
    pub losses: i64,
    pub goals_for: i64,
    pub goals_against: i64,
    pub home_matches: i64,
    pub home_wins: i64,
    pub home_draws: i64,
    pub home_losses: i64,
    pub home_goals_for: i64,
    pub home_goals_against: i64,
    pub away_matches: i64,
    pub away_wins: i64,
    pub away_draws: i64,
    pub away_losses: i64,
    pub away_goals_for: i64,
    pub away_goals_against: i64,
}
impl TeamStats {
    pub fn win_rate(&self) -> f64 {
        if self.matches == 0 {
            0.0
        } else {
            self.wins as f64 / self.matches as f64
        }
    }
    pub fn points(&self) -> i64 {
        self.wins * 3 + self.draws
    }
    pub fn goal_difference(&self) -> i64 {
        self.goals_for - self.goals_against
    }
    pub fn to_json(&self) -> json::Json {
        let mut o = json::Json::obj();
        o.push("team", json::Json::String(self.team.clone()));
        for (k, v) in [
            ("matches", self.matches),
            ("wins", self.wins),
            ("draws", self.draws),
            ("losses", self.losses),
            ("goals_for", self.goals_for),
            ("goals_against", self.goals_against),
            ("points", self.points()),
            ("home_matches", self.home_matches),
            ("home_wins", self.home_wins),
            ("home_draws", self.home_draws),
            ("home_losses", self.home_losses),
            ("away_matches", self.away_matches),
            ("away_wins", self.away_wins),
            ("away_draws", self.away_draws),
            ("away_losses", self.away_losses),
        ] {
            o.push(k, num(v));
        }
        o.push(
            "win_rate",
            json::Json::Number(format!("{:.4}", self.win_rate())),
        );
        o
    }
}

#[derive(Debug, Clone)]
pub struct Query {
    pub team: Option<String>,
    pub opponent: Option<String>,
    pub competition: Option<String>,
    pub season: Option<i32>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub home_only: bool,
    pub away_only: bool,
    pub limit: Option<usize>,
}

impl Default for Query {
    fn default() -> Self {
        Self {
            team: None,
            opponent: None,
            competition: None,
            season: None,
            date_from: None,
            date_to: None,
            home_only: false,
            away_only: false,
            limit: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlayerQuery {
    pub name: Option<String>,
    pub nationality: Option<String>,
    pub club: Option<String>,
    pub position: Option<String>,
    pub min_overall: Option<i64>,
    pub limit: Option<usize>,
}
impl Default for PlayerQuery {
    fn default() -> Self {
        Self {
            name: None,
            nationality: None,
            club: None,
            position: None,
            min_overall: None,
            limit: None,
        }
    }
}

// ---------------------------------------------------------------- dataset

#[derive(Debug, Clone, Default)]
pub struct Dataset {
    pub matches: Vec<Match>,
    pub players: Vec<Player>,
    pub sources: BTreeMap<String, usize>, // file -> rows parsed
}

pub fn competition_key(name: &str) -> String {
    let n = normalize::normalize_team(name);
    if n.contains("libertadores") {
        "libertadores".into()
    } else if n.contains("copa do brasil") || n == "copa" {
        "copa_do_brasil".into()
    } else if n.contains("serie a") || n.contains("brasileirao") || n.contains("brasileiro") {
        "brasileirao".into()
    } else if n.contains("serie b") {
        "serie_b".into()
    } else if n.contains("serie c") {
        "serie_c".into()
    } else {
        n.replace(' ', "_")
    }
}

pub fn competition_display(key: &str) -> &'static str {
    match key {
        "brasileirao" => "Brasileirao",
        "copa_do_brasil" => "Copa do Brasil",
        "libertadores" => "Copa Libertadores",
        "serie_b" => "Serie B",
        "serie_c" => "Serie C",
        _ => "Other",
    }
}

fn make_match(
    date: String,
    home: String,
    away: String,
    hg: i64,
    ag: i64,
    season: Option<i32>,
    key: &str,
    round: Option<String>,
    stage: Option<String>,
    venue: Option<String>,
    source: &str,
) -> Match {
    let home_norm = normalize::normalize_team(&home);
    let away_norm = normalize::normalize_team(&away);
    Match {
        date,
        home,
        away,
        home_norm,
        away_norm,
        home_goal: hg,
        away_goal: ag,
        season,
        competition: competition_display(key).to_string(),
        competition_key: key.to_string(),
        round,
        stage,
        venue,
        source: source.to_string(),
    }
}

impl Dataset {
    /// Load from a directory containing the six CSV files (any subset OK).
    pub fn load_dir(dir: &Path) -> std::io::Result<Dataset> {
        const FILES: &[&str] = &[
            "Brasileirao_Matches.csv",
            "Brazilian_Cup_Matches.csv",
            "Libertadores_Matches.csv",
            "BR-Football-Dataset.csv",
            "novo_campeonato_brasileiro.csv",
            "fifa_data.csv",
        ];
        let mut pairs = Vec::new();
        for f in FILES {
            let p = dir.join(f);
            if p.exists() {
                pairs.push((f.to_string(), std::fs::read_to_string(&p)?));
            }
        }
        Ok(Self::from_contents(pairs))
    }

    /// Build from in-memory (filename, csv text) pairs. Unknown files ignored.
    pub fn from_contents(pairs: Vec<(String, String)>) -> Dataset {
        let mut ds = Dataset::default();
        for (name, text) in pairs {
            let mut count = 0usize;
            match name.as_str() {
                "Brasileirao_Matches.csv" => {
                    let rows = parse_csv(&text);
                    if let Some(h) = rows.first() {
                        let (d, ho, ao, hg, ag, se, ro) = (
                            header_index(h, "datetime"),
                            header_index(h, "home_team"),
                            header_index(h, "away_team"),
                            header_index(h, "home_goal"),
                            header_index(h, "away_goal"),
                            header_index(h, "season"),
                            header_index(h, "round"),
                        );
                        for r in rows.iter().skip(1) {
                            let home = get(r, ho).to_string();
                            let away = get(r, ao).to_string();
                            if home.is_empty() || away.is_empty() {
                                continue;
                            }
                            let date = parse_date(get(r, d)).unwrap_or_default();
                            ds.matches.push(make_match(
                                date,
                                home,
                                away,
                                parse_int(get(r, hg)).unwrap_or(0),
                                parse_int(get(r, ag)).unwrap_or(0),
                                parse_int(get(r, se)).map(|v| v as i32),
                                "brasileirao",
                                ro.and_then(|i| r.get(i))
                                    .filter(|s| !s.is_empty())
                                    .map(|s| s.clone()),
                                None,
                                None,
                                &name,
                            ));
                            count += 1;
                        }
                    }
                }
                "Brazilian_Cup_Matches.csv" => {
                    let rows = parse_csv(&text);
                    if let Some(h) = rows.first() {
                        let (ro, d, ho, ao, hg, ag, se) = (
                            header_index(h, "round"),
                            header_index(h, "datetime"),
                            header_index(h, "home_team"),
                            header_index(h, "away_team"),
                            header_index(h, "home_goal"),
                            header_index(h, "away_goal"),
                            header_index(h, "season"),
                        );
                        for r in rows.iter().skip(1) {
                            let home = get(r, ho).to_string();
                            let away = get(r, ao).to_string();
                            if home.is_empty() || away.is_empty() {
                                continue;
                            }
                            ds.matches.push(make_match(
                                parse_date(get(r, d)).unwrap_or_default(),
                                home,
                                away,
                                parse_int(get(r, hg)).unwrap_or(0),
                                parse_int(get(r, ag)).unwrap_or(0),
                                parse_int(get(r, se)).map(|v| v as i32),
                                "copa_do_brasil",
                                ro.and_then(|i| r.get(i))
                                    .filter(|s| !s.is_empty())
                                    .map(|s| s.clone()),
                                None,
                                None,
                                &name,
                            ));
                            count += 1;
                        }
                    }
                }
                "Libertadores_Matches.csv" => {
                    let rows = parse_csv(&text);
                    if let Some(h) = rows.first() {
                        let (d, ho, ao, hg, ag, se, st) = (
                            header_index(h, "datetime"),
                            header_index(h, "home_team"),
                            header_index(h, "away_team"),
                            header_index(h, "home_goal"),
                            header_index(h, "away_goal"),
                            header_index(h, "season"),
                            header_index(h, "stage"),
                        );
                        for r in rows.iter().skip(1) {
                            let home = get(r, ho).to_string();
                            let away = get(r, ao).to_string();
                            if home.is_empty() || away.is_empty() {
                                continue;
                            }
                            ds.matches.push(make_match(
                                parse_date(get(r, d)).unwrap_or_default(),
                                home,
                                away,
                                parse_int(get(r, hg)).unwrap_or(0),
                                parse_int(get(r, ag)).unwrap_or(0),
                                parse_int(get(r, se)).map(|v| v as i32),
                                "libertadores",
                                None,
                                st.and_then(|i| r.get(i))
                                    .filter(|s| !s.is_empty())
                                    .map(|s| s.clone()),
                                None,
                                &name,
                            ));
                            count += 1;
                        }
                    }
                }
                "BR-Football-Dataset.csv" => {
                    let rows = parse_csv(&text);
                    if let Some(h) = rows.first() {
                        let (t, ho, ao, hg, ag, d) = (
                            header_index(h, "tournament"),
                            header_index(h, "home"),
                            header_index(h, "away"),
                            header_index(h, "home_goal"),
                            header_index(h, "away_goal"),
                            header_index(h, "date"),
                        );
                        for r in rows.iter().skip(1) {
                            let home = get(r, ho).to_string();
                            let away = get(r, ao).to_string();
                            if home.is_empty() || away.is_empty() {
                                continue;
                            }
                            let date = parse_date(get(r, d)).unwrap_or_default();
                            let key = competition_key(get(r, t));
                            ds.matches.push(make_match(
                                date.clone(),
                                home,
                                away,
                                parse_int(get(r, hg)).unwrap_or(0),
                                parse_int(get(r, ag)).unwrap_or(0),
                                year_of(&date),
                                &key,
                                None,
                                None,
                                None,
                                &name,
                            ));
                            count += 1;
                        }
                    }
                }
                "novo_campeonato_brasileiro.csv" => {
                    let rows = parse_csv(&text);
                    if let Some(h) = rows.first() {
                        let (d, se, ro, ho, ao, hg, ag, ar) = (
                            header_index(h, "Data"),
                            header_index(h, "Ano"),
                            header_index(h, "Rodada"),
                            header_index(h, "Equipe_mandante"),
                            header_index(h, "Equipe_visitante"),
                            header_index(h, "Gols_mandante"),
                            header_index(h, "Gols_visitante"),
                            header_index(h, "Arena"),
                        );
                        for r in rows.iter().skip(1) {
                            let home = get(r, ho).to_string();
                            let away = get(r, ao).to_string();
                            if home.is_empty() || away.is_empty() {
                                continue;
                            }
                            ds.matches.push(make_match(
                                parse_date(get(r, d)).unwrap_or_default(),
                                home,
                                away,
                                parse_int(get(r, hg)).unwrap_or(0),
                                parse_int(get(r, ag)).unwrap_or(0),
                                parse_int(get(r, se)).map(|v| v as i32),
                                "brasileirao",
                                ro.and_then(|i| r.get(i))
                                    .filter(|s| !s.is_empty())
                                    .map(|s| s.clone()),
                                None,
                                ar.and_then(|i| r.get(i))
                                    .filter(|s| !s.is_empty())
                                    .map(|s| s.clone()),
                                &name,
                            ));
                            count += 1;
                        }
                    }
                }
                "fifa_data.csv" => {
                    let rows = parse_csv(&text);
                    if let Some(h) = rows.first() {
                        let (id, name, age, nat, ov, pot, club, pos, jer) = (
                            header_index(h, "ID"),
                            header_index(h, "Name"),
                            header_index(h, "Age"),
                            header_index(h, "Nationality"),
                            header_index(h, "Overall"),
                            header_index(h, "Potential"),
                            header_index(h, "Club"),
                            header_index(h, "Position"),
                            header_index(h, "Jersey Number"),
                        );
                        for r in rows.iter().skip(1) {
                            let name_v = get(r, name).to_string();
                            if name_v.is_empty() {
                                continue;
                            }
                            ds.players.push(Player {
                                id: get(r, id).to_string(),
                                name: name_v,
                                age: parse_int(get(r, age)),
                                nationality: get(r, nat).to_string(),
                                overall: parse_int(get(r, ov)),
                                potential: parse_int(get(r, pot)),
                                club: get(r, club).to_string(),
                                position: get(r, pos).to_string(),
                                jersey: parse_int(get(r, jer)),
                            });
                            count += 1;
                        }
                    }
                }
                _ => {}
            }
            if count > 0 {
                ds.sources.insert(name, count);
            }
        }
        ds
    }

    pub fn find_matches(&self, q: &Query) -> Vec<Match> {
        let mut out: Vec<Match> = self
            .matches
            .iter()
            .filter(|m| {
                if let Some(team) = &q.team {
                    if !team_matches(team, &m.home_norm) && !team_matches(team, &m.away_norm) {
                        return false;
                    }
                    if q.home_only && !team_matches(team, &m.home_norm) {
                        return false;
                    }
                    if q.away_only && !team_matches(team, &m.away_norm) {
                        return false;
                    }
                }
                if let Some(opp) = &q.opponent {
                    let pair = (team_matches(opp, &m.home_norm)
                        && q.team
                            .as_deref()
                            .is_some_and(|t| team_matches(t, &m.away_norm)))
                        || (team_matches(opp, &m.away_norm)
                            && q.team
                                .as_deref()
                                .is_some_and(|t| team_matches(t, &m.home_norm)));
                    if !pair {
                        return false;
                    }
                }
                if let Some(comp) = &q.competition {
                    if competition_key(comp) != m.competition_key {
                        return false;
                    }
                }
                if let Some(season) = q.season {
                    if m.season != Some(season) {
                        return false;
                    }
                }
                if let Some(from) = &q.date_from {
                    if !m.date.is_empty() && m.date.as_str() < from.as_str() {
                        return false;
                    }
                }
                if let Some(to) = &q.date_to {
                    if !m.date.is_empty() && m.date.as_str() > to.as_str() {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect();
        out.sort_by(|a, b| a.date.cmp(&b.date).then(a.home.cmp(&b.home)));
        if let Some(limit) = q.limit {
            out.truncate(limit);
        }
        out
    }

    /// Head-to-head record for two teams (deduped across sources).
    pub fn head_to_head(&self, a: &str, b: &str) -> (Vec<Match>, TeamStats, TeamStats, i64) {
        let mut q = Query {
            team: Some(a.to_string()),
            opponent: Some(b.to_string()),
            ..Default::default()
        };
        q.limit = None;
        let mut matches = self.find_matches(&q);
        // Dedupe identical fixtures reported by overlapping sources.
        let mut seen = HashSet::new();
        matches.retain(|m| seen.insert(m.dedup_key()));
        let mut sa = TeamStats {
            team: a.to_string(),
            ..Default::default()
        };
        let mut sb = TeamStats {
            team: b.to_string(),
            ..Default::default()
        };
        let mut draws = 0;
        for m in &matches {
            let a_home = team_matches(a, &m.home_norm);
            let (gf_a, ga_a) = if a_home {
                (m.home_goal, m.away_goal)
            } else {
                (m.away_goal, m.home_goal)
            };
            match gf_a.cmp(&ga_a) {
                std::cmp::Ordering::Greater => sa.wins += 1,
                std::cmp::Ordering::Less => sa.losses += 1,
                std::cmp::Ordering::Equal => {
                    sa.draws += 1;
                    draws += 1;
                }
            }
            sa.matches += 1;
            sa.goals_for += gf_a;
            sa.goals_against += ga_a;
            // Mirror for b
            match gf_a.cmp(&ga_a) {
                std::cmp::Ordering::Greater => sb.losses += 1,
                std::cmp::Ordering::Less => sb.wins += 1,
                std::cmp::Ordering::Equal => sb.draws += 1,
            }
            sb.matches += 1;
            sb.goals_for += ga_a;
            sb.goals_against += gf_a;
        }
        (matches, sa, sb, draws)
    }

    pub fn team_stats(
        &self,
        team: &str,
        season: Option<i32>,
        competition: Option<&str>,
        home_only: bool,
        away_only: bool,
    ) -> TeamStats {
        let mut st = TeamStats {
            team: team.to_string(),
            ..Default::default()
        };
        for m in &self.matches {
            if season.is_some_and(|s| m.season != Some(s)) {
                continue;
            }
            if let Some(c) = competition {
                if competition_key(c) != m.competition_key {
                    continue;
                }
            }
            let is_home = team_matches(team, &m.home_norm);
            let is_away = team_matches(team, &m.away_norm);
            if !is_home && !is_away {
                continue;
            }
            if home_only && !is_home {
                continue;
            }
            if away_only && !is_away {
                continue;
            }
            let (gf, ga) = if is_home {
                (m.home_goal, m.away_goal)
            } else {
                (m.away_goal, m.home_goal)
            };
            st.matches += 1;
            st.goals_for += gf;
            st.goals_against += ga;
            match gf.cmp(&ga) {
                std::cmp::Ordering::Greater => {
                    st.wins += 1;
                    if is_home {
                        st.home_wins += 1;
                    } else {
                        st.away_wins += 1;
                    }
                }
                std::cmp::Ordering::Less => {
                    st.losses += 1;
                    if is_home {
                        st.home_losses += 1;
                    } else {
                        st.away_losses += 1;
                    }
                }
                std::cmp::Ordering::Equal => {
                    st.draws += 1;
                    if is_home {
                        st.home_draws += 1;
                    } else {
                        st.away_draws += 1;
                    }
                }
            }
            if is_home {
                st.home_matches += 1;
                st.home_goals_for += gf;
                st.home_goals_against += ga;
            } else {
                st.away_matches += 1;
                st.away_goals_for += gf;
                st.away_goals_against += ga;
            }
        }
        st
    }

    /// Standings computed from match results, deduplicated across overlapping sources.
    pub fn standings(&self, competition: &str, season: i32) -> Vec<TeamStats> {
        let key = competition_key(competition);
        let mut seen = HashSet::new();
        let mut by_norm: BTreeMap<String, TeamStats> = BTreeMap::new();
        let mut display: HashMap<String, String> = HashMap::new();
        for m in &self.matches {
            if m.competition_key != key || m.season != Some(season) || !seen.insert(m.dedup_key()) {
                continue;
            }
            for (norm, raw, gf, ga) in [
                (
                    m.home_norm.clone(),
                    m.home.clone(),
                    m.home_goal,
                    m.away_goal,
                ),
                (
                    m.away_norm.clone(),
                    m.away.clone(),
                    m.away_goal,
                    m.home_goal,
                ),
            ] {
                let entry = by_norm.entry(norm.clone()).or_insert_with(|| TeamStats {
                    team: raw.clone(),
                    ..Default::default()
                });
                display.entry(norm).or_insert(raw);
                entry.matches += 1;
                entry.goals_for += gf;
                entry.goals_against += ga;
                match gf.cmp(&ga) {
                    std::cmp::Ordering::Greater => entry.wins += 1,
                    std::cmp::Ordering::Less => entry.losses += 1,
                    std::cmp::Ordering::Equal => entry.draws += 1,
                }
            }
        }
        let mut rows: Vec<TeamStats> = by_norm.into_values().collect();
        rows.sort_by(|a, b| {
            b.points()
                .cmp(&a.points())
                .then(b.wins.cmp(&a.wins))
                .then(b.goal_difference().cmp(&a.goal_difference()))
                .then(b.goals_for.cmp(&a.goals_for))
                .then(a.team.cmp(&b.team))
        });
        rows
    }

    pub fn search_players(&self, q: &PlayerQuery) -> Vec<Player> {
        let mut out: Vec<Player> = self
            .players
            .iter()
            .filter(|p| {
                if let Some(n) = &q.name {
                    if !contains_ci(&p.name, n) {
                        return false;
                    }
                }
                if let Some(n) = &q.nationality {
                    if !contains_ci(&p.nationality, n) {
                        return false;
                    }
                }
                if let Some(c) = &q.club {
                    if !contains_ci(&p.club, c)
                        && !team_matches(c, &normalize::normalize_team(&p.club))
                    {
                        return false;
                    }
                }
                if let Some(pos) = &q.position {
                    if !contains_ci(&p.position, pos) {
                        return false;
                    }
                }
                if let Some(min) = q.min_overall {
                    if p.overall.is_none_or(|v| v < min) {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect();
        out.sort_by(|a, b| {
            b.overall
                .unwrap_or(0)
                .cmp(&a.overall.unwrap_or(0))
                .then(a.name.cmp(&b.name))
        });
        if let Some(limit) = q.limit {
            out.truncate(limit);
        }
        out
    }

    pub fn biggest_wins(&self, competition: Option<&str>, limit: usize) -> Vec<Match> {
        let mut out: Vec<Match> = self
            .matches
            .iter()
            .filter(|m| competition.is_none_or(|c| competition_key(c) == m.competition_key))
            .cloned()
            .collect();
        out.sort_by(|a, b| {
            let ma = (a.home_goal - a.away_goal).abs();
            let mb = (b.home_goal - b.away_goal).abs();
            mb.cmp(&ma)
                .then((b.home_goal + b.away_goal).cmp(&(a.home_goal + a.away_goal)))
                .then(a.date.cmp(&b.date))
        });
        out.truncate(limit);
        out
    }

    /// (matches, avg_goals_per_match, home_win_rate, draw_rate)
    pub fn averages(
        &self,
        competition: Option<&str>,
        season: Option<i32>,
    ) -> (usize, f64, f64, f64) {
        let mut n = 0usize;
        let mut goals = 0i64;
        let mut home_wins = 0;
        let mut draws = 0;
        for m in &self.matches {
            if let Some(c) = competition {
                if competition_key(c) != m.competition_key {
                    continue;
                }
            }
            if season.is_some_and(|s| m.season != Some(s)) {
                continue;
            }
            n += 1;
            goals += m.home_goal + m.away_goal;
            match m.outcome() {
                "home" => home_wins += 1,
                "draw" => draws += 1,
                _ => {}
            }
        }
        if n == 0 {
            (0, 0.0, 0.0, 0.0)
        } else {
            (
                n,
                goals as f64 / n as f64,
                home_wins as f64 / n as f64,
                draws as f64 / n as f64,
            )
        }
    }

    pub fn competitions_for_team(&self, team: &str) -> Vec<(String, i64)> {
        let mut counts: BTreeMap<String, i64> = BTreeMap::new();
        for m in &self.matches {
            if team_matches(team, &m.home_norm) || team_matches(team, &m.away_norm) {
                *counts.entry(m.competition.clone()).or_default() += 1;
            }
        }
        counts.into_iter().collect()
    }

    /// Distinct raw team names, longest first (for NL team detection).
    pub fn known_teams(&self) -> Vec<String> {
        let mut set = HashSet::new();
        for m in &self.matches {
            set.insert(m.home.clone());
            set.insert(m.away.clone());
        }
        let mut v: Vec<String> = set.into_iter().collect();
        v.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
        v
    }

    pub fn info_json(&self) -> json::Json {
        let mut o = json::Json::obj();
        o.push("total_matches", num(self.matches.len() as i64));
        o.push("total_players", num(self.players.len() as i64));
        let mut src = json::Json::Array(Vec::new());
        if let json::Json::Array(a) = &mut src {
            for (k, v) in &self.sources {
                let mut e = json::Json::obj();
                e.push("file", json::Json::String(k.clone()));
                e.push("rows", num(*v as i64));
                a.push(e);
            }
        }
        o.push("sources", src);
        o
    }

    /// Heuristic natural-language routing over the sample questions in TASK.md.
    /// Returns formatted text (never panics; falls back to listing help).
    pub fn ask(&self, question: &str) -> String {
        let q = normalize::strip_accents(&question.to_lowercase());
        let year: Option<i32> = q
            .split(|c: char| !c.is_ascii_digit())
            .filter(|t| t.len() == 4)
            .find_map(|t| t.parse::<i32>().ok())
            .filter(|y| (2000..=2030).contains(y));
        let competition: Option<&str> = if q.contains("libertadores") {
            Some("Copa Libertadores")
        } else if q.contains("copa do brasil") || q.contains("copa do brasil") {
            Some("Copa do Brasil")
        } else if q.contains("brasileirao")
            || q.contains("serie a")
            || q.contains("campeonato brasileiro")
        {
            Some("Brasileirao")
        } else {
            None
        };
        let teams = self.detect_teams(&q);

        if q.contains("average goals") || q.contains("goals per match") {
            let (n, avg, hw, dr) = self.averages(competition, year);
            return format!(
                "Average goals per match: {:.2} over {} matches (home win rate {:.1}%, draw rate {:.1}%){}",
                avg,
                n,
                hw * 100.0,
                dr * 100.0,
                competition.map(|c| format!(" in {c}")).unwrap_or_default()
            );
        }
        if q.contains("biggest win") {
            return self.format_matches(&self.biggest_wins(competition, 10), "Biggest victories");
        }
        if q.contains("standings")
            || q.contains("who won")
            || q.contains("champion")
            || q.contains("final standings")
        {
            if let (Some(c), Some(y)) = (competition, year) {
                let rows = self.standings(c, y);
                return format_standings(c, y, &rows);
            }
            return "Please specify a competition and season, e.g. \"Who won the 2019 Brasileirao?\"".into();
        }
        if q.contains("home record")
            || q.contains("away record")
            || q.contains("team statistics")
            || q.contains("record for")
        {
            if let Some(team) = teams.first() {
                let st = self.team_stats(
                    team,
                    year,
                    competition,
                    q.contains("home record"),
                    q.contains("away record"),
                );
                return format_team_stats(team, &st, year, competition);
            }
        }
        if q.contains("head-to-head")
            || q.contains("head to head")
            || q.contains(" vs ")
            || q.contains(" against ")
        {
            if teams.len() >= 2 {
                return self.format_head_to_head(&teams[0], &teams[1]);
            }
        }
        if q.contains("last play") || q.contains("last match") || q.contains("when did") {
            if teams.len() >= 2 {
                let mut qq = Query {
                    team: Some(teams[0].clone()),
                    opponent: Some(teams[1].clone()),
                    ..Default::default()
                };
                qq.limit = None;
                let mut ms = self.find_matches(&qq);
                ms.sort_by(|a, b| b.date.cmp(&a.date));
                if let Some(m) = ms.first() {
                    return format!(
                        "Most recent {} vs {} match: {} {} {}-{} {} ({})",
                        teams[0],
                        teams[1],
                        m.date,
                        m.home,
                        m.home_goal,
                        m.away_goal,
                        m.away,
                        m.competition
                    );
                }
                return format!("No matches found between {0} and {1}.", teams[0], teams[1]);
            }
        }
        if (q.contains("players")
            || q.contains("highest-rated")
            || q.contains("top")
            || q.contains("rated"))
            && !q.contains("matches")
        {
            let mut pq = PlayerQuery {
                limit: Some(10),
                ..Default::default()
            };
            if q.contains("brazilian") || q.contains("brazil") {
                pq.nationality = Some("Brazil".into());
            }
            if let Some(team) = teams.first() {
                // players whose club mentions the team (FIFA clubs are often foreign)
                pq.club = Some(team.clone());
            }
            if q.contains("forward") {
                pq.position = Some("ST".into());
            }
            let found = self.search_players(&pq);
            if found.is_empty() {
                return "No players matched that query.".into();
            }
            return format_players(&found, "Top-rated players");
        }
        if q.contains("who is") || q.contains("player") {
            let mut pq = PlayerQuery {
                limit: Some(10),
                ..Default::default()
            };
            // crude name extraction: words after "who is" / "player"
            if let Some(rest) = q.split("who is").nth(1) {
                pq.name = rest
                    .trim()
                    .trim_end_matches('?')
                    .split_whitespace()
                    .next()
                    .map(|s| s.to_string());
            }
            if pq.name.is_none() {
                if let Some(rest) = q.split("player ").nth(1) {
                    pq.name = rest.split_whitespace().next().map(|s| s.to_string());
                }
            }
            let found = self.search_players(&pq);
            if found.is_empty() {
                return "Player not found in the FIFA dataset.".into();
            }
            return format_players(&found, "Player results");
        }
        if q.contains("competitions has")
            || q.contains("competitions have")
            || q.contains("played in")
        {
            if let Some(team) = teams.first() {
                let comps = self.competitions_for_team(team);
                if comps.is_empty() {
                    return format!("No matches found for {team}.");
                }
                let lines: Vec<String> = comps
                    .iter()
                    .map(|(c, n)| format!("- {c}: {n} matches"))
                    .collect();
                return format!("Competitions played in by {team}:\n{}", lines.join("\n"));
            }
        }
        if q.contains("matches") || q.contains("played") || q.contains("derby") {
            if let Some(team) = teams.first() {
                let qq = Query {
                    team: Some(team.clone()),
                    competition: competition.map(|c| c.to_string()),
                    season: year,
                    limit: Some(20),
                    ..Default::default()
                };
                let ms = self.find_matches(&qq);
                return self.format_matches(&ms, &format!("Matches for {team}"));
            }
        }
        if let Some(team) = teams.first() {
            let qq = Query {
                team: Some(team.clone()),
                competition: competition.map(|c| c.to_string()),
                season: year,
                limit: Some(20),
                ..Default::default()
            };
            return self.format_matches(&self.find_matches(&qq), &format!("Matches for {team}"));
        }
        "I could not understand that question. Try e.g. \"Show me Flamengo vs Fluminense\", \"Who won the 2019 Brasileirao?\", \"Top Brazilian players\", or \"Average goals per match in the Brasileirao.\".".to_string()
    }

    fn detect_teams(&self, lower_stripped: &str) -> Vec<String> {
        let mut found = Vec::new();
        for raw in self.known_teams() {
            let norm = normalize::normalize_team(&raw);
            let first = norm.split_whitespace().next().unwrap_or("");
            if first.len() < 4 {
                continue;
            }
            // Match on the distinctive head token (e.g. "flamengo", "gremio")
            // plus a distinctive second token when present, to avoid "Sport"
            // matching "Sport Recife" queries ambiguously.
            let head_hit = lower_stripped
                .split(|c: char| !c.is_alphanumeric())
                .any(|t| t == first);
            if head_hit {
                // Avoid duplicates by normalized name.
                if !found
                    .iter()
                    .any(|f: &String| normalize::normalize_team(f) == norm)
                {
                    found.push(raw);
                }
            }
        }
        found
    }

    pub fn format_matches(&self, matches: &[Match], title: &str) -> String {
        if matches.is_empty() {
            return format!("{title}: no matches found.");
        }
        let mut out = format!("{title} ({} matches):", matches.len());
        for m in matches.iter().take(20) {
            let mut line = format!(
                "- {}: {} {}-{} {} ({})",
                if m.date.is_empty() {
                    "????-??-??"
                } else {
                    &m.date
                },
                m.home,
                m.home_goal,
                m.away_goal,
                m.away,
                m.competition
            );
            if let Some(r) = &m.round {
                line.push_str(&format!(" Round {r}"));
            }
            if let Some(s) = &m.stage {
                line.push_str(&format!(" {s}"));
            }
            out.push('\n');
            out.push_str(&line);
        }
        if matches.len() > 20 {
            out.push_str(&format!("\n... and {} more matches.", matches.len() - 20));
        }
        out
    }

    pub fn format_head_to_head(&self, a: &str, b: &str) -> String {
        let (matches, sa, sb, draws) = self.head_to_head(a, b);
        let mut out = format!(
            "Head-to-head: {a} vs {b} — {a} {} wins, {b} {} wins, {} draws ({} matches)",
            sa.wins,
            sb.wins,
            draws,
            matches.len()
        );
        for m in matches.iter().take(20) {
            out.push_str(&format!(
                "\n- {}: {} {}-{} {} ({})",
                m.date, m.home, m.home_goal, m.away_goal, m.away, m.competition
            ));
        }
        if matches.len() > 20 {
            out.push_str(&format!("\n... and {} more.", matches.len() - 20));
        }
        out
    }
}

pub fn format_team_stats(
    team: &str,
    st: &TeamStats,
    season: Option<i32>,
    competition: Option<&str>,
) -> String {
    format!(
        "{team} record{} {}:\n- Matches: {}\n- Wins: {}, Draws: {}, Losses: {}\n- Goals For: {}, Goals Against: {}\n- Win rate: {:.1}%\n- Points: {}",
        season.map(|y| format!(" ({y})")).unwrap_or_default(),
        competition.unwrap_or("all competitions"),
        st.matches,
        st.wins,
        st.draws,
        st.losses,
        st.goals_for,
        st.goals_against,
        st.win_rate() * 100.0,
        st.points()
    )
}

pub fn format_standings(competition: &str, season: i32, rows: &[TeamStats]) -> String {
    if rows.is_empty() {
        return format!("No standings data for {competition} {season}.");
    }
    let mut out = format!("{season} {competition} Standings (calculated from matches):");
    for (i, r) in rows.iter().enumerate() {
        out.push_str(&format!(
            "\n{}. {} - {} pts ({}W, {}D, {}L) GD {:+}",
            i + 1,
            r.team,
            r.points(),
            r.wins,
            r.draws,
            r.losses,
            r.goal_difference()
        ));
        if i == 0 {
            out.push_str(" - Champion");
        }
    }
    out
}

pub fn format_players(players: &[Player], title: &str) -> String {
    let mut out = format!("{title} ({}):", players.len());
    for (i, p) in players.iter().take(20).enumerate() {
        out.push_str(&format!(
            "\n{}. {} - Overall: {}, Position: {}, Club: {}, Nationality: {}",
            i + 1,
            p.name,
            p.overall
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into()),
            p.position,
            p.club,
            p.nationality
        ));
    }
    out
}

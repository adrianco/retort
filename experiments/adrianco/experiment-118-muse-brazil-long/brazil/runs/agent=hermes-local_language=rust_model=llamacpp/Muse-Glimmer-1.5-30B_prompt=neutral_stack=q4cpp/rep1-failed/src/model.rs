//! Data model and CSV loaders for all six Kaggle files.
//!
//! Every match file is normalized into a single `Match` shape. Matches that
//! appear in more than one source (e.g. a 2015 Brasileirão game in both
//! `Brasileirao_Matches.csv` and `novo_campeonato_brasileiro.csv`, or in
//! `BR-Football-Dataset.csv`) are de-duplicated by
//! (date, canonical home, canonical away, home goals, away goals) so
//! standings / averages count each fixture once.

use crate::normalize::{canonical_competition, canonical_team, parse_date, parse_int, Date};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub const MATCH_FILES: &[&str] = &[
    "Brasileirao_Matches.csv",
    "Brazilian_Cup_Matches.csv",
    "Libertadores_Matches.csv",
    "BR-Football-Dataset.csv",
    "novo_campeonato_brasileiro.csv",
];
pub const PLAYER_FILE: &str = "fifa_data.csv";

#[derive(Clone, Debug, Serialize)]
pub struct Match {
    pub date: Date,
    pub home_team: String,
    pub away_team: String,
    /// Canonical keys for matching (see `normalize::canonical_team`).
    pub home_key: String,
    pub away_key: String,
    pub home_goals: i64,
    pub away_goals: i64,
    pub season: i32,
    pub competition: String,
    pub round: Option<String>,
    pub stage: Option<String>,
    pub source: String,
    #[serde(skip_serializing)]
    pub home_corners: Option<i64>,
    #[serde(skip_serializing)]
    pub away_corners: Option<i64>,
    #[serde(skip_serializing)]
    pub home_shots: Option<i64>,
    #[serde(skip_serializing)]
    pub away_shots: Option<i64>,
    #[serde(skip_serializing)]
    pub home_attacks: Option<i64>,
    #[serde(skip_serializing)]
    pub away_attacks: Option<i64>,
}

impl Match {
    pub fn winner(&self) -> &'static str {
        if self.home_goals > self.away_goals {
            "home"
        } else if self.away_goals > self.home_goals {
            "away"
        } else {
            "draw"
        }
    }
    pub fn total_goals(&self) -> i64 {
        self.home_goals + self.away_goals
    }
    pub fn margin(&self) -> i64 {
        (self.home_goals - self.away_goals).abs()
    }
    pub fn display(&self) -> String {
        let mut s = format!(
            "{}: {} {}-{} {} ({})",
            self.date.iso(),
            self.home_team,
            self.home_goals,
            self.away_goals,
            self.away_team,
            self.competition
        );
        if let Some(r) = &self.round {
            s.push_str(&format!(" Round {r}"));
        }
        if let Some(st) = &self.stage {
            s.push_str(&format!(" - {st}"));
        }
        s
    }
    fn dedup_key(&self) -> (String, String, String, i64, i64) {
        (
            self.date.iso(),
            self.home_key.clone(),
            self.away_key.clone(),
            self.home_goals,
            self.away_goals,
        )
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Player {
    pub id: Option<i64>,
    pub name: String,
    pub age: Option<i64>,
    pub nationality: String,
    pub overall: Option<i64>,
    pub potential: Option<i64>,
    pub club: String,
    pub position: String,
    pub jersey_number: Option<i64>,
    pub height: String,
    pub weight: String,
    pub preferred_foot: String,
    /// Every other numeric skill/attribute column, e.g. "Finishing": 95.
    pub attributes: BTreeMap<String, i64>,
}

#[derive(Clone, Debug, Default)]
pub struct Store {
    pub matches: Vec<Match>,
    pub players: Vec<Player>,
    /// Rows read per file before de-duplication (matches) / total rows (players).
    pub file_counts: BTreeMap<String, usize>,
    /// How many duplicate matches were dropped.
    pub duplicates_removed: usize,
}

impl Store {
    /// Load every dataset from `dir` (the `data/kaggle` directory).
    /// Errors if any of the six files is missing or unparsable.
    pub fn load_from_dir(dir: &Path) -> Result<Store, String> {
        let mut store = Store::default();
        let mut seen: HashSet<(String, String, String, i64, i64)> = HashSet::new();
        for file in MATCH_FILES {
            let path = dir.join(file);
            let rows = read_csv(&path)?;
            let mut loaded = 0usize;
            for rec in rows {
                if let Some(m) = parse_match(file, &rec) {
                    loaded += 1;
                    if seen.insert(m.dedup_key()) {
                        store.matches.push(m);
                    } else {
                        store.duplicates_removed += 1;
                    }
                }
            }
            store.file_counts.insert(file.to_string(), loaded);
        }
        store
            .matches
            .sort_by(|a, b| a.date.cmp(&b.date).then(a.home_team.cmp(&b.home_team)));

        let players_path = dir.join(PLAYER_FILE);
        let rows = read_csv(&players_path)?;
        let mut loaded = 0usize;
        for rec in rows {
            if let Some(p) = parse_player(&rec) {
                loaded += 1;
                store.players.push(p);
            }
        }
        store.file_counts.insert(PLAYER_FILE.to_string(), loaded);
        Ok(store)
    }

    pub fn load_default() -> Result<Store, String> {
        // data/kaggle relative to the working directory, or relative to the
        // crate root (tests / `cargo run` from the repo root both work).
        let cwd = PathBuf::from("data/kaggle");
        if cwd.join(PLAYER_FILE).exists() {
            return Self::load_from_dir(&cwd);
        }
        let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/kaggle");
        Self::load_from_dir(&crate_dir)
    }
}

/// Read a CSV file into `Vec<BTreeMap<header_lowercase, value>>`,
/// tolerating a UTF-8 BOM, CRLF, and quoted fields.
pub fn read_csv(path: &Path) -> Result<Vec<BTreeMap<String, String>>, String> {
    let mut text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if text.starts_with('\u{feff}') {
        text.remove(0);
    }
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .has_headers(true)
        .from_reader(text.as_bytes());
    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| e.to_string())?
        .iter()
        .map(|h| h.trim().trim_matches('\u{feff}').to_lowercase())
        .collect();
    let mut out = Vec::new();
    for result in rdr.records() {
        let record = result.map_err(|e| format!("{}: {e}", path.display()))?;
        let mut row = BTreeMap::new();
        for (i, header) in headers.iter().enumerate() {
            if !header.is_empty() {
                row.insert(header.clone(), record.get(i).unwrap_or("").to_string());
            }
        }
        out.push(row);
    }
    Ok(out)
}

fn get<'a>(row: &'a BTreeMap<String, String>, key: &str) -> &'a str {
    row.get(key).map(String::as_str).unwrap_or("")
}

fn season_of(row: &BTreeMap<String, String>, keys: &[&str]) -> i32 {
    for k in keys {
        if let Some(v) = parse_int(get(row, k)) {
            return v as i32;
        }
    }
    0
}

fn parse_match(file: &str, row: &BTreeMap<String, String>) -> Option<Match> {
    let (home, away, hg, ag, date_raw, season, round, stage) = match file {
        "Brasileirao_Matches.csv" => (
            get(row, "home_team"),
            get(row, "away_team"),
            get(row, "home_goal"),
            get(row, "away_goal"),
            get(row, "datetime"),
            season_of(row, &["season"]),
            Some(get(row, "round").to_string()),
            None,
        ),
        "Brazilian_Cup_Matches.csv" => (
            get(row, "home_team"),
            get(row, "away_team"),
            get(row, "home_goal"),
            get(row, "away_goal"),
            get(row, "datetime"),
            season_of(row, &["season"]),
            Some(get(row, "round").to_string()),
            None,
        ),
        "Libertadores_Matches.csv" => (
            get(row, "home_team"),
            get(row, "away_team"),
            get(row, "home_goal"),
            get(row, "away_goal"),
            get(row, "datetime"),
            season_of(row, &["season"]),
            None,
            Some(get(row, "stage").to_string()),
        ),
        "BR-Football-Dataset.csv" => (
            get(row, "home"),
            get(row, "away"),
            get(row, "home_goal"),
            get(row, "away_goal"),
            get(row, "date"),
            season_of(row, &[]),
            None,
            None,
        ),
        "novo_campeonato_brasileiro.csv" => (
            get(row, "equipe_mandante"),
            get(row, "equipe_visitante"),
            get(row, "gols_mandante"),
            get(row, "gols_visitante"),
            get(row, "data"),
            season_of(row, &["ano"]),
            Some(get(row, "rodada").to_string()),
            None,
        ),
        _ => return None,
    };
    let home = home.trim();
    let away = away.trim();
    if home.is_empty() || away.is_empty() {
        return None;
    }
    let date = parse_date(date_raw)?;
    let home_goals = parse_int(hg)?;
    let away_goals = parse_int(ag)?;
    let tournament = if file == "BR-Football-Dataset.csv" {
        get(row, "tournament")
    } else {
        ""
    };
    let competition = canonical_competition(file, tournament);
    // BR-Football has no season column; derive it from the date.
    let season = if season == 0 { date.year } else { season };
    Some(Match {
        date,
        home_team: home.to_string(),
        away_team: away.to_string(),
        home_key: canonical_team(home),
        away_key: canonical_team(away),
        home_goals,
        away_goals,
        season,
        competition,
        round: round.filter(|r| !r.is_empty()),
        stage: stage.filter(|s| !s.is_empty()),
        source: file.to_string(),
        home_corners: parse_int(get(row, "home_corner")),
        away_corners: parse_int(get(row, "away_corner")),
        home_shots: parse_int(get(row, "home_shots")),
        away_shots: parse_int(get(row, "away_shots")),
        home_attacks: parse_int(get(row, "home_attack")),
        away_attacks: parse_int(get(row, "away_attack")),
    })
}

const PLAYER_CORE: &[&str] = &[
    "id",
    "name",
    "age",
    "nationality",
    "overall",
    "potential",
    "club",
    "position",
    "jersey number",
    "height",
    "weight",
    "preferred foot",
];

fn parse_player(row: &BTreeMap<String, String>) -> Option<Player> {
    let name = get(row, "name").trim();
    if name.is_empty() {
        return None;
    }
    let mut attributes = BTreeMap::new();
    for (k, v) in row {
        if !PLAYER_CORE.contains(&k.as_str()) {
            if let Some(n) = parse_int(v) {
                attributes.insert(k.clone(), n);
            }
        }
    }
    Some(Player {
        id: parse_int(get(row, "id")),
        name: name.to_string(),
        age: parse_int(get(row, "age")),
        nationality: get(row, "nationality").trim().to_string(),
        overall: parse_int(get(row, "overall")),
        potential: parse_int(get(row, "potential")),
        club: get(row, "club").trim().to_string(),
        position: get(row, "position").trim().to_string(),
        jersey_number: parse_int(get(row, "jersey number")),
        height: get(row, "height").trim().to_string(),
        weight: get(row, "weight").trim().to_string(),
        preferred_foot: get(row, "preferred foot").trim().to_string(),
        attributes,
    })
}

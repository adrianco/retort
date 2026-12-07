//! CSV loaders for the six bundled Kaggle datasets.
//!
//! Each match file is normalised into [`Match`] records. Records describing
//! the same fixture (same date, teams and score) across files are kept once,
//! so overlapping sources do not double count results.

use std::collections::HashMap;
use std::fmt;
use std::fs::File;
use std::path::{Path, PathBuf};

use crate::date::Date;
use crate::model::{Match, Player};
use crate::team::{TeamName, fold, parse_team};

#[derive(Debug)]
pub enum LoadError {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    Csv {
        path: PathBuf,
        source: csv::Error,
    },
    MissingColumn {
        file: String,
        column: String,
    },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Io { path, source } => write!(f, "cannot open {}: {source}", path.display()),
            LoadError::Csv { path, source } => {
                write!(f, "cannot parse {}: {source}", path.display())
            }
            LoadError::MissingColumn { file, column } => {
                write!(f, "{file} is missing required column '{column}'")
            }
        }
    }
}

impl std::error::Error for LoadError {}

/// Per-file load statistics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileReport {
    pub file: &'static str,
    pub rows: usize,
    pub loaded: usize,
    pub skipped: usize,
    pub duplicates: usize,
}

/// Summary of everything the loader read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadReport {
    pub files: Vec<FileReport>,
}

/// Everything read from a data directory.
pub struct Loaded {
    pub matches: Vec<Match>,
    pub players: Vec<Player>,
    pub report: LoadReport,
}

/// Which column supplies a match's competition name.
enum CompetitionSource {
    Fixed(&'static str),
    Column(&'static str),
}

/// Column layout of one match file.
struct MatchLayout {
    file: &'static str,
    date: &'static str,
    home: &'static str,
    away: &'static str,
    home_goals: &'static str,
    away_goals: &'static str,
    season: Option<&'static str>,
    round: Option<&'static str>,
    stage: Option<&'static str>,
    competition: CompetitionSource,
    home_state: Option<&'static str>,
    away_state: Option<&'static str>,
}

const MATCH_LAYOUTS: &[MatchLayout] = &[
    MatchLayout {
        file: "Brasileirao_Matches.csv",
        date: "datetime",
        home: "home_team",
        away: "away_team",
        home_goals: "home_goal",
        away_goals: "away_goal",
        season: Some("season"),
        round: Some("round"),
        stage: None,
        competition: CompetitionSource::Fixed("Brasileirão Série A"),
        home_state: Some("home_team_state"),
        away_state: Some("away_team_state"),
    },
    MatchLayout {
        file: "Brazilian_Cup_Matches.csv",
        date: "datetime",
        home: "home_team",
        away: "away_team",
        home_goals: "home_goal",
        away_goals: "away_goal",
        season: Some("season"),
        round: Some("round"),
        stage: None,
        competition: CompetitionSource::Fixed("Copa do Brasil"),
        home_state: None,
        away_state: None,
    },
    MatchLayout {
        file: "Libertadores_Matches.csv",
        date: "datetime",
        home: "home_team",
        away: "away_team",
        home_goals: "home_goal",
        away_goals: "away_goal",
        season: Some("season"),
        round: None,
        stage: Some("stage"),
        competition: CompetitionSource::Fixed("Copa Libertadores"),
        home_state: None,
        away_state: None,
    },
    MatchLayout {
        file: "BR-Football-Dataset.csv",
        date: "date",
        home: "home",
        away: "away",
        home_goals: "home_goal",
        away_goals: "away_goal",
        season: None,
        round: None,
        stage: None,
        competition: CompetitionSource::Column("tournament"),
        home_state: None,
        away_state: None,
    },
    MatchLayout {
        file: "novo_campeonato_brasileiro.csv",
        date: "Data",
        home: "Equipe_mandante",
        away: "Equipe_visitante",
        home_goals: "Gols_mandante",
        away_goals: "Gols_visitante",
        season: Some("Ano"),
        round: Some("Rodada"),
        stage: None,
        competition: CompetitionSource::Fixed("Brasileirão Série A"),
        home_state: Some("Mandante_UF"),
        away_state: Some("Visitante_UF"),
    },
];

const PLAYER_FILE: &str = "fifa_data.csv";

/// Loads every dataset from `dir`. All six files are required.
pub fn load_dir(dir: &Path) -> Result<Loaded, LoadError> {
    let mut reports = Vec::new();
    let mut raw = Vec::new();
    for (file_idx, layout) in MATCH_LAYOUTS.iter().enumerate() {
        let (file_matches, report) = read_match_file(dir, layout)?;
        raw.extend(file_matches.into_iter().map(|m| (file_idx, m)));
        reports.push(report);
    }
    let matches = merge_fixtures(raw, &mut reports);

    let (players, player_report) = load_players(&dir.join(PLAYER_FILE))?;
    reports.push(player_report);

    Ok(Loaded {
        matches,
        players,
        report: LoadReport { files: reports },
    })
}

/// Dates from different files for one fixture can differ by a few days.
const DATE_TOLERANCE_DAYS: i64 = 7;

fn same_fixture(kept: &Match, candidate: &Match) -> bool {
    let gap = (kept.date.day_number() - candidate.date.day_number()).abs();
    gap <= DATE_TOLERANCE_DAYS
        && kept.home_goals == candidate.home_goals
        && kept.away_goals == candidate.away_goals
        && states_compatible(&kept.home, &candidate.home)
        && states_compatible(&kept.away, &candidate.away)
}

/// States conflict only when both sides name a state and the states differ.
fn states_compatible(a: &TeamName, b: &TeamName) -> bool {
    match (&a.state, &b.state) {
        (Some(x), Some(y)) => x == y,
        _ => true,
    }
}

/// Fraction of a base name's stateful records that must share one state
/// before state-less records with that name are assigned it.
const DOMINANT_STATE_SHARE: f64 = 0.9;

/// For each base name, the state carried by at least [`DOMINANT_STATE_SHARE`]
/// of its stateful records (e.g. "flamengo" -> "RJ"; "atletico" stays ambiguous).
fn dominant_states(matches: &[Match]) -> HashMap<String, String> {
    let mut counts: HashMap<&str, HashMap<&str, usize>> = HashMap::new();
    for m in matches {
        for team in [&m.home, &m.away] {
            if let Some(state) = &team.state {
                *counts
                    .entry(&team.base)
                    .or_default()
                    .entry(state)
                    .or_default() += 1;
            }
        }
    }
    counts
        .into_iter()
        .filter_map(|(base, by_state)| {
            let total: usize = by_state.values().sum();
            let (state, top) = by_state.into_iter().max_by_key(|(_, n)| *n)?;
            (top as f64 / total as f64 >= DOMINANT_STATE_SHARE)
                .then(|| (base.to_string(), state.to_string()))
        })
        .collect()
}

/// Collapses fixtures reported by several files into one record.
///
/// Two records are the same fixture when competition, season, ordered team
/// base names and score agree, their dates are within a week, and their
/// states do not conflict. The first copy is kept and borrows any state the
/// later copy supplies. Remaining state-less teams take the state if their
/// base name has exactly one state across the whole dataset.
fn merge_fixtures(raw: Vec<(usize, Match)>, reports: &mut [FileReport]) -> Vec<Match> {
    type PairKey = (String, i32, String, String);
    let mut index: HashMap<PairKey, Vec<usize>> = HashMap::new();
    let mut out: Vec<Match> = Vec::new();
    for (file_idx, m) in raw {
        let key: PairKey = (
            m.competition.clone(),
            m.season,
            m.home.base.clone(),
            m.away.base.clone(),
        );
        let existing = index.get(&key).and_then(|candidates| {
            candidates
                .iter()
                .copied()
                .find(|&i| same_fixture(&out[i], &m))
        });
        match existing {
            Some(idx) => {
                let kept = &mut out[idx];
                if kept.home.state.is_none() {
                    kept.home.state = m.home.state.clone();
                }
                if kept.away.state.is_none() {
                    kept.away.state = m.away.state.clone();
                }
                reports[file_idx].loaded -= 1;
                reports[file_idx].duplicates += 1;
            }
            None => {
                index.entry(key).or_default().push(out.len());
                out.push(m);
            }
        }
    }

    let dominant = dominant_states(&out);
    for m in &mut out {
        for team in [&mut m.home, &mut m.away] {
            if team.state.is_none() {
                team.state = dominant.get(&team.base).cloned();
            }
        }
    }
    out
}

fn open_reader(path: &Path) -> Result<csv::Reader<File>, LoadError> {
    csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_path(path)
        .map_err(|source| match source.kind() {
            csv::ErrorKind::Io(_) => LoadError::Io {
                path: path.to_path_buf(),
                source: std::io::Error::other(source.to_string()),
            },
            _ => LoadError::Csv {
                path: path.to_path_buf(),
                source,
            },
        })
}

/// Column-name to index lookup for one CSV header row.
struct Columns {
    file: &'static str,
    index: HashMap<String, usize>,
}

impl Columns {
    fn new(file: &'static str, headers: &csv::StringRecord) -> Self {
        // Strip the UTF-8 byte-order mark some Kaggle exports carry.
        let index = headers
            .iter()
            .enumerate()
            .map(|(i, h)| (h.trim_start_matches('\u{feff}').to_string(), i))
            .collect();
        Columns { file, index }
    }

    fn require(&self, column: &str) -> Result<usize, LoadError> {
        self.index
            .get(column)
            .copied()
            .ok_or_else(|| LoadError::MissingColumn {
                file: self.file.to_string(),
                column: column.to_string(),
            })
    }

    fn optional(&self, column: Option<&str>) -> Option<usize> {
        column.and_then(|c| self.index.get(c).copied())
    }
}

fn field(record: &csv::StringRecord, idx: Option<usize>) -> &str {
    idx.and_then(|i| record.get(i)).unwrap_or("").trim()
}

fn parse_goals(raw: &str) -> Option<u32> {
    let value: f64 = raw.parse().ok()?;
    if value.is_finite() && value >= 0.0 && value.fract() == 0.0 {
        Some(value as u32)
    } else {
        None
    }
}

/// Maps dataset tournament labels onto canonical competition names.
pub fn canonical_competition(raw: &str) -> String {
    match fold(raw).as_str() {
        "serie a" => "Brasileirão Série A".to_string(),
        "serie b" => "Brasileirão Série B".to_string(),
        "serie c" => "Brasileirão Série C".to_string(),
        "copa do brasil" => "Copa do Brasil".to_string(),
        "copa libertadores" => "Copa Libertadores".to_string(),
        _ => raw.trim().to_string(),
    }
}

fn read_match_file(
    dir: &Path,
    layout: &MatchLayout,
) -> Result<(Vec<Match>, FileReport), LoadError> {
    let path = dir.join(layout.file);
    let mut reader = open_reader(&path)?;
    let headers = reader
        .headers()
        .map_err(|source| LoadError::Csv {
            path: path.clone(),
            source,
        })?
        .clone();
    let cols = Columns::new(layout.file, &headers);

    let date_i = cols.require(layout.date)?;
    let home_i = cols.require(layout.home)?;
    let away_i = cols.require(layout.away)?;
    let hg_i = cols.require(layout.home_goals)?;
    let ag_i = cols.require(layout.away_goals)?;
    let season_i = cols.optional(layout.season);
    let round_i = cols.optional(layout.round);
    let stage_i = cols.optional(layout.stage);
    let home_state_i = cols.optional(layout.home_state);
    let away_state_i = cols.optional(layout.away_state);
    let competition_i = match layout.competition {
        CompetitionSource::Column(name) => Some(cols.require(name)?),
        CompetitionSource::Fixed(_) => None,
    };

    let mut report = FileReport {
        file: layout.file,
        rows: 0,
        loaded: 0,
        skipped: 0,
        duplicates: 0,
    };
    let mut out = Vec::new();
    // `loaded` is provisional here; `merge_fixtures` corrects it for duplicates.

    for result in reader.records() {
        let record = result.map_err(|source| LoadError::Csv {
            path: path.clone(),
            source,
        })?;
        report.rows += 1;

        let date = Date::parse(field(&record, Some(date_i)));
        let home_raw = field(&record, Some(home_i));
        let away_raw = field(&record, Some(away_i));
        let home_goals = parse_goals(field(&record, Some(hg_i)));
        let away_goals = parse_goals(field(&record, Some(ag_i)));

        let (Some(date), Some(home_goals), Some(away_goals)) = (date, home_goals, away_goals)
        else {
            report.skipped += 1;
            continue;
        };
        if home_raw.is_empty() || away_raw.is_empty() {
            report.skipped += 1;
            continue;
        }

        let mut home = parse_team(home_raw);
        let mut away = parse_team(away_raw);
        if home.state.is_none() {
            home.state = non_empty(field(&record, home_state_i));
        }
        if away.state.is_none() {
            away.state = non_empty(field(&record, away_state_i));
        }

        let competition = match layout.competition {
            CompetitionSource::Fixed(name) => name.to_string(),
            CompetitionSource::Column(_) => canonical_competition(field(&record, competition_i)),
        };

        let season = field(&record, season_i)
            .parse::<i32>()
            .unwrap_or_else(|_| date.year());

        out.push(Match {
            date,
            competition,
            season,
            round: non_empty(field(&record, round_i)),
            stage: non_empty(field(&record, stage_i)),
            home,
            away,
            home_goals,
            away_goals,
            source: layout.file,
        });
        report.loaded += 1;
    }

    Ok((out, report))
}

fn non_empty(value: &str) -> Option<String> {
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn load_players(path: &Path) -> Result<(Vec<Player>, FileReport), LoadError> {
    let mut reader = open_reader(path)?;
    let headers = reader
        .headers()
        .map_err(|source| LoadError::Csv {
            path: path.to_path_buf(),
            source,
        })?
        .clone();
    let cols = Columns::new(PLAYER_FILE, &headers);

    let id_i = cols.require("ID")?;
    let name_i = cols.require("Name")?;
    let age_i = cols.require("Age")?;
    let nat_i = cols.require("Nationality")?;
    let overall_i = cols.require("Overall")?;
    let potential_i = cols.require("Potential")?;
    let club_i = cols.require("Club")?;
    let position_i = cols.require("Position")?;
    let jersey_i = cols.optional(Some("Jersey Number"));
    let foot_i = cols.optional(Some("Preferred Foot"));
    let value_i = cols.optional(Some("Value"));
    let wage_i = cols.optional(Some("Wage"));

    let mut report = FileReport {
        file: PLAYER_FILE,
        rows: 0,
        loaded: 0,
        skipped: 0,
        duplicates: 0,
    };
    let mut players = Vec::new();

    for result in reader.records() {
        let record = result.map_err(|source| LoadError::Csv {
            path: path.to_path_buf(),
            source,
        })?;
        report.rows += 1;

        let id = field(&record, Some(id_i)).parse::<u64>();
        let name = field(&record, Some(name_i));
        let age = field(&record, Some(age_i)).parse::<u32>();
        let overall = field(&record, Some(overall_i)).parse::<u32>();
        let potential = field(&record, Some(potential_i)).parse::<u32>();

        let (Ok(id), false, Ok(age), Ok(overall), Ok(potential)) =
            (id, name.is_empty(), age, overall, potential)
        else {
            report.skipped += 1;
            continue;
        };

        players.push(Player {
            id,
            name: name.to_string(),
            age,
            nationality: field(&record, Some(nat_i)).to_string(),
            overall,
            potential,
            club: field(&record, Some(club_i)).to_string(),
            position: field(&record, Some(position_i)).to_string(),
            jersey_number: field(&record, jersey_i).parse().ok(),
            preferred_foot: field(&record, foot_i).to_string(),
            value: field(&record, value_i).to_string(),
            wage: field(&record, wage_i).to_string(),
        });
        report.loaded += 1;
    }

    Ok((players, report))
}

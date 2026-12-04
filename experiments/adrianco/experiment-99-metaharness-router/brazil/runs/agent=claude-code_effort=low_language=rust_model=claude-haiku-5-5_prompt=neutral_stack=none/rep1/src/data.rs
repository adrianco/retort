//! Loading the Kaggle CSV datasets into an in-memory `Dataset`.
//!
//! Context: six files are read from a directory (see `Dataset::load_dir`):
//! five match files and one FIFA player file. Matches from all sources are merged,
//! de-duplicated (the same fixture can appear in overlapping files), and sorted by date.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use crate::dates::Date;
use crate::teams::{parse_team, TeamName};
use crate::QueryError;

pub const BRASILEIRAO_A: &str = "Brasileirão Série A";
pub const BRASILEIRAO_B: &str = "Brasileirão Série B";
pub const BRASILEIRAO_C: &str = "Brasileirão Série C";
pub const COPA_DO_BRASIL: &str = "Copa do Brasil";
pub const COPA_LIBERTADORES: &str = "Copa Libertadores";

/// One played match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub date: Date,
    pub competition: String,
    pub season: i32,
    /// Round number, cup round, or tournament stage, when the source provides one.
    pub round: Option<String>,
    /// Home team as written in the source (display form).
    pub home: String,
    pub away: String,
    pub home_key: String,
    pub away_key: String,
    pub home_goals: u32,
    pub away_goals: u32,
}

/// One player from the FIFA dataset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    pub id: u32,
    pub name: String,
    pub age: u32,
    pub nationality: String,
    pub overall: u32,
    pub potential: u32,
    pub club: String,
    pub position: String,
    pub jersey_number: Option<u32>,
    pub height: String,
    pub weight: String,
    pub value: String,
    pub preferred_foot: String,
}

/// Row counts for one source file, reported at load time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceReport {
    pub file: &'static str,
    pub rows: usize,
    pub loaded: usize,
    pub skipped: usize,
    pub duplicates: usize,
}

/// The loaded knowledge base.
#[derive(Debug, Clone, Default)]
pub struct Dataset {
    pub matches: Vec<Match>,
    pub players: Vec<Player>,
    pub reports: Vec<SourceReport>,
    team_names: HashMap<String, String>,
}

/// Error while reading or parsing a dataset file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataError(pub String);

impl std::fmt::Display for DataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DataError {}

/// Result of parsing one file.
#[derive(Debug, Clone)]
pub struct Parsed<T> {
    pub items: Vec<T>,
    pub rows: usize,
    pub skipped: usize,
}

/// Detects the same fixture appearing in several source files.
///
/// Sources disagree on dates by up to one day (time-zone rollover) and on team
/// spelling, so a fixture is a duplicate when the same teams (same home/away
/// orientation) and score were already seen on a date within one day.
#[derive(Default)]
struct FixtureIndex {
    by_result: HashMap<(String, String, u32, u32), Vec<Date>>,
}

impl FixtureIndex {
    /// Returns `true` and records the match if it is new; `false` if it duplicates one already seen.
    fn insert_if_new(&mut self, m: &Match) -> bool {
        let key = (
            m.home_key.clone(),
            m.away_key.clone(),
            m.home_goals,
            m.away_goals,
        );
        let dates = self.by_result.entry(key).or_default();
        let is_duplicate = dates.iter().any(|d| days_apart(*d, m.date) <= 1);
        if !is_duplicate {
            dates.push(m.date);
        }
        !is_duplicate
    }
}

/// Absolute difference in calendar days between two dates.
fn days_apart(a: Date, b: Date) -> i64 {
    (a.day_number() - b.day_number()).abs()
}

type MatchParser = fn(&str) -> Result<Parsed<Match>, DataError>;

const MATCH_SOURCES: [(&str, MatchParser); 5] = [
    ("Brasileirao_Matches.csv", parse_brasileirao),
    ("Brazilian_Cup_Matches.csv", parse_cup),
    ("Libertadores_Matches.csv", parse_libertadores),
    ("BR-Football-Dataset.csv", parse_br_football),
    (
        "novo_campeonato_brasileiro.csv",
        parse_historical_brasileirao,
    ),
];

const PLAYER_SOURCE: &str = "fifa_data.csv";

impl Dataset {
    /// Loads all six datasets from `dir`. Every file must be present and parseable.
    pub fn load_dir(dir: &Path) -> Result<Dataset, DataError> {
        let mut matches = Vec::new();
        let mut seen = FixtureIndex::default();
        let mut reports = Vec::new();

        for (file, parse) in MATCH_SOURCES {
            let parsed = parse(&read_file(dir, file)?)?;
            let mut report = SourceReport {
                file,
                rows: parsed.rows,
                loaded: 0,
                skipped: parsed.skipped,
                duplicates: 0,
            };
            for m in parsed.items {
                if seen.insert_if_new(&m) {
                    report.loaded += 1;
                    matches.push(m);
                } else {
                    report.duplicates += 1;
                }
            }
            reports.push(report);
        }

        let players = parse_players(&read_file(dir, PLAYER_SOURCE)?)?;
        reports.push(SourceReport {
            file: PLAYER_SOURCE,
            rows: players.rows,
            loaded: players.items.len(),
            skipped: players.skipped,
            duplicates: 0,
        });

        Ok(Dataset::from_parts(matches, players.items, reports))
    }

    /// Builds a dataset from already-parsed parts. Matches are sorted by date.
    pub fn from_parts(
        mut matches: Vec<Match>,
        players: Vec<Player>,
        reports: Vec<SourceReport>,
    ) -> Dataset {
        matches.sort_by_key(|m| m.date);
        let mut team_names = HashMap::new();
        for m in &matches {
            team_names
                .entry(m.home_key.clone())
                .or_insert_with(|| m.home.clone());
            team_names
                .entry(m.away_key.clone())
                .or_insert_with(|| m.away.clone());
        }
        Dataset {
            matches,
            players,
            reports,
            team_names,
        }
    }

    /// Display name for a team key, if the team appears in the match data.
    pub fn team_name(&self, key: &str) -> Option<&str> {
        self.team_names.get(key).map(String::as_str)
    }

    /// All team keys present in the match data, sorted.
    pub fn team_keys(&self) -> BTreeSet<&str> {
        self.team_names.keys().map(String::as_str).collect()
    }

    /// Resolves a user-supplied team name to the team keys it refers to.
    ///
    /// An exact key match wins. Otherwise, a bare name such as `Atletico` matches
    /// all keys that begin with it (`atletico mg`, `atletico pr`, ...).
    pub fn resolve_team(&self, raw: &str) -> Result<Vec<String>, QueryError> {
        let TeamName { key, .. } = parse_team(raw);
        if key.is_empty() {
            return Err(QueryError("team name is empty".to_string()));
        }
        if self.team_names.contains_key(&key) {
            return Ok(vec![key]);
        }
        let prefix = format!("{key} ");
        let mut found: Vec<String> = self
            .team_names
            .keys()
            .filter(|k| k.starts_with(&prefix))
            .cloned()
            .collect();
        if found.is_empty() {
            return Err(QueryError(format!("unknown team: {raw}")));
        }
        found.sort();
        Ok(found)
    }
}

fn read_file(dir: &Path, name: &str) -> Result<String, DataError> {
    let path = dir.join(name);
    let bytes = std::fs::read(&path)
        .map_err(|e| DataError(format!("cannot read {}: {e}", path.display())))?;
    // Lossy conversion keeps loading robust to stray bytes; the files are UTF-8.
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// A parsed CSV file with column lookup by header name.
struct Table {
    columns: HashMap<String, usize>,
    records: Vec<csv::StringRecord>,
}

impl Table {
    /// Trimmed value of `column` in `record`, or `""` if the column or cell is absent.
    fn get<'a>(&self, record: &'a csv::StringRecord, column: &str) -> &'a str {
        self.columns
            .get(column)
            .and_then(|&i| record.get(i))
            .unwrap_or("")
            .trim()
    }
}

fn read_table(file: &str, content: &str, required: &[&str]) -> Result<Table, DataError> {
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(content.as_bytes());
    let headers = reader
        .headers()
        .map_err(|e| DataError(format!("{file}: invalid header: {e}")))?
        .clone();
    let columns: HashMap<String, usize> = headers
        .iter()
        .enumerate()
        .map(|(i, h)| (h.trim_start_matches('\u{feff}').trim().to_string(), i))
        .collect();

    let missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|c| !columns.contains_key(*c))
        .collect();
    if !missing.is_empty() {
        return Err(DataError(format!(
            "{file}: missing columns: {}",
            missing.join(", ")
        )));
    }

    let mut records = Vec::new();
    for record in reader.records() {
        records.push(record.map_err(|e| DataError(format!("{file}: malformed row: {e}")))?);
    }
    Ok(Table { columns, records })
}

fn parse_records<T>(
    file: &str,
    content: &str,
    required: &[&str],
    mut build: impl FnMut(&Table, &csv::StringRecord) -> Option<T>,
) -> Result<Parsed<T>, DataError> {
    let table = read_table(file, content, required)?;
    let mut items = Vec::with_capacity(table.records.len());
    let mut skipped = 0;
    for record in &table.records {
        match build(&table, record) {
            Some(item) => items.push(item),
            None => skipped += 1,
        }
    }
    Ok(Parsed {
        items,
        rows: table.records.len(),
        skipped,
    })
}

#[allow(clippy::too_many_arguments)]
fn make_match(
    date: Date,
    competition: &str,
    season: Option<i32>,
    round: Option<&str>,
    home: &str,
    away: &str,
    home_goals: &str,
    away_goals: &str,
) -> Option<Match> {
    let home_goals = parse_goals(home_goals)?;
    let away_goals = parse_goals(away_goals)?;
    let home_team = parse_team(home);
    let away_team = parse_team(away);
    if home_team.key.is_empty() || away_team.key.is_empty() {
        return None;
    }
    Some(Match {
        date,
        competition: competition.to_string(),
        season: season.unwrap_or(date.year),
        round: round.filter(|r| !r.is_empty()).map(str::to_string),
        home: home_team.display,
        away: away_team.display,
        home_key: home_team.key,
        away_key: away_team.key,
        home_goals,
        away_goals,
    })
}

/// Goals appear as `2`, `2.0` or `2` in quotes. Negative or fractional values are rejected.
fn parse_goals(raw: &str) -> Option<u32> {
    let value: f64 = raw.trim().parse().ok()?;
    if value.is_finite() && value >= 0.0 && value.fract() == 0.0 && value <= u32::MAX as f64 {
        Some(value as u32)
    } else {
        None
    }
}

fn parse_season(raw: &str) -> Option<i32> {
    raw.trim().parse().ok()
}

/// `Brasileirao_Matches.csv`: datetime, home_team, away_team, home_goal, away_goal, season, round.
pub fn parse_brasileirao(content: &str) -> Result<Parsed<Match>, DataError> {
    parse_records(
        "Brasileirao_Matches.csv",
        content,
        &[
            "datetime",
            "home_team",
            "away_team",
            "home_goal",
            "away_goal",
            "season",
            "round",
        ],
        |t, r| {
            let date = Date::parse(t.get(r, "datetime"))?;
            make_match(
                date,
                BRASILEIRAO_A,
                parse_season(t.get(r, "season")),
                Some(t.get(r, "round")),
                t.get(r, "home_team"),
                t.get(r, "away_team"),
                t.get(r, "home_goal"),
                t.get(r, "away_goal"),
            )
        },
    )
}

/// `Brazilian_Cup_Matches.csv`: round, datetime, home_team, away_team, home_goal, away_goal, season.
pub fn parse_cup(content: &str) -> Result<Parsed<Match>, DataError> {
    parse_records(
        "Brazilian_Cup_Matches.csv",
        content,
        &[
            "round",
            "datetime",
            "home_team",
            "away_team",
            "home_goal",
            "away_goal",
            "season",
        ],
        |t, r| {
            let date = Date::parse(t.get(r, "datetime"))?;
            make_match(
                date,
                COPA_DO_BRASIL,
                parse_season(t.get(r, "season")),
                Some(t.get(r, "round")),
                t.get(r, "home_team"),
                t.get(r, "away_team"),
                t.get(r, "home_goal"),
                t.get(r, "away_goal"),
            )
        },
    )
}

/// `Libertadores_Matches.csv`: datetime, home_team, away_team, home_goal, away_goal, season, stage.
pub fn parse_libertadores(content: &str) -> Result<Parsed<Match>, DataError> {
    parse_records(
        "Libertadores_Matches.csv",
        content,
        &[
            "datetime",
            "home_team",
            "away_team",
            "home_goal",
            "away_goal",
            "season",
            "stage",
        ],
        |t, r| {
            let date = Date::parse(t.get(r, "datetime"))?;
            make_match(
                date,
                COPA_LIBERTADORES,
                parse_season(t.get(r, "season")),
                Some(t.get(r, "stage")),
                t.get(r, "home_team"),
                t.get(r, "away_team"),
                t.get(r, "home_goal"),
                t.get(r, "away_goal"),
            )
        },
    )
}

/// `BR-Football-Dataset.csv`: tournament, home, away, home_goal, away_goal, date, ...
pub fn parse_br_football(content: &str) -> Result<Parsed<Match>, DataError> {
    parse_records(
        "BR-Football-Dataset.csv",
        content,
        &[
            "tournament",
            "home",
            "away",
            "home_goal",
            "away_goal",
            "date",
        ],
        |t, r| {
            let date = Date::parse(t.get(r, "date"))?;
            let competition = br_football_competition(t.get(r, "tournament"));
            make_match(
                date,
                &competition,
                None,
                None,
                t.get(r, "home"),
                t.get(r, "away"),
                t.get(r, "home_goal"),
                t.get(r, "away_goal"),
            )
        },
    )
}

fn br_football_competition(tournament: &str) -> String {
    match tournament {
        "Serie A" => BRASILEIRAO_A.to_string(),
        "Serie B" => BRASILEIRAO_B.to_string(),
        "Serie C" => BRASILEIRAO_C.to_string(),
        "Copa do Brasil" => COPA_DO_BRASIL.to_string(),
        other => other.to_string(),
    }
}

/// `novo_campeonato_brasileiro.csv` (2003–2019): ID, Data (DD/MM/YYYY), Ano, Rodada,
/// Equipe_mandante, Equipe_visitante, Gols_mandante, Gols_visitante, ...
pub fn parse_historical_brasileirao(content: &str) -> Result<Parsed<Match>, DataError> {
    parse_records(
        "novo_campeonato_brasileiro.csv",
        content,
        &[
            "Data",
            "Ano",
            "Rodada",
            "Equipe_mandante",
            "Equipe_visitante",
            "Gols_mandante",
            "Gols_visitante",
        ],
        |t, r| {
            let date = Date::parse(t.get(r, "Data"))?;
            make_match(
                date,
                BRASILEIRAO_A,
                parse_season(t.get(r, "Ano")),
                Some(t.get(r, "Rodada")),
                t.get(r, "Equipe_mandante"),
                t.get(r, "Equipe_visitante"),
                t.get(r, "Gols_mandante"),
                t.get(r, "Gols_visitante"),
            )
        },
    )
}

/// `fifa_data.csv`. Rows without a name, age, overall rating or nationality are skipped.
pub fn parse_players(content: &str) -> Result<Parsed<Player>, DataError> {
    parse_records(
        PLAYER_SOURCE,
        content,
        &[
            "Name",
            "Age",
            "Nationality",
            "Overall",
            "Potential",
            "Club",
            "Position",
        ],
        |t, r| {
            let name = t.get(r, "Name");
            if name.is_empty() {
                return None;
            }
            Some(Player {
                id: t.get(r, "ID").parse().unwrap_or(0),
                name: name.to_string(),
                age: t.get(r, "Age").parse().ok()?,
                nationality: t.get(r, "Nationality").to_string(),
                overall: t.get(r, "Overall").parse().ok()?,
                potential: t.get(r, "Potential").parse().ok()?,
                club: t.get(r, "Club").to_string(),
                position: t.get(r, "Position").to_string(),
                jersey_number: t.get(r, "Jersey Number").parse().ok(),
                height: t.get(r, "Height").to_string(),
                weight: t.get(r, "Weight").to_string(),
                value: t.get(r, "Value").to_string(),
                preferred_foot: t.get(r, "Preferred Foot").to_string(),
            })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brasileirao_rows_parse_with_round_and_season() {
        let csv = "datetime,home_team,home_team_state,away_team,away_team_state,home_goal,away_goal,season,round\n\
                   2019-10-27 16:00:00,\"Flamengo-RJ\",RJ,\"Grêmio-RS\",RS,5,0,2019,30\n";
        let parsed = parse_brasileirao(csv).unwrap();
        assert_eq!(parsed.items.len(), 1);
        let m = &parsed.items[0];
        assert_eq!(m.home_key, "flamengo");
        assert_eq!(m.away_key, "gremio");
        assert_eq!((m.home_goals, m.away_goals), (5, 0));
        assert_eq!(m.season, 2019);
        assert_eq!(m.round.as_deref(), Some("30"));
    }

    #[test]
    fn rows_with_missing_goals_are_skipped() {
        let csv = "datetime,home_team,away_team,home_goal,away_goal,season,stage\n\
                   2013-02-12 20:15:00,Boca Juniors,Toluca,,2,2013,group stage\n";
        let parsed = parse_libertadores(csv).unwrap();
        assert_eq!(parsed.items.len(), 0);
        assert_eq!(parsed.skipped, 1);
    }

    #[test]
    fn historical_file_uses_brazilian_dates() {
        let csv = "ID,Data,Ano,Rodada,Equipe_mandante,Equipe_visitante,Gols_mandante,Gols_visitante,Mandante_UF,Visitante_UF,Vencedor,Arena,OBS\n\
                   2003.01.0001,29/03/2003,2003,1,Guarani,Vasco,4,2,SP,RJ,Mandante,Brinco de Ouro,\n";
        let parsed = parse_historical_brasileirao(csv).unwrap();
        let m = &parsed.items[0];
        assert_eq!(m.date, Date::new(2003, 3, 29).unwrap());
        assert_eq!(m.home_goals, 4);
    }

    #[test]
    fn missing_required_column_is_an_error() {
        let err = parse_cup("round,datetime\n1,2012-03-07\n").unwrap_err();
        assert!(err.0.contains("missing columns"), "{err}");
    }

    #[test]
    fn players_skip_rows_without_ratings() {
        let csv =
            "\u{feff},ID,Name,Age,Nationality,Overall,Potential,Club,Position,Jersey Number\n\
                   0,158023,L. Messi,31,Argentina,94,94,FC Barcelona,RF,10\n\
                   1,999,Nobody,20,Brazil,,,Flamengo,ST,9\n";
        let parsed = parse_players(csv).unwrap();
        assert_eq!(parsed.items.len(), 1);
        assert_eq!(parsed.items[0].name, "L. Messi");
        assert_eq!(parsed.items[0].jersey_number, Some(10));
    }

    fn one_match(date: &str, home: &str, away: &str, hg: &str, ag: &str) -> Match {
        make_match(
            Date::parse(date).unwrap(),
            BRASILEIRAO_A,
            None,
            None,
            home,
            away,
            hg,
            ag,
        )
        .unwrap()
    }

    #[test]
    fn same_fixture_in_two_sources_is_counted_once() {
        let mut index = FixtureIndex::default();
        let from_league = one_match("2019-11-13", "Flamengo-RJ", "Vasco da Gama", "4", "4");
        // BR-Football lists this fixture a day later, with the club written differently.
        let from_other = one_match("2019-11-14", "Flamengo", "Vasco Da Gama RJ", "4.0", "4.0");
        assert!(index.insert_if_new(&from_league));
        assert!(!index.insert_if_new(&from_other));
    }

    #[test]
    fn rematch_with_same_score_weeks_later_is_kept() {
        let mut index = FixtureIndex::default();
        let first = one_match("2019-03-01", "Flamengo", "Santos", "1", "0");
        let second = one_match("2019-08-01", "Flamengo", "Santos", "1", "0");
        assert!(index.insert_if_new(&first));
        assert!(index.insert_if_new(&second));
    }

    #[test]
    fn reversed_fixture_is_not_a_duplicate() {
        let mut index = FixtureIndex::default();
        let home_game = one_match("2019-05-01", "Flamengo", "Santos", "2", "1");
        let away_game = one_match("2019-05-01", "Santos", "Flamengo", "2", "1");
        assert!(index.insert_if_new(&home_game));
        assert!(index.insert_if_new(&away_game));
    }
}

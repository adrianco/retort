//! Loading the six Kaggle CSV files into an in-memory dataset.
//! Match files are unified into one `Match` shape; the FIFA file becomes `Player`s.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::csv::Table;
use crate::date::Date;
use crate::team::{fold, parse_team, TeamRef};

pub const BRASILEIRAO: &str = "Brasileirão Série A";
pub const COPA_DO_BRASIL: &str = "Copa do Brasil";
pub const LIBERTADORES: &str = "Copa Libertadores";

#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub date: Date,
    /// Canonical competition name (see `canonical_competition`).
    pub competition: String,
    pub season: i32,
    /// Round number or stage, possibly empty.
    pub round: String,
    pub home: TeamRef,
    pub away: TeamRef,
    /// `None` when the score is missing or unparseable.
    pub home_goals: Option<u32>,
    pub away_goals: Option<u32>,
    /// Source file the match came from.
    pub source: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    pub name: String,
    pub age: Option<u32>,
    pub nationality: String,
    pub overall: Option<u32>,
    pub potential: Option<u32>,
    pub club: String,
    pub position: String,
    pub value: String,
    pub wage: String,
}

#[derive(Debug, Default)]
pub struct Dataset {
    pub matches: Vec<Match>,
    pub players: Vec<Player>,
    /// Rows skipped because a required field (date, team) was unusable.
    pub skipped_rows: usize,
    /// Matches dropped because an identical (date, home, away) appeared in an earlier file.
    pub duplicate_matches: usize,
    /// (file name, matches loaded from it before de-duplication).
    pub sources: Vec<(&'static str, usize)>,
}

/// Map raw competition labels from any source onto canonical names.
pub fn canonical_competition(raw: &str) -> String {
    let f = fold(raw);
    if f.contains("libertadores") {
        LIBERTADORES.to_string()
    } else if f.contains("copa do brasil") {
        COPA_DO_BRASIL.to_string()
    } else if f.contains("serie b") || f.contains("serie c") {
        raw.trim().to_string()
    } else if f.contains("brasileir") || f.contains("serie a") {
        BRASILEIRAO.to_string()
    } else {
        raw.trim().to_string()
    }
}

fn parse_goals(raw: &str) -> Option<u32> {
    let v: f64 = raw.trim().parse().ok()?;
    if v.is_finite() && v >= 0.0 && v.fract() == 0.0 && v <= u32::MAX as f64 {
        Some(v as u32)
    } else {
        None
    }
}

fn parse_u32(raw: &str) -> Option<u32> {
    parse_goals(raw)
}

fn with_state(mut team: TeamRef, uf: &str) -> TeamRef {
    let uf = uf.trim();
    if team.state.is_none() && !uf.is_empty() {
        team.state = Some(uf.to_uppercase());
    }
    team
}

type MatchLoader = fn(&str) -> Result<MatchBatch, String>;

#[derive(Debug, Default)]
pub struct MatchBatch {
    pub matches: Vec<Match>,
    pub skipped: usize,
}

impl MatchBatch {
    fn push(&mut self, m: Option<Match>) {
        match m {
            Some(m) => self.matches.push(m),
            None => self.skipped += 1,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn make_match(
    source: &'static str,
    date_raw: &str,
    competition: String,
    season_raw: &str,
    round: &str,
    home: TeamRef,
    away: TeamRef,
    home_goals: &str,
    away_goals: &str,
) -> Option<Match> {
    let date = Date::parse(date_raw)?;
    let season = season_raw.trim().parse::<i32>().unwrap_or(date.year);
    Some(Match {
        date,
        competition,
        season,
        round: round.trim().to_string(),
        home,
        away,
        home_goals: parse_goals(home_goals),
        away_goals: parse_goals(away_goals),
        source,
    })
}

const BRASILEIRAO_MATCHES: &str = "Brasileirao_Matches.csv";
const BRAZIL_CUP: &str = "Brazilian_Cup_Matches.csv";
const LIBERTADORES_FILE: &str = "Libertadores_Matches.csv";
const BR_FOOTBALL: &str = "BR-Football-Dataset.csv";
const HISTORICAL: &str = "novo_campeonato_brasileiro.csv";
const FIFA: &str = "fifa_data.csv";

/// Brasileirão 2012+ (team names carry state suffixes).
pub fn load_brasileirao(text: &str) -> Result<MatchBatch, String> {
    let t = Table::parse(text)?;
    t.require(&["datetime", "home_team", "away_team", "home_goal", "away_goal", "season", "round"])?;
    let mut batch = MatchBatch::default();
    for row in &t.rows {
        let m = make_match(
            BRASILEIRAO_MATCHES,
            t.value(row, "datetime"),
            BRASILEIRAO.to_string(),
            t.value(row, "season"),
            t.value(row, "round"),
            parse_team(t.value(row, "home_team")),
            parse_team(t.value(row, "away_team")),
            t.value(row, "home_goal"),
            t.value(row, "away_goal"),
        );
        batch.push(m);
    }
    Ok(batch)
}

/// Historical Brasileirão 2003-2019 (DD/MM/YYYY dates, UF columns for states).
pub fn load_historical(text: &str) -> Result<MatchBatch, String> {
    let t = Table::parse(text)?;
    t.require(&["Data", "Ano", "Rodada", "Equipe_mandante", "Equipe_visitante", "Gols_mandante", "Gols_visitante"])?;
    let mut batch = MatchBatch::default();
    for row in &t.rows {
        let home = with_state(parse_team(t.value(row, "Equipe_mandante")), t.value(row, "Mandante_UF"));
        let away = with_state(parse_team(t.value(row, "Equipe_visitante")), t.value(row, "Visitante_UF"));
        let m = make_match(
            HISTORICAL,
            t.value(row, "Data"),
            BRASILEIRAO.to_string(),
            t.value(row, "Ano"),
            t.value(row, "Rodada"),
            home,
            away,
            t.value(row, "Gols_mandante"),
            t.value(row, "Gols_visitante"),
        );
        batch.push(m);
    }
    Ok(batch)
}

/// Copa do Brasil (round + season columns; team names may be long forms).
pub fn load_cup(text: &str) -> Result<MatchBatch, String> {
    let t = Table::parse(text)?;
    t.require(&["round", "datetime", "home_team", "away_team", "home_goal", "away_goal", "season"])?;
    let mut batch = MatchBatch::default();
    for row in &t.rows {
        let m = make_match(
            BRAZIL_CUP,
            t.value(row, "datetime"),
            COPA_DO_BRASIL.to_string(),
            t.value(row, "season"),
            t.value(row, "round"),
            parse_team(t.value(row, "home_team")),
            parse_team(t.value(row, "away_team")),
            t.value(row, "home_goal"),
            t.value(row, "away_goal"),
        );
        batch.push(m);
    }
    Ok(batch)
}

/// Copa Libertadores (stage used as the round).
pub fn load_libertadores(text: &str) -> Result<MatchBatch, String> {
    let t = Table::parse(text)?;
    t.require(&["datetime", "home_team", "away_team", "home_goal", "away_goal", "season", "stage"])?;
    let mut batch = MatchBatch::default();
    for row in &t.rows {
        let m = make_match(
            LIBERTADORES_FILE,
            t.value(row, "datetime"),
            LIBERTADORES.to_string(),
            t.value(row, "season"),
            t.value(row, "stage"),
            parse_team(t.value(row, "home_team")),
            parse_team(t.value(row, "away_team")),
            t.value(row, "home_goal"),
            t.value(row, "away_goal"),
        );
        batch.push(m);
    }
    Ok(batch)
}

/// Extended stats file; the tournament column provides the competition
/// (Serie A/B/C and Copa do Brasil).
pub fn load_br_football(text: &str) -> Result<MatchBatch, String> {
    let t = Table::parse(text)?;
    t.require(&["tournament", "home", "away", "home_goal", "away_goal", "date"])?;
    let mut batch = MatchBatch::default();
    for row in &t.rows {
        let m = make_match(
            BR_FOOTBALL,
            t.value(row, "date"),
            canonical_competition(t.value(row, "tournament")),
            "",
            "",
            parse_team(t.value(row, "home")),
            parse_team(t.value(row, "away")),
            t.value(row, "home_goal"),
            t.value(row, "away_goal"),
        );
        batch.push(m);
    }
    Ok(batch)
}

/// FIFA player ratings.
pub fn load_players(text: &str) -> Result<(Vec<Player>, usize), String> {
    let t = Table::parse(text)?;
    t.require(&["Name", "Nationality", "Overall", "Club", "Position"])?;
    let mut players = Vec::new();
    let mut skipped = 0;
    for row in &t.rows {
        let name = t.value(row, "Name");
        if name.is_empty() {
            skipped += 1;
            continue;
        }
        players.push(Player {
            name: name.to_string(),
            age: parse_u32(t.value(row, "Age")),
            nationality: t.value(row, "Nationality").to_string(),
            overall: parse_u32(t.value(row, "Overall")),
            potential: parse_u32(t.value(row, "Potential")),
            club: t.value(row, "Club").to_string(),
            position: t.value(row, "Position").to_string(),
            value: t.value(row, "Value").to_string(),
            wage: t.value(row, "Wage").to_string(),
        });
    }
    Ok((players, skipped))
}

impl Dataset {
    /// Load all six provided datasets from `dir`.
    pub fn load_from_dir(dir: &Path) -> Result<Dataset, String> {
        let read = |name: &str| -> Result<String, String> {
            let path = dir.join(name);
            let bytes = fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        };

        let mut ds = Dataset::default();
        // Sources overlap (e.g. 2012-2019 Brasileirão appears in two files, sometimes
        // with different date formats or timezone-shifted dates). Within one competition
        // and season a home/away pairing happens once, so that tuple identifies a match.
        let mut seen: HashSet<(String, i32, String, String)> = HashSet::new();

        // Order matters: earlier files win when the same match appears twice.
        let match_files: [(&'static str, MatchLoader); 5] = [
            (BRASILEIRAO_MATCHES, load_brasileirao),
            (HISTORICAL, load_historical),
            (BRAZIL_CUP, load_cup),
            (LIBERTADORES_FILE, load_libertadores),
            (BR_FOOTBALL, load_br_football),
        ];
        for (name, loader) in match_files {
            let text = read(name)?;
            let batch = loader(&text).map_err(|e| format!("{name}: {e}"))?;
            ds.skipped_rows += batch.skipped;
            ds.sources.push((name, batch.matches.len()));
            for m in batch.matches {
                let key = (m.competition.clone(), m.season, m.home.key.clone(), m.away.key.clone());
                if seen.insert(key) {
                    ds.matches.push(m);
                } else {
                    ds.duplicate_matches += 1;
                }
            }
        }

        let text = read(FIFA)?;
        let (players, skipped) = load_players(&text).map_err(|e| format!("{FIFA}: {e}"))?;
        ds.skipped_rows += skipped;
        ds.sources.push((FIFA, players.len()));
        ds.players = players;
        Ok(ds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalises_competitions() {
        assert_eq!(canonical_competition("Serie A"), BRASILEIRAO);
        assert_eq!(canonical_competition("Brasileirão"), BRASILEIRAO);
        assert_eq!(canonical_competition("Serie B"), "Serie B");
        assert_eq!(canonical_competition("Copa do Brasil"), COPA_DO_BRASIL);
        assert_eq!(canonical_competition("libertadores"), LIBERTADORES);
    }

    #[test]
    fn historical_loader_uses_uf_and_ddmmyyyy() {
        let csv = "ID,Data,Ano,Rodada,Equipe_mandante,Equipe_visitante,Gols_mandante,Gols_visitante,Mandante_UF,Visitante_UF,Vencedor,Arena,OBS\n\
                   2003.01.0001,29/03/2003,2003,1,Guarani,Vasco,4,2,SP,RJ,Mandante,Brinco,\n\
                   2003.01.0002,,2003,1,Guarani,Vasco,x,2,SP,RJ,Mandante,Brinco,\n";
        let batch = load_historical(csv).unwrap();
        assert_eq!(batch.matches.len(), 1);
        assert_eq!(batch.skipped, 1);
        let m = &batch.matches[0];
        assert_eq!(m.date.to_string(), "2003-03-29");
        assert_eq!(m.home.label(), "Guarani-SP");
        assert_eq!(m.home_goals, Some(4));
        assert_eq!(m.season, 2003);
    }

    #[test]
    fn players_loader_skips_nameless_rows() {
        let csv = "ID,Name,Age,Nationality,Overall,Potential,Club,Position\n\
                   1,Gabriel Barbosa,22,Brazil,80,85,Inter,ST\n\
                   2,,20,Brazil,70,75,Club,CM\n";
        let (players, skipped) = load_players(csv).unwrap();
        assert_eq!(skipped, 1);
        assert_eq!(players[0].overall, Some(80));
        assert_eq!(players[0].club, "Inter");
    }

    #[test]
    fn missing_column_is_reported() {
        let err = load_cup("round,datetime\n1,2012-01-01\n").unwrap_err();
        assert!(err.contains("missing required column"));
    }
}

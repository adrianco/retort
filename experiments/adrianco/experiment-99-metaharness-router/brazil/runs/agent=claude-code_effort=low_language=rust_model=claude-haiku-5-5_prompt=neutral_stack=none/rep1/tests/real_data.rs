//! Scenarios against the shipped datasets in `data/kaggle/`.
//!
//! Given the six provided CSV files are present...

mod common;

use std::time::{Duration, Instant};

use brazilian_soccer_mcp::data::Dataset;
use brazilian_soccer_mcp::query::{find_matches, league_stats, standings, MatchFilter, Scope};
use common::{real_data_dir, serie_a};

fn load_real() -> Dataset {
    Dataset::load_dir(&real_data_dir()).expect("data/kaggle must load")
}

#[test]
fn scenario_all_six_files_are_loadable() {
    let ds = load_real();
    let files: Vec<&str> = ds.reports.iter().map(|r| r.file).collect();
    assert_eq!(files.len(), 6, "{files:?}");
    for report in &ds.reports {
        assert!(report.rows > 0 && report.loaded > 0, "{report:?}");
    }
}

#[test]
fn scenario_2019_brasileirao_champion_matches_the_spec_example() {
    // "Who won the 2019 Brasileirão?" -> Flamengo with 90 points
    let ds = load_real();
    let table = standings(&ds, "Brasileirão Série A", 2019).unwrap();
    assert_eq!(table[0].name, "Flamengo");
    assert_eq!(table[0].record.points(), 90);
    assert_eq!(table[0].record.played, 38);
    // Every club in a 20-team season plays 38 matches: 380 fixtures, each counted once
    assert_eq!(table.len(), 20);
    let total_played: u32 = table.iter().map(|r| r.record.played).sum();
    assert_eq!(total_played, 760);
}

#[test]
fn scenario_2022_standings_have_twenty_clubs_and_no_double_counting() {
    let ds = load_real();
    let table = standings(&ds, "Brasileirão Série A", 2022).unwrap();
    assert_eq!(table.len(), 20);
    assert!(table.iter().all(|r| r.record.played == 38), "{table:?}");
}

#[test]
fn scenario_flamengo_fluminense_derby_history() {
    let ds = load_real();
    let found = find_matches(
        &ds,
        &MatchFilter {
            team: Some("Flamengo".into()),
            opponent: Some("Fluminense".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(found.len() >= 40, "found {}", found.len());
    assert!(found[0].date >= found[found.len() - 1].date, "newest first");
}

#[test]
fn scenario_league_average_goals_is_plausible() {
    let ds = load_real();
    let stats = league_stats(
        &ds,
        &Scope {
            competition: Some("brasileirao serie a".into()),
            ..Default::default()
        },
    )
    .unwrap();
    // Série A 2003–2023 (historical + league files, de-duplicated): about 8,700 fixtures.
    assert!(stats.matches > 8000, "{}", stats.matches);
    assert!((2.0..3.5).contains(&stats.avg_goals), "{}", stats.avg_goals);
}

#[test]
fn scenario_queries_respond_within_performance_targets() {
    let ds = load_real();
    let start = Instant::now();
    let _ = find_matches(
        &ds,
        &MatchFilter {
            team: Some("Corinthians".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "simple lookup took {:?}",
        start.elapsed()
    );

    let start = Instant::now();
    let _ = standings(&ds, "Brasileirão Série A", 2023).unwrap();
    let _ = league_stats(&ds, &serie_a(2023)).unwrap();
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "aggregate took {:?}",
        start.elapsed()
    );
}

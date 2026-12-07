//! Feature: Data loading
//! The six bundled Kaggle datasets are read, normalised and cross-checked.

mod common;

use brazilian_soccer_mcp::query_matches::MatchFilter;
use brazilian_soccer_mcp::{Database, parse_team};

#[test]
fn given_bundled_datasets_when_loaded_then_all_six_files_are_read() {
    let report = common::db().report();
    let names: Vec<&str> = report.files.iter().map(|f| f.file).collect();
    for expected in [
        "Brasileirao_Matches.csv",
        "Brazilian_Cup_Matches.csv",
        "Libertadores_Matches.csv",
        "BR-Football-Dataset.csv",
        "novo_campeonato_brasileiro.csv",
        "fifa_data.csv",
    ] {
        assert!(names.contains(&expected), "missing report for {expected}");
    }
    for file in &report.files {
        assert!(file.loaded > 0, "{} loaded no records", file.file);
    }
}

#[test]
fn given_overlapping_sources_when_loaded_then_shared_fixtures_are_counted_once() {
    let report = common::db().report();
    let duplicates: usize = report.files.iter().map(|f| f.duplicates).sum();
    assert!(
        duplicates > 0,
        "overlapping sources should produce duplicates"
    );

    // A Série A season has 20 clubs playing 38 games each: 380 matches.
    let season_2019 = common::db().find_matches(&MatchFilter {
        competition: Some("Brasileirão Série A".into()),
        season: Some(2019),
        ..MatchFilter::default()
    });
    assert_eq!(season_2019.len(), 380);
}

#[test]
fn given_brazilian_dates_when_loaded_then_dates_and_seasons_are_parsed() {
    let oldest = common::db()
        .matches()
        .iter()
        .filter(|m| m.competition == "Brasileirão Série A")
        .min_by_key(|m| m.date)
        .expect("Série A matches present");
    assert_eq!(oldest.date.to_string(), "2003-03-29");
    assert_eq!(oldest.season, 2003);
}

#[test]
fn given_state_suffixes_missing_from_one_source_when_loaded_then_dominant_state_is_applied() {
    let db = common::db();
    let flamengo = parse_team("Flamengo");
    let mut rio = 0usize;
    let mut total = 0usize;
    for m in db.matches() {
        for team in [&m.home, &m.away] {
            if team.base == flamengo.base {
                total += 1;
                assert!(
                    team.state.is_some(),
                    "stateless Flamengo record in {}",
                    m.source
                );
                if team.state.as_deref() == Some("RJ") {
                    rio += 1;
                }
            }
        }
    }
    assert!(total > 0);
    assert!(
        rio as f64 / total as f64 > 0.95,
        "Rio de Janeiro should dominate: {rio}/{total}"
    );
}

#[test]
fn given_team_name_variants_when_parsed_then_they_resolve_to_one_identity() {
    let variants = [
        "Red Bull Bragantino-SP",
        "Bragantino",
        "Red Bull Bragantino",
    ];
    let keys: Vec<String> = variants.iter().map(|v| parse_team(v).base).collect();
    assert!(keys.iter().all(|k| k == "bragantino"), "{keys:?}");
    assert_eq!(
        parse_team("Atletico Goianiense").key(),
        parse_team("Atletico-GO").key()
    );
}

#[test]
fn given_fifa_data_when_loaded_then_brazilian_players_are_present() {
    let brazilians = common::db()
        .players()
        .iter()
        .filter(|p| p.nationality == "Brazil")
        .count();
    assert_eq!(brazilians, 827);
}

#[test]
fn given_empty_directory_when_loaded_then_an_error_names_the_missing_file() {
    let dir = std::env::temp_dir().join(format!("bsmcp-empty-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let err = Database::load(&dir).err().expect("loading should fail");
    assert!(err.to_string().contains("Brasileirao_Matches.csv"), "{err}");
    std::fs::remove_dir_all(&dir).ok();
}

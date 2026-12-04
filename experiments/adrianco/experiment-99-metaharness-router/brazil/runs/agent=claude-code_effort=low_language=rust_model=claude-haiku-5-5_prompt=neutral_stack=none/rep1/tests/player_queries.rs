//! BDD-style scenarios for FIFA player queries.
//!
//! Given the FIFA player data is loaded (fixtures: 7 valid players, 1 without rating)...

mod common;

use brazilian_soccer_mcp::query::{club_summary, search_players, PlayerFilter};
use common::load_fixtures;

#[test]
fn scenario_find_brazilian_players_at_a_club() {
    // When I ask for Brazilian players at Flamengo
    let ds = load_fixtures();
    let filter = PlayerFilter {
        nationality: Some("Brazil".into()),
        club: Some("Flamengo".into()),
        ..Default::default()
    };
    let found = search_players(&ds, &filter, 10);
    // Then the higher-rated player is first
    let names: Vec<&str> = found.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, vec!["Gabriel Barbosa", "Pedro Lopez"]);
}

#[test]
fn scenario_search_by_name_is_accent_and_case_insensitive() {
    let ds = load_fixtures();
    let found = search_players(
        &ds,
        &PlayerFilter {
            name: Some("neymar".into()),
            ..Default::default()
        },
        10,
    );
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].overall, 92);
    let caio = search_players(
        &ds,
        &PlayerFilter {
            name: Some("sao paulo".into()),
            ..Default::default()
        },
        10,
    );
    assert!(caio.is_empty());
    let caio = search_players(
        &ds,
        &PlayerFilter {
            club: Some("são paulo".into()),
            ..Default::default()
        },
        10,
    );
    assert_eq!(caio.len(), 1);
    assert_eq!(caio[0].name, "Rodrigo Caio");
}

#[test]
fn scenario_top_rated_players_above_threshold() {
    let ds = load_fixtures();
    let found = search_players(
        &ds,
        &PlayerFilter {
            min_overall: Some(90),
            ..Default::default()
        },
        10,
    );
    let overalls: Vec<u32> = found.iter().map(|p| p.overall).collect();
    assert_eq!(overalls, vec![94, 93, 92]);
}

#[test]
fn scenario_position_filter_and_limit() {
    let ds = load_fixtures();
    let found = search_players(
        &ds,
        &PlayerFilter {
            position: Some("gk".into()),
            ..Default::default()
        },
        1,
    );
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "J. Oblak");
}

#[test]
fn scenario_players_without_ratings_are_not_loaded() {
    let ds = load_fixtures();
    assert!(search_players(
        &ds,
        &PlayerFilter {
            name: Some("no rating".into()),
            ..Default::default()
        },
        10
    )
    .is_empty());
}

#[test]
fn scenario_club_summary_for_brazilian_players() {
    let ds = load_fixtures();
    let rows = club_summary(&ds, Some("Brazil"), 10);
    // Flamengo has two Brazilian players (average (79+60)/2 = 69.5), the largest squad
    assert_eq!(rows[0].club, "Flamengo");
    assert_eq!(rows[0].players, 2);
    assert!((rows[0].avg_overall - 69.5).abs() < 1e-9);
}

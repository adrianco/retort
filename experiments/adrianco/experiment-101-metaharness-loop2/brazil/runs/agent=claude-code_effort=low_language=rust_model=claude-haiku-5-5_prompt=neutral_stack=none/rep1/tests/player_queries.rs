//! Feature: Player search over the FIFA player database.

mod common;

use brazilian_soccer_mcp::query_players::PlayerFilter;

#[test]
fn given_a_name_fragment_when_searching_then_matching_players_are_returned_by_rating() {
    let found = common::db().search_players(&PlayerFilter {
        name: Some("neymar".into()),
        limit: 5,
        ..PlayerFilter::default()
    });
    assert!(!found.is_empty());
    assert!(found.iter().any(|p| p.name == "Neymar Jr"));
    assert!(found.windows(2).all(|w| w[0].overall >= w[1].overall));
}

#[test]
fn given_a_nationality_when_searching_then_only_that_nationality_is_returned() {
    let found = common::db().search_players(&PlayerFilter {
        nationality: Some("Brazil".into()),
        ..PlayerFilter::default()
    });
    assert_eq!(found.len(), 827);
    assert!(found.iter().all(|p| p.nationality == "Brazil"));
}

#[test]
fn given_a_club_when_searching_then_players_at_that_club_are_returned() {
    let found = common::db().search_players(&PlayerFilter {
        nationality: Some("brazil".into()),
        club: Some("real madrid".into()),
        limit: 10,
        ..PlayerFilter::default()
    });
    assert!(found.iter().any(|p| p.name == "Casemiro"));
    assert!(found.iter().all(|p| p.club == "Real Madrid"));
}

#[test]
fn given_a_position_and_rating_floor_when_searching_then_both_constraints_hold() {
    let found = common::db().search_players(&PlayerFilter {
        position: Some("gk".into()),
        min_overall: Some(85),
        ..PlayerFilter::default()
    });
    assert!(!found.is_empty());
    assert!(found.iter().all(|p| p.position == "GK" && p.overall >= 85));
}

#[test]
fn given_a_limit_when_searching_then_no_more_than_limit_results_return() {
    let found = common::db().search_players(&PlayerFilter {
        limit: 3,
        ..PlayerFilter::default()
    });
    assert_eq!(found.len(), 3);
}

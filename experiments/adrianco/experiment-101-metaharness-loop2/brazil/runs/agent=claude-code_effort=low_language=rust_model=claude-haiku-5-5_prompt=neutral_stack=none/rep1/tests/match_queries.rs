//! Feature: Match, team, head-to-head, standings and statistics queries.

mod common;

use brazilian_soccer_mcp::query_matches::{MatchFilter, Venue};
use brazilian_soccer_mcp::{Database, parse_team};

fn series_a(season: i32) -> MatchFilter {
    MatchFilter {
        competition: Some("Brasileirão Série A".into()),
        season: Some(season),
        ..MatchFilter::default()
    }
}

#[test]
fn given_two_teams_when_searching_then_matches_involve_both_and_are_most_recent_first() {
    let db = common::db();
    let filter = MatchFilter {
        team: Some(parse_team("Flamengo")),
        opponent: Some(parse_team("Fluminense")),
        ..MatchFilter::default()
    };
    let found = db.find_matches(&filter);
    assert!(
        found.len() > 40,
        "expected a long derby history, got {}",
        found.len()
    );
    assert!(found.windows(2).all(|w| w[0].date >= w[1].date));
    for m in &found {
        let names = [m.home.base.as_str(), m.away.base.as_str()];
        assert!(names.contains(&"flamengo") && names.contains(&"fluminense"));
    }
}

#[test]
fn given_a_team_and_venue_when_searching_then_only_that_side_is_returned() {
    let db = common::db();
    let filter = MatchFilter {
        team: Some(parse_team("Palmeiras")),
        venue: Venue::Home,
        season: Some(2023),
        ..MatchFilter::default()
    };
    let found = db.find_matches(&filter);
    assert!(!found.is_empty());
    assert!(found.iter().all(|m| m.home.base == "palmeiras"));
}

#[test]
fn given_a_round_label_when_searching_then_libertadores_finals_are_found() {
    let found = common::db().find_matches(&MatchFilter {
        competition: Some("Libertadores".into()),
        round: Some("final".into()),
        ..MatchFilter::default()
    });
    // The source lists 15 finals, but the last is unplayed (score "-") and is skipped at load.
    assert_eq!(found.len(), 14);
    assert!(found.iter().all(|m| m.stage.as_deref() == Some("final")));
}

#[test]
fn given_a_date_range_when_searching_then_only_matches_inside_it_are_returned() {
    let from = brazilian_soccer_mcp::date::Date::parse("2023-01-01").unwrap();
    let to = brazilian_soccer_mcp::date::Date::parse("2023-03-31").unwrap();
    let found = common::db().find_matches(&MatchFilter {
        from: Some(from),
        to: Some(to),
        ..MatchFilter::default()
    });
    assert!(!found.is_empty());
    assert!(found.iter().all(|m| m.date >= from && m.date <= to));
}

#[test]
fn given_a_team_when_summarised_then_results_add_up() {
    let record = common::db().team_record(&parse_team("Palmeiras"), &series_a(2023));
    let t = record.total;
    // The 2023 Série A rows in the bundled data hold 37 Palmeiras games (one fixture is
    // absent from the source), so assert the dataset's coverage rather than a full season.
    assert!(
        (37..=38).contains(&t.played),
        "unexpected games: {}",
        t.played
    );
    assert_eq!(t.wins + t.draws + t.losses, t.played);
    assert_eq!(record.home.played + record.away.played, t.played);
    assert_eq!(record.home.goals_for + record.away.goals_for, t.goals_for);
    assert_eq!(
        record.home.goals_against + record.away.goals_against,
        t.goals_against
    );
}

#[test]
fn given_name_with_and_without_state_when_summarised_then_records_match() {
    let db = common::db();
    let with_state = db.team_record(&parse_team("Corinthians-SP"), &series_a(2022));
    let without = db.team_record(&parse_team("Corinthians"), &series_a(2022));
    assert_eq!(with_state.total, without.total);
}

#[test]
fn given_bare_brasileirao_when_filtering_then_series_b_and_c_are_excluded() {
    let db = common::db();
    let bare = db.find_matches(&MatchFilter {
        competition: Some("Brasileirão".into()),
        season: Some(2019),
        ..MatchFilter::default()
    });
    assert!(bare.iter().all(|m| m.competition == "Brasileirão Série A"));
    let serie_b = db.find_matches(&MatchFilter {
        competition: Some("Serie B".into()),
        season: Some(2019),
        ..MatchFilter::default()
    });
    assert!(!serie_b.is_empty());
    assert!(
        serie_b
            .iter()
            .all(|m| m.competition == "Brasileirão Série B")
    );
}

#[test]
fn given_two_teams_when_compared_head_to_head_then_both_perspectives_agree() {
    let db = common::db();
    let a = parse_team("Flamengo");
    let b = parse_team("Fluminense");
    let ab = db.head_to_head(&a, &b, &MatchFilter::default());
    let ba = db.head_to_head(&b, &a, &MatchFilter::default());
    assert_eq!(ab.matches.len(), ba.matches.len());
    assert_eq!(ab.team_a_tally.wins, ba.team_a_tally.losses);
    assert_eq!(ab.team_a_tally.losses, ba.team_a_tally.wins);
    assert_eq!(ab.team_a_tally.draws, ba.team_a_tally.draws);
    assert_eq!(ab.team_a_tally.played, ab.matches.len() as u32);
}

#[test]
fn given_the_2019_season_when_standings_calculated_then_flamengo_are_champions_on_90_points() {
    let table = common::db().standings("Brasileirão Série A", 2019);
    assert_eq!(table.len(), 20);
    assert_eq!(table[0].team.base, "flamengo");
    assert_eq!(table[0].tally.points(), 90);
    assert!(table.iter().all(|row| row.tally.played == 38));
    assert!(
        table
            .windows(2)
            .all(|w| w[0].tally.points() >= w[1].tally.points())
    );
}

#[test]
fn given_the_2022_season_when_standings_calculated_then_palmeiras_are_champions_on_81_points() {
    let table = common::db().standings("Brasileirão Série A", 2022);
    assert_eq!(table[0].team.base, "palmeiras");
    assert_eq!(table[0].tally.points(), 81);
}

#[test]
fn given_a_season_when_computing_league_stats_then_rates_are_consistent() {
    let stats = common::db().league_stats(&series_a(2019));
    assert_eq!(stats.matches, 380);
    assert!(
        (stats.avg_goals_per_match - 2.4).abs() < 0.5,
        "{}",
        stats.avg_goals_per_match
    );
    let total = stats.home_win_rate + stats.draw_rate + stats.away_win_rate;
    assert!((total - 1.0).abs() < 1e-9);
    assert!(
        stats.home_win_rate > stats.away_win_rate,
        "home advantage should show"
    );
}

#[test]
fn given_no_filter_when_listing_biggest_wins_then_margins_are_descending() {
    let wins = common::db().biggest_wins(&MatchFilter::default(), 10);
    assert_eq!(wins.len(), 10);
    assert!(wins.windows(2).all(|w| w[0].margin() >= w[1].margin()));
    assert!(wins.iter().all(|m| m.margin() > 0));
}

#[test]
fn given_an_unknown_team_when_searching_then_nothing_is_found() {
    let empty = Database::from_parts(Vec::new(), Vec::new());
    assert!(empty.find_matches(&MatchFilter::default()).is_empty());
    let found = common::db().find_matches(&MatchFilter {
        team: Some(parse_team("Nowhere FC")),
        ..MatchFilter::default()
    });
    assert!(found.is_empty());
}

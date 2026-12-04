//! BDD-style scenarios for match, team, head-to-head and statistics queries.
//!
//! Context: expectations are computed by hand from `tests/fixtures/`.
//! Given the match data is loaded (see `common::load_fixtures`)...

mod common;

use brazilian_soccer_mcp::data::BRASILEIRAO_A;
use brazilian_soccer_mcp::dates::Date;
use brazilian_soccer_mcp::query::{
    find_matches, head_to_head, league_stats, rank_teams, standings, team_record, MatchFilter,
    Metric, Scope, Venue,
};
use common::{load_fixtures, serie_a};

fn filter(team: Option<&str>, opponent: Option<&str>, venue: Venue, scope: Scope) -> MatchFilter {
    MatchFilter {
        team: team.map(str::to_string),
        opponent: opponent.map(str::to_string),
        venue,
        scope,
    }
}

#[test]
fn scenario_find_matches_between_two_teams() {
    // Given the match data is loaded
    let ds = load_fixtures();
    // When I search for matches between "Flamengo" and "Fluminense"
    let found = find_matches(
        &ds,
        &filter(
            Some("Flamengo"),
            Some("Fluminense"),
            Venue::Any,
            Scope::default(),
        ),
    )
    .unwrap();
    // Then I should receive both meetings, newest first
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].date, Date::new(2023, 9, 3).unwrap());
    assert_eq!(found[1].date, Date::new(2023, 5, 28).unwrap());
    // And each match should have date, scores, and competition
    assert_eq!((found[0].home_goals, found[0].away_goals), (2, 1));
    assert_eq!(found[0].competition, BRASILEIRAO_A);
}

#[test]
fn scenario_matches_for_a_team_in_a_season() {
    // Given the match data is loaded
    let ds = load_fixtures();
    // When I search for Palmeiras matches in 2023
    let found = find_matches(
        &ds,
        &filter(
            Some("Palmeiras-SP"),
            None,
            Venue::Any,
            Scope {
                season: Some(2023),
                ..Default::default()
            },
        ),
    )
    .unwrap();
    // Then I should receive the two 2023 fixtures
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|m| m.season == 2023));
}

#[test]
fn scenario_venue_restricts_side_of_team() {
    let ds = load_fixtures();
    // When I ask for Flamengo home matches (2019 opener, 2019 Libertadores final,
    // 2023 Fla-Flu, 2023 cup final)
    let home = find_matches(
        &ds,
        &filter(Some("Flamengo"), None, Venue::Home, Scope::default()),
    )
    .unwrap();
    assert_eq!(home.len(), 4);
    assert!(home.iter().all(|m| m.home_key == "flamengo"));
    // And away matches are the 2019 trip to Palmeiras and the 2023 trip to Fluminense
    let away = find_matches(
        &ds,
        &filter(Some("Flamengo"), None, Venue::Away, Scope::default()),
    )
    .unwrap();
    assert_eq!(away.len(), 2);
}

#[test]
fn scenario_copa_do_brasil_finals_by_competition_and_season() {
    let ds = load_fixtures();
    // When I search the Copa do Brasil in 2023 (accent-insensitive competition name)
    let scope = Scope {
        competition: Some("Copa do Brasil".into()),
        season: Some(2023),
        ..Default::default()
    };
    let found = find_matches(&ds, &filter(None, None, Venue::Any, scope)).unwrap();
    // Then I get the final, with its round label
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].round.as_deref(), Some("Final"));
    assert_eq!(found[0].home_key, "flamengo");
}

#[test]
fn scenario_date_range_is_inclusive() {
    let ds = load_fixtures();
    let scope = Scope {
        date_from: Date::parse("2023-01-01"),
        date_to: Date::parse("2023-06-10"),
        ..Default::default()
    };
    let found = find_matches(&ds, &filter(None, None, Venue::Any, scope)).unwrap();
    // 2023-04-01, 2023-05-28 and 2023-06-10 (inclusive end)
    assert_eq!(found.len(), 3);
}

#[test]
fn scenario_same_fixture_in_two_files_is_listed_once() {
    // Given Flamengo v Santos 2019 appears in the league file and in BR-Football
    // (dated one day later); the loader keeps a single copy
    let ds = load_fixtures();
    let found = find_matches(
        &ds,
        &filter(
            Some("Flamengo"),
            Some("Santos"),
            Venue::Any,
            Scope {
                season: Some(2019),
                ..Default::default()
            },
        ),
    )
    .unwrap();
    assert_eq!(found.len(), 1);
}

#[test]
fn scenario_historical_dates_and_ambiguous_names() {
    let ds = load_fixtures();
    // Brazilian DD/MM/YYYY dates parse; "Atlético-MG" keeps its state in its key
    let atletico = find_matches(
        &ds,
        &filter(Some("Atletico-MG"), None, Venue::Any, Scope::default()),
    )
    .unwrap();
    assert_eq!(atletico.len(), 1);
    assert_eq!(atletico[0].date, Date::new(2003, 3, 30).unwrap());
    assert_eq!(atletico[0].home_goals, atletico[0].away_goals);
}

#[test]
fn scenario_unknown_team_is_an_error() {
    let ds = load_fixtures();
    let err = find_matches(
        &ds,
        &filter(Some("Time Inexistente"), None, Venue::Any, Scope::default()),
    )
    .unwrap_err();
    assert!(err.0.contains("unknown team"));
}

#[test]
fn scenario_team_record_for_a_season() {
    // When I request statistics for "Flamengo" in 2023 (league only)
    let ds = load_fixtures();
    let rec = team_record(&ds, "Flamengo", &serie_a(2023), Venue::Any).unwrap();
    // Then I should receive wins, losses, draws, and goals
    assert_eq!(rec.record.played, 2);
    assert_eq!(
        (rec.record.wins, rec.record.draws, rec.record.losses),
        (1, 0, 1)
    );
    assert_eq!((rec.record.goals_for, rec.record.goals_against), (2, 2));
    assert_eq!(rec.record.win_rate(), 0.5);
}

#[test]
fn scenario_team_record_by_venue() {
    let ds = load_fixtures();
    let rec = team_record(&ds, "Flamengo", &serie_a(2023), Venue::Home).unwrap();
    assert_eq!(rec.record.played, 1);
    assert_eq!(rec.record.wins, 1);
}

#[test]
fn scenario_head_to_head_record() {
    // When I compare Flamengo and Fluminense head-to-head
    let ds = load_fixtures();
    let h = head_to_head(&ds, "Flamengo", "Fluminense", &Scope::default()).unwrap();
    // Then I see the win split, draws and goals from each side's perspective
    assert_eq!((h.a_wins, h.b_wins, h.draws), (1, 1, 0));
    assert_eq!((h.a_goals, h.b_goals), (2, 2));
    assert_eq!(h.matches.len(), 2);
    assert_eq!(h.matches[0].date, Date::new(2023, 9, 3).unwrap());
}

#[test]
fn scenario_standings_are_calculated_from_results() {
    // Given the 2019 Brasileirão results
    let ds = load_fixtures();
    // When I ask for the 2019 table
    let table = standings(&ds, BRASILEIRAO_A, 2019).unwrap();
    // Then Flamengo (two wins, 6 points) leads
    assert_eq!(table.len(), 3);
    assert_eq!(table[0].name, "Flamengo");
    assert_eq!(table[0].record.points(), 6);
    // And Palmeiras (goal difference -2) edges Santos (-3) on the tie-break
    assert_eq!(table[1].name, "Palmeiras");
    assert_eq!(table[1].record.goal_difference(), -2);
    assert_eq!(table[2].name, "Santos");
    assert_eq!(table[2].record.points(), 1);
}

#[test]
fn scenario_standings_for_empty_season_is_an_error() {
    let ds = load_fixtures();
    assert!(standings(&ds, BRASILEIRAO_A, 1990).is_err());
}

#[test]
fn scenario_league_statistics() {
    // When I request statistics for the Série A
    let ds = load_fixtures();
    let stats = league_stats(
        &ds,
        &Scope {
            competition: Some("brasileirao serie a".into()),
            ..Default::default()
        },
    )
    .unwrap();
    // Then the 10 unique Série A matches (Serie B row and duplicates excluded) total 27 goals
    assert_eq!(stats.matches, 10);
    assert_eq!(stats.total_goals, 27);
    assert!((stats.avg_goals - 2.70).abs() < 1e-9);
    // And home wins 6, draws 3, away win 1 out of 10
    assert!((stats.home_win_rate - 0.6).abs() < 1e-9);
    assert!((stats.draw_rate - 0.3).abs() < 1e-9);
    assert!((stats.away_win_rate - 0.1).abs() < 1e-9);
    // And the biggest win is the newest of the 3-goal margins
    assert_eq!(stats.biggest_wins[0].date, Date::new(2023, 4, 1).unwrap());
}

#[test]
fn scenario_rank_teams_by_home_win_rate() {
    let ds = load_fixtures();
    let rows = rank_teams(&ds, Metric::HomeWinRate, &serie_a(2023), 1, 10);
    // Flamengo and Fluminense both won their only 2023 home game; name breaks the tie
    assert_eq!(rows[0].name, "Flamengo");
    assert_eq!(rows[1].name, "Fluminense");
    assert!((rows[0].value - 1.0).abs() < 1e-9);
    // And a minimum sample size filters teams out
    assert!(rank_teams(&ds, Metric::HomeWinRate, &serie_a(2023), 2, 10)
        .iter()
        .all(|r| r.played >= 2));
}

#[test]
fn scenario_metric_parsing_rejects_unknown_names() {
    assert_eq!(Metric::parse("win_rate").unwrap(), Metric::WinRate);
    assert!(Metric::parse("vibes").is_err());
}

#[test]
fn scenario_every_source_is_loaded_into_the_dataset() {
    // All six files are loadable and queryable
    let ds = load_fixtures();
    assert_eq!(ds.reports.len(), 6);
    assert!(ds.reports.iter().all(|r| r.loaded > 0), "{:?}", ds.reports);
    // Brasileirão 8 + historical 2 + cup 2 + libertadores 2 + Série B 1 = 15 (duplicates removed)
    assert_eq!(ds.matches.len(), 15);
}

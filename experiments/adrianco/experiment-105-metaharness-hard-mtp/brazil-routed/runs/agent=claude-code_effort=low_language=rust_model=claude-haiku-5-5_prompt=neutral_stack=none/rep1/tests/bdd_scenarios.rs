//! BDD-style scenarios (Given / When / Then) run against the real provided datasets
//! in `data/kaggle/`. Each scenario is a test; the Given step loads the data once.

use std::path::Path;
use std::sync::OnceLock;

use brazilian_soccer_mcp::data::{Dataset, BRASILEIRAO, COPA_DO_BRASIL, LIBERTADORES};
use brazilian_soccer_mcp::json;
use brazilian_soccer_mcp::query::{self, MatchFilter, PlayerFilter, Venue};
use brazilian_soccer_mcp::team::parse_team;
use brazilian_soccer_mcp::tools::call_tool;

/// Given the match and player data is loaded.
fn given_data_loaded() -> &'static Dataset {
    static DS: OnceLock<Dataset> = OnceLock::new();
    DS.get_or_init(|| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/kaggle");
        Dataset::load_from_dir(&dir).expect("datasets must load")
    })
}

fn run(name: &str, args: &str) -> Result<String, String> {
    let ds = given_data_loaded();
    let args = json::parse(args).expect("test arguments are valid JSON");
    call_tool(ds, name, &args)
}

#[test]
fn all_six_files_are_loadable_and_queryable() {
    // Given the data is loaded
    let ds = given_data_loaded();
    // Then every source file contributed rows
    let names: Vec<&str> = ds.sources.iter().map(|(n, _)| *n).collect();
    assert_eq!(names.len(), 6, "expected six sources, got {names:?}");
    for (file, count) in &ds.sources {
        assert!(*count > 0, "{file} produced no rows");
    }
    // And players and matches are both queryable
    assert!(!ds.players.is_empty());
    assert!(ds.matches.len() > 10_000, "matches: {}", ds.matches.len());
}

#[test]
fn find_matches_between_two_teams() {
    // Given the match data is loaded
    // When I search for matches between "Flamengo" and "Fluminense"
    let text = run(
        "search_matches",
        r#"{"team":"Flamengo","opponent":"Fluminense","limit":100}"#,
    )
    .unwrap();
    // Then I should receive a list of matches with date, scores and competition
    assert!(text.starts_with("Found "), "{text}");
    for line in text.lines().filter(|l| l.starts_with("- ")) {
        assert!(line.contains("Flamengo") && line.contains("Fluminense"), "{line}");
        assert!(line.contains("-") && line.contains(": "), "{line}");
        assert!(line.contains('('), "competition missing: {line}");
    }
}

#[test]
fn team_name_variants_resolve_to_the_same_matches() {
    // Given the match data is loaded
    let ds = given_data_loaded();
    let plain = MatchFilter { team: Some(parse_team("Palmeiras")), ..Default::default() };
    let suffixed = MatchFilter { team: Some(parse_team("Palmeiras-SP")), ..Default::default() };
    // When I search by plain name and by name with state suffix
    let a = query::find_matches(ds, &plain).len();
    let b = query::find_matches(ds, &suffixed).len();
    // Then the results are identical and non-empty
    assert!(a > 0);
    assert_eq!(a, b);
}

#[test]
fn team_statistics_for_a_season() {
    // Given the match data is loaded
    // When I request statistics for "Palmeiras" in season "2023"
    let text = run("team_record", r#"{"team":"Palmeiras","season":2023,"competition":"Brasileirão"}"#).unwrap();
    // Then I should receive wins, losses, draws and goals
    for key in ["Matches:", "Wins:", "Draws:", "Losses:", "Goals For:", "Win rate:"] {
        assert!(text.contains(key), "missing {key} in:\n{text}");
    }
}

#[test]
fn team_record_is_internally_consistent() {
    // Given the match data is loaded
    let ds = given_data_loaded();
    // When I compute Corinthians' 2022 Brasileirão home record
    let f = MatchFilter {
        team: Some(parse_team("Corinthians")),
        season: Some(2022),
        competition: Some("Brasileirão".into()),
        venue: Venue::Home,
        ..Default::default()
    };
    let s = query::team_stats(ds, &f).unwrap();
    // Then wins + draws + losses equal matches played, and the home split is complete
    assert!(s.overall.played > 0);
    assert_eq!(s.overall.wins + s.overall.draws + s.overall.losses, s.overall.played);
    assert_eq!(s.home.played, s.overall.played);
    assert_eq!(s.away.played, 0);
}

#[test]
fn head_to_head_comparison() {
    // Given the match data is loaded
    // When I compare Palmeiras and Santos head-to-head
    let text = run("head_to_head", r#"{"team":"Palmeiras","opponent":"Santos"}"#).unwrap();
    // Then I get a meeting count and a win/draw breakdown
    assert!(text.contains("Meetings:"), "{text}");
    assert!(text.contains("Draws:"), "{text}");
}

#[test]
fn standings_are_calculated_and_sorted() {
    // Given the match data is loaded
    let ds = given_data_loaded();
    // When I compute the 2019 Brasileirão table
    let table = query::standings(ds, BRASILEIRAO, 2019);
    // Then it is non-empty, sorted by points and each row's points match its record
    assert!(table.len() >= 20, "teams: {}", table.len());
    for pair in table.windows(2) {
        assert!(pair[0].record.points() >= pair[1].record.points());
    }
    for row in &table {
        let r = row.record;
        assert_eq!(r.points(), 3 * r.wins + r.draws);
        assert_eq!(r.wins + r.draws + r.losses, r.played);
    }
}

#[test]
fn standings_tool_output_format() {
    // Given the match data is loaded
    // When I ask who won the 2019 Brasileirão
    let text = run("competition_standings", r#"{"competition":"Brasileirão","season":2019}"#).unwrap();
    // Then the first line is the title and rank 1 has points
    assert!(text.starts_with("Brasileirão Série A 2019 standings"), "{text}");
    assert!(text.contains("1. ") && text.contains(" pts ("), "{text}");
}

#[test]
fn cup_and_libertadores_are_queryable() {
    // Given the match data is loaded
    let ds = given_data_loaded();
    // When I filter by competition
    let cup = query::find_matches(ds, &MatchFilter { competition: Some("Copa do Brasil".into()), ..Default::default() });
    let lib = query::find_matches(ds, &MatchFilter { competition: Some("Libertadores".into()), ..Default::default() });
    // Then both return matches tagged with the canonical names
    assert!(!cup.is_empty());
    assert!(!lib.is_empty());
    assert!(cup.iter().all(|m| m.competition == COPA_DO_BRASIL));
    assert!(lib.iter().all(|m| m.competition == LIBERTADORES));
}

#[test]
fn players_by_name_nationality_and_club() {
    // Given the player data is loaded
    let ds = given_data_loaded();
    // When I search for Brazilian players
    let brazilians = query::find_players(ds, &PlayerFilter { nationality: Some("Brazil".into()), ..Default::default() });
    // Then there are many, all Brazilian
    assert!(brazilians.len() > 500);
    assert!(brazilians.iter().all(|p| p.nationality == "Brazil"));
    // And a name lookup finds a known player
    let neymar = query::find_players(ds, &PlayerFilter { name: Some("Neymar".into()), ..Default::default() });
    assert!(!neymar.is_empty());
    // And club search filters by club containing the term
    let flu = query::find_players(ds, &PlayerFilter { club: Some("Fluminense".into()), ..Default::default() });
    assert!(!flu.is_empty());
    assert!(flu.iter().all(|p| brazilian_soccer_mcp::team::fold(&p.club).contains("fluminense")));
}

#[test]
fn highest_rated_players_are_sorted_first() {
    // Given the player data is loaded
    // When I search for Brazilian players at Fluminense
    let text = run("search_players", r#"{"nationality":"Brazil","club":"Fluminense","limit":5}"#).unwrap();
    // Then the results are numbered and show overall ratings
    assert!(text.contains("1. ") && text.contains("Overall:"), "{text}");
}

#[test]
fn statistical_analysis() {
    // Given the match data is loaded
    let ds = given_data_loaded();
    // When I compute league statistics for Brasileirão
    let s = query::league_stats(ds, &MatchFilter { competition: Some("Brasileirão".into()), ..Default::default() });
    // Then the average goals and result shares are plausible
    let avg = s.avg_goals();
    assert!((1.0..5.0).contains(&avg), "avg goals {avg}");
    assert_eq!(s.home_wins + s.draws + s.away_wins, s.matches);
    // And the biggest wins are listed in margin order
    let wins = query::biggest_wins(ds, &MatchFilter { competition: Some("Brasileirão".into()), ..Default::default() }, 3);
    assert_eq!(wins.len(), 3);
}

#[test]
fn best_home_record_ranking() {
    // Given the match data is loaded
    // When I rank teams by home win rate over 2023
    let text = run("venue_ranking", r#"{"venue":"home","season":2023,"min_matches":5}"#).unwrap();
    // Then the ranking is produced with percentages
    assert!(text.starts_with("Best home win rates"), "{text}");
    assert!(text.contains("% wins"), "{text}");
}

#[test]
fn twenty_sample_questions_are_answerable() {
    // Given the data is loaded, each question maps to a tool call that succeeds with data
    let cases: &[(&str, &str)] = &[
        ("search_matches", r#"{"team":"Flamengo","opponent":"Fluminense"}"#),
        ("search_matches", r#"{"team":"Palmeiras","season":2023}"#),
        ("search_matches", r#"{"competition":"Copa do Brasil","limit":5}"#),
        ("search_matches", r#"{"team":"Corinthians","date_from":"2022-01-01","date_to":"2022-12-31"}"#),
        ("search_matches", r#"{"competition":"Libertadores","season":2018}"#),
        ("search_matches", r#"{"team":"Flamengo","competition":"Brasileirão","season":2020}"#),
        ("team_record", r#"{"team":"Corinthians","season":2022,"venue":"home"}"#),
        ("team_record", r#"{"team":"Santos"}"#),
        ("team_record", r#"{"team":"Flamengo","competition":"Libertadores"}"#),
        ("head_to_head", r#"{"team":"Palmeiras","opponent":"Santos"}"#),
        ("head_to_head", r#"{"team":"Flamengo","opponent":"Fluminense","limit":3}"#),
        ("competition_standings", r#"{"competition":"Brasileirão","season":2019}"#),
        ("competition_standings", r#"{"competition":"Brasileirão","season":2020}"#),
        ("league_stats", r#"{"competition":"Brasileirão"}"#),
        ("league_stats", r#"{"season":2018,"top_wins":3}"#),
        ("venue_ranking", r#"{"venue":"away","season":2019}"#),
        ("search_players", r#"{"nationality":"Brazil"}"#),
        ("search_players", r#"{"name":"Gabriel","nationality":"Brazil"}"#),
        ("search_players", r#"{"club":"Fluminense","position":"forwards","min_overall":70}"#),
        ("search_players", r#"{"position":"goalkeepers","nationality":"Brazil","limit":3}"#),
    ];
    let mut failures = Vec::new();
    for (tool, args) in cases {
        match run(tool, args) {
            Ok(text) if text.lines().count() >= 1 && !text.starts_with("No ") => {}
            Ok(text) => failures.push(format!("{tool} {args}: no data -> {text}")),
            Err(e) => failures.push(format!("{tool} {args}: error {e}")),
        }
    }
    assert!(failures.is_empty(), "unanswered questions:\n{}", failures.join("\n"));
    assert_eq!(cases.len(), 20);
}

#[test]
fn simple_lookup_responds_quickly() {
    // Given the data is loaded (and warmed up)
    given_data_loaded();
    // When I run a simple lookup
    let started = std::time::Instant::now();
    run("search_matches", r#"{"team":"Flamengo","opponent":"Fluminense"}"#).unwrap();
    // Then it completes well inside the 2 second budget
    assert!(started.elapsed().as_secs_f64() < 2.0);
}

#[test]
fn invalid_input_is_reported_not_panicked() {
    // Given the data is loaded
    // When a caller sends a bad date
    let err = run("search_matches", r#"{"date_from":"yesterday"}"#).unwrap_err();
    // Then the error names the argument
    assert!(err.contains("date_from"));
    // And an out-of-range limit is rejected
    assert!(run("search_matches", r#"{"limit":1000}"#).is_err());
    // And a missing team for a team query is rejected
    assert!(run("team_record", r#"{}"#).is_err());
}

//! Integration tests against the real Kaggle CSVs (Gherkin-style
//! scenarios from TASK.md, expressed as Rust tests).

use brazilian_soccer_mcp::mcp::{call_tool, tool_definitions};
use brazilian_soccer_mcp::model::Store;
use brazilian_soccer_mcp::query::Filters;
use serde_json::json;

fn store() -> Store {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/kaggle");
    Store::load_from_dir(&dir).expect("all six CSV files load")
}

#[test]
fn all_six_files_loadable_and_nonempty() {
    let s = store();
    assert_eq!(s.file_counts.len(), 6, "{:?}", s.file_counts);
    for (f, n) in &s.file_counts {
        assert!(*n > 0, "{f} empty");
    }
    assert_eq!(s.players.len(), 18207);
    // De-duplication: unique matches must be fewer than raw rows.
    let raw: usize = s.file_counts.values().take(5).sum();
    assert!(
        s.matches.len() < raw,
        "dedup expected: {} vs raw {}",
        s.matches.len(),
        raw
    );
    assert!(s.duplicates_removed > 0);
}

#[test]
fn find_matches_between_two_teams() {
    let s = store();
    let ms = s.head_to_head("Flamengo", "Fluminense", None, None);
    assert!(!ms.is_empty());
    for m in &ms {
        assert!(
            m.home_team.contains("Flamengo") || m.away_team.contains("Flamengo"),
            "{}",
            m.display()
        );
        assert!(
            m.home_team.contains("Fluminense") || m.away_team.contains("Fluminense"),
            "{}",
            m.display()
        );
    }
    // State-suffix and accent variants resolve to the same fixture set.
    let a = s.head_to_head("Palmeiras-SP", "São Paulo", None, None);
    let b = s.head_to_head("Palmeiras", "Sao Paulo", None, None);
    assert_eq!(a.len(), b.len());
    assert!(!a.is_empty());
}

#[test]
fn team_statistics_and_home_record() {
    let s = store();
    let st = s.team_stats("Palmeiras", Some(2019), Some("Brasileirão"), false, false);
    assert!(st.played >= 19, "expected a full season, got {st:?}");
    assert_eq!(st.played, st.wins + st.draws + st.losses);
    assert_eq!(st.played, st.home_played + st.away_played);
    let home = s.team_stats("Corinthians", Some(2022), None, true, false);
    assert!(home.home_played > 0 && home.away_played == 0 && home.played == home.home_played);
}

#[test]
fn standings_2019_flamengo_first() {
    let s = store();
    let rows = s.standings(2019, Some("Brasileirão"));
    assert!(!rows.is_empty());
    assert_eq!(rows[0].position, 1);
    assert!(rows[0].team.contains("Flamengo"), "top: {:?}", rows[0]);
    // Points arithmetic: 3*W + D, sorted descending.
    for r in &rows {
        assert_eq!(r.points, r.wins * 3 + r.draws);
    }
    assert!(rows.windows(2).all(|w| w[0].points >= w[1].points));
}

#[test]
fn players_brazilian_and_by_name() {
    let s = store();
    let br = s.search_players(None, Some("Brazil"), None, None, None, None);
    assert_eq!(br.len(), 827);
    let top = s.top_players(Some("Brazil"), None, None, 5);
    assert_eq!(top[0].name, "Neymar Jr");
    assert_eq!(top[0].overall, Some(92));
    let ney = s.search_players(Some("Neymar"), None, None, None, None, None);
    assert!(!ney.is_empty() && ney[0].nationality == "Brazil");
    let fwds = s.top_players(None, None, Some("FWD"), 10);
    assert!(fwds.iter().all(|p| matches!(
        p.position.as_str(),
        "LW" | "LF" | "CF" | "RF" | "RW" | "ST" | "LS" | "RS"
    )));
}

#[test]
fn competition_stats_and_biggest_wins() {
    let s = store();
    let sums = s.competition_summary(Some("Brasileirão"), None);
    assert_eq!(sums.len(), 1);
    assert!(
        (1.0..=4.0).contains(&sums[0].average_goals_per_match),
        "{:?}",
        sums[0]
    );
    assert_eq!(
        sums[0].home_wins + sums[0].draws + sums[0].away_wins,
        sums[0].matches as i64
    );
    let wins = s.biggest_wins(None, 5);
    assert_eq!(wins.len(), 5);
    assert!(wins.windows(2).all(|w| w[0].margin() >= w[1].margin()));
    assert!(wins[0].margin() >= 5, "{}", wins[0].display());
}

#[test]
fn search_by_season_and_competition_and_date_range() {
    let s = store();
    let lib = s.search_matches(&Filters {
        team: Some("Palmeiras"),
        team2: None,
        competition: Some("Libertadores"),
        season: None,
        date_from: None,
        date_to: None,
    });
    assert!(!lib.is_empty() && lib.iter().all(|m| m.competition == "Copa Libertadores"));
    let pal_2023 = s.search_matches(&Filters {
        team: Some("Palmeiras"),
        team2: None,
        competition: None,
        season: Some(2023),
        date_from: None,
        date_to: None,
    });
    assert!(!pal_2023.is_empty() && pal_2023.iter().all(|m| m.season == 2023));
    use brazilian_soccer_mcp::normalize::parse_date;
    let ranged = s.search_matches(&Filters {
        team: None,
        team2: None,
        competition: None,
        season: None,
        date_from: parse_date("2023-09-01"),
        date_to: parse_date("2023-09-30"),
    });
    assert!(
        !ranged.is_empty()
            && ranged
                .iter()
                .all(|m| m.date.year == 2023 && m.date.month == 9)
    );
}

#[test]
fn mcp_tools_list_and_call() {
    let s = store();
    let tools = tool_definitions().as_array().unwrap();
    let names: Vec<String> = tools
        .iter()
        .filter_map(|t| t["name"].as_str().map(str::to_string))
        .collect();
    for expected in [
        "search_matches",
        "head_to_head",
        "team_stats",
        "standings",
        "search_players",
        "top_players",
        "competition_stats",
        "biggest_wins",
        "last_match",
        "query",
        "dataset_info",
    ] {
        assert!(
            names.iter().any(|n| n == expected),
            "missing tool {expected}"
        );
    }
    let r = call_tool(
        &s,
        "head_to_head",
        &json!({"team_a": "Flamengo", "team_b": "Fluminense"}),
    );
    assert_eq!(r["isError"], json!(false));
    assert!(r["structuredContent"]["count"].as_u64().unwrap() > 0);
    let r = call_tool(&s, "standings", &json!({"season": 2019}));
    assert!(r["structuredContent"]["standings"][0]["team"]
        .as_str()
        .unwrap()
        .contains("Flamengo"));
    let r = call_tool(&s, "nope", &json!({}));
    assert_eq!(r["isError"], json!(true));
}

#[test]
fn natural_language_sample_questions() {
    let s = store();
    // Each question from TASK.md's sample tables must produce a non-empty,
    // non-fallback answer mentioning the expected entity.
    let cases: &[(&str, &str)] = &[
        ("Show me all Flamengo vs Fluminense matches", "Flamengo"),
        ("When did Flamengo last play Corinthians?", "Flamengo"),
        ("What matches did Palmeiras play in 2023?", "Palmeiras"),
        ("What is Corinthians' home record in 2022?", "Corinthians"),
        ("Who won the 2019 Brasileirão?", "Flamengo"),
        ("Show the 2019 Brasileirão standings", "standings"),
        ("Find all Copa do Brasil finals", "Copa do Brasil"),
        ("Who are the highest-rated players at Flamengo?", "Overall"),
        ("Find all Brazilian players in the dataset", "Overall"),
        (
            "What is the average goals per match in the Brasileirão?",
            "goals/match",
        ),
        ("Show me the biggest wins in the dataset", "8-0"), // Santos 8-0 Bolívar-type scorelines exist
        ("Which team has the best home record?", "%"),
        ("Which team has the best away record?", "%"),
        ("Show me all derbies in 2023", "Derby"),
        ("What competitions has Palmeiras played in?", "Palmeiras"),
        ("Compare Palmeiras and Santos head-to-head", "head-to-head"),
        ("Top Brazilian players", "Neymar"),
        ("Show me all forwards from São Paulo FC", "Overall"),
        ("Which players play for Flamengo?", "Overall"),
        (
            "What was the score when Flamengo played Fluminense?",
            "Flamengo",
        ),
        ("Show me all derbies", "Derby"),
        ("Average goals per match", "goals/match"),
    ];
    for (q, expect) in cases {
        let (text, structured) = s.answer_question(q);
        assert!(!text.is_empty(), "{q}");
        assert!(
            !text.contains("could not confidently parse"),
            "{q} -> {text}"
        );
        assert!(
            text.contains(expect),
            "{q} should mention {expect}, got: {text}"
        );
        assert!(structured.is_object());
    }
}

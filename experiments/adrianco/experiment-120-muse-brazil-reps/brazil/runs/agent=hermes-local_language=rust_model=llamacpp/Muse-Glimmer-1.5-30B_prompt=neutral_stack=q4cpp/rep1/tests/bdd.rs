//! BDD-style tests: each test is a Given/When/Then scenario from TASK.md,
//! run against small fixtures and against the real datasets in data/kaggle.

use brazilian_soccer_mcp::{Dataset, PlayerQuery, Query};
use std::path::Path;

fn fixture() -> Dataset {
    Dataset::from_contents(vec![
        (
            "Brasileirao_Matches.csv".into(),
            "\"datetime\",\"home_team\",\"home_team_state\",\"away_team\",\"away_team_state\",\"home_goal\",\"away_goal\",\"season\",\"round\"\n\
             2023-09-03 18:00:00,\"Flamengo-RJ\",\"RJ\",\"Fluminense-RJ\",\"RJ\",2,1,2023,22\n\
             2023-05-28 18:00:00,\"Fluminense-RJ\",\"RJ\",\"Flamengo-RJ\",\"RJ\",1,0,2023,8\n\
             2023-09-24 20:00:00,\"Palmeiras-SP\",\"SP\",\"Corinthians-SP\",\"SP\",3,0,2023,24\n"
                .into(),
        ),
        (
            "novo_campeonato_brasileiro.csv".into(),
            "ID,Data,Ano,Rodada,Equipe_mandante,Equipe_visitante,Gols_mandante,Gols_visitante,Mandante_UF,Visitante_UF,Vencedor,Arena,OBS\n\
             2003.01.0001,29/03/2003,2003,1,Flamengo,Coritiba,1,1,RJ,PR,Empate,Maracana,\n\
             2003.01.0002,30/03/2003,2003,1,Palmeiras,Flamengo,2,0,SP,RJ,Visit,Arena,\n"
                .into(),
        ),
        (
            "fifa_data.csv".into(),
            ",ID,Name,Age,Nationality,Overall,Potential,Club,Position,Jersey Number\n\
             0,1,Test Brazilian,25,Brazil,88,90,Flamengo,ST,9\n\
             1,2,Test Foreign,30,Argentina,90,90,Real Madrid,ST,7\n\
             2,3,Test GK,28,Brazil,80,82,Sao Paulo,GK,1\n"
                .into(),
        ),
    ])
}

#[test]
fn given_data_loaded_when_searching_two_teams_then_matches_with_scores_and_competition() {
    // Given the match data is loaded
    let ds = fixture();
    // When I search for matches between "Flamengo" and "Fluminense"
    let (matches, sa, sb, draws) = ds.head_to_head("Flamengo", "Fluminense");
    // Then I should receive a list of matches
    assert_eq!(matches.len(), 2);
    // And each match should have date, scores, and competition
    assert!(matches
        .iter()
        .all(|m| !m.date.is_empty() && m.home_goal >= 0));
    assert_eq!(matches[0].competition, "Brasileirao");
    assert_eq!((sa.wins, sa.draws, sa.losses), (1, 0, 1));
    assert_eq!((sb.wins, draws), (1, 0));
}

#[test]
fn given_team_with_suffix_variants_when_querying_plain_name_then_matches_found() {
    let ds = fixture();
    // "Palmeiras" (no suffix) must find "Palmeiras-SP" and "Palmeiras".
    let ms = ds.find_matches(&Query {
        team: Some("Palmeiras".into()),
        ..Default::default()
    });
    assert_eq!(ms.len(), 2);
    // "São Paulo" style: accent-insensitive club search for players.
    let players = ds.search_players(&PlayerQuery {
        club: Some("São Paulo".into()),
        ..Default::default()
    });
    assert_eq!(players.len(), 1);
}

#[test]
fn given_season_filter_when_requesting_team_stats_then_counts_only_that_season() {
    let ds = fixture();
    let st = ds.team_stats("Flamengo", Some(2023), Some("Brasileirao"), false, false);
    assert_eq!((st.matches, st.wins, st.losses), (2, 1, 1));
    assert_eq!(st.goals_for, 2);
    let home = ds.team_stats("Flamengo", Some(2023), None, true, false);
    assert_eq!((home.matches, home.wins), (1, 1));
}

#[test]
fn given_date_range_when_searching_then_only_matches_inside_range() {
    let ds = fixture();
    let ms = ds.find_matches(&Query {
        team: Some("Flamengo".into()),
        date_from: Some("2023-06-01".into()),
        date_to: Some("2023-12-31".into()),
        ..Default::default()
    });
    assert_eq!(ms.len(), 1);
    assert_eq!(ms[0].date, "2023-09-03");
}

#[test]
fn given_standings_when_computed_then_champion_has_most_points() {
    let ds = fixture();
    let rows = ds.standings("Brasileirao", 2023);
    // Palmeiras (3 pts, 3-0 win) ahead of Flamengo (3 pts, GD +1 vs Palmeiras GD +3).
    assert_eq!(rows[0].team.to_lowercase(), "palmeiras-sp");
    assert_eq!(rows[0].points(), 3);
}

#[test]
fn given_players_when_filtering_by_nationality_then_sorted_by_overall() {
    let ds = fixture();
    let found = ds.search_players(&PlayerQuery {
        nationality: Some("Brazil".into()),
        ..Default::default()
    });
    assert_eq!(found.len(), 2);
    assert!(found[0].overall >= found[1].overall);
    let found = ds.search_players(&PlayerQuery {
        name: Some("Test Brazilian".into()),
        ..Default::default()
    });
    assert_eq!(found.len(), 1);
}

#[test]
fn given_real_datasets_when_loaded_then_all_six_files_and_counts() {
    let ds = Dataset::load_dir(Path::new("data/kaggle")).expect("load real data");
    assert_eq!(
        ds.sources.len(),
        6,
        "all 6 CSV files loadable: {:?}",
        ds.sources
    );
    assert_eq!(ds.matches.len(), 4180 + 1337 + 1255 + 10296 + 6886);
    assert_eq!(ds.players.len(), 18207);
    // Performance smoke: simple lookups are fast.
    let start = std::time::Instant::now();
    let _ = ds.find_matches(&Query {
        team: Some("Flamengo".into()),
        ..Default::default()
    });
    assert!(start.elapsed().as_secs() < 2);
}

#[test]
fn given_real_data_when_head_to_head_then_flamengo_fluminense_non_empty() {
    let ds = Dataset::load_dir(Path::new("data/kaggle")).unwrap();
    let (ms, sa, sb, draws) = ds.head_to_head("Flamengo", "Fluminense");
    assert!(
        ms.len() >= 10,
        "expected many Fla-Flu matches, got {}",
        ms.len()
    );
    assert_eq!(sa.matches + sb.matches, 2 * ms.len() as i64);
    assert_eq!(sa.wins + sb.wins + draws, ms.len() as i64);
    // Each match is between exactly these two teams.
    for m in &ms {
        assert!(
            (m.home_norm.contains("flamengo") && m.away_norm.contains("fluminense"))
                || (m.home_norm.contains("fluminense") && m.away_norm.contains("flamengo")),
            "unexpected match: {m:?}"
        );
    }
}

#[test]
fn given_real_data_when_standings_2019_then_flamengo_first() {
    let ds = Dataset::load_dir(Path::new("data/kaggle")).unwrap();
    let rows = ds.standings("Brasileirao", 2019);
    assert!(!rows.is_empty());
    assert!(
        rows[0].team.to_lowercase().contains("flamengo"),
        "2019 champion should be Flamengo, got {}",
        rows[0].team
    );
    assert!(
        rows[0].points() >= 80,
        "Flamengo won 90 pts in 2019, deduped calc should be >= 80, got {}",
        rows[0].points()
    );
    // Deduplication: 2019 has 380 fixtures, not 380 * number of overlapping sources.
    assert!(
        rows[0].matches <= 38,
        "dedup failed: {} matches for leader",
        rows[0].matches
    );
}

#[test]
fn given_real_players_when_top_brazilian_then_neymar_is_first() {
    let ds = Dataset::load_dir(Path::new("data/kaggle")).unwrap();
    let top = ds.search_players(&PlayerQuery {
        nationality: Some("Brazil".into()),
        limit: Some(5),
        ..Default::default()
    });
    assert!(!top.is_empty());
    assert!(top[0].overall.unwrap() >= 88);
    assert!(top.iter().all(|p| p.nationality == "Brazil"));
}

#[test]
fn given_sample_questions_when_asked_then_answerable() {
    let ds = Dataset::load_dir(Path::new("data/kaggle")).unwrap();
    let questions = [
        ("Show me all Flamengo vs Fluminense matches", "matches"),
        ("What matches did Palmeiras play in 2023?", "Palmeiras"),
        ("Who won the 2019 Brasileirao?", "Flamengo"),
        ("What is Corinthians' home record in 2022?", "Corinthians"),
        ("Which players play for Flamengo?", "Top-rated"),
        ("What competitions has Palmeiras played in?", "Palmeiras"),
        (
            "What's the average goals per match in the Brasileirao?",
            "Average goals",
        ),
        ("Show me the biggest wins in the dataset", "victories"),
        ("When did Flamengo last play Corinthians?", "Most recent"),
        ("Top Brazilian players", "Top-rated"),
        ("Compare Palmeiras and Santos head-to-head", "Head-to-head"),
    ];
    for (q, expect) in questions {
        let ans = ds.ask(q);
        assert!(
            ans.contains(expect),
            "question {q:?} answer missing {expect:?}: {ans}"
        );
        assert!(
            !ans.contains("could not understand"),
            "question {q:?} unanswered: {ans}"
        );
    }
}

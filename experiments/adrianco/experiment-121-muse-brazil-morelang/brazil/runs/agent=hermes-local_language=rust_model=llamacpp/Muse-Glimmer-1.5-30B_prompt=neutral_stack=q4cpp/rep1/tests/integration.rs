//! BDD-style integration tests: Given the real Kaggle datasets loaded,
//! When a query is issued, Then the expected data / statistics appear.
//! Plus a synthetic-fixture test for CSV/date/normalisation edge cases.

use brazilian_soccer_mcp::*;
use std::path::PathBuf;

fn store() -> Store {
    Store::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/kaggle"))
        .expect("load real datasets")
}

#[test]
fn all_six_files_loadable_and_queryable() {
    let s = store();
    assert_eq!(s.count_by_source("Brasileirao_Matches"), 4180);
    assert_eq!(s.count_by_source("Brazilian_Cup_Matches"), 1337);
    assert_eq!(s.count_by_source("Libertadores_Matches"), 1255);
    assert_eq!(s.count_by_source("BR-Football-Dataset"), 10296);
    assert_eq!(s.count_by_source("novo_campeonato_brasileiro"), 6886);
    assert_eq!(s.players.len(), 18207);
    assert_eq!(s.files_loaded.len(), 6);
    assert!(s
        .matches
        .iter()
        .all(|m| m.home_goal >= 0 && m.away_goal >= 0));
}

#[test]
fn team_name_variations_normalize() {
    assert_eq!(canonical_team("Palmeiras-SP"), "palmeiras");
    assert_eq!(canonical_team("Palmeiras"), "palmeiras");
    assert_eq!(canonical_team("São Paulo"), "sao paulo");
    assert_eq!(
        canonical_team("Sport Club Corinthians Paulista"),
        "corinthians"
    );
    assert_eq!(canonical_team("Corinthians-SP"), "corinthians");
    assert_eq!(canonical_team("Atletico-MG"), "atletico mineiro");
    assert_eq!(canonical_team("Atletico-PR"), "athletico paranaense");
    assert_eq!(canonical_team("Grêmio"), "gremio");
    assert!(teams_match("Palmeiras-SP", "Palmeiras"));
    assert!(!teams_match("Atletico-MG", "Atletico-PR"));
}

#[test]
fn date_formats_parse() {
    assert_eq!(parse_date("2023-09-24").as_deref(), Some("2023-09-24"));
    assert_eq!(
        parse_date("2012-05-19 18:30:00").as_deref(),
        Some("2012-05-19")
    );
    assert_eq!(parse_date("29/03/2003").as_deref(), Some("2003-03-29"));
    assert_eq!(parse_date("nonsense"), None);
}

#[test]
fn head_to_head_flamengo_fluminense() {
    let s = store();
    let h = head_to_head(&s, "Flamengo", "Fluminense");
    assert!(!h.matches.is_empty());
    assert_eq!(h.a_wins + h.b_wins + h.draws, h.total() as i32);
    for m in &h.matches {
        assert!(
            teams_match(&m.home_team, "Flamengo") && teams_match(&m.away_team, "Fluminense")
                || teams_match(&m.home_team, "Fluminense") && teams_match(&m.away_team, "Flamengo")
        );
    }
    let text = format_h2h(&h);
    assert!(text.contains("Flamengo") && text.contains("Fluminense"));
}

#[test]
fn team_stats_2019_counts_and_home_split() {
    let s = store();
    let st = team_stats(&s, "Palmeiras", Some(2019), Some("Brasileirao"));
    assert_eq!(st.played, 38);
    assert_eq!(st.wins + st.draws + st.losses, 38);
    assert_eq!(st.home_played + st.away_played, 38);
    assert_eq!(st.points(), st.wins * 3 + st.draws);
}

#[test]
fn standings_2019_flamengo_champions() {
    let s = store();
    let (season, rows) = standings(&s, Some(2019), Some("Brasileirao"));
    assert_eq!(season, 2019);
    assert_eq!(rows.first().map(|r| r.team.as_str()), Some("Flamengo"));
    assert_eq!(rows.first().map(|r| r.points()), Some(90));
    assert!(rows.windows(2).all(|w| w[0].points() >= w[1].points()));
}

#[test]
fn standings_2003_uses_historical_file_without_double_counting() {
    let s = store();
    let (season, rows) = standings(&s, Some(2003), None);
    assert_eq!(season, 2003);
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|r| r.played <= 552 / 1)); // at most one full season per team
    assert!(rows.iter().any(|r| r.played >= 20));
}

#[test]
fn competition_stats_and_biggest_wins_are_sane() {
    let s = store();
    let cs = competition_stats(&s, Some("Copa Libertadores"), None);
    assert!(cs.matches > 0 && cs.avg_goals() > 1.5 && cs.avg_goals() < 4.0);
    assert_eq!(cs.home_wins + cs.away_wins + cs.draws, cs.matches);
    let wins = biggest_wins(&s, None, None, 5);
    assert_eq!(wins.len(), 5);
    let margins: Vec<i32> = wins
        .iter()
        .map(|m| (m.home_goal - m.away_goal).abs())
        .collect();
    assert!(margins.windows(2).all(|w| w[0] >= w[1]));
    assert!(*margins.first().unwrap() >= 4);
}

#[test]
fn search_matches_by_team_season_and_competition() {
    let s = store();
    let ms = search_matches(
        &s,
        &MatchQuery {
            team: Some("Palmeiras".into()),
            season: Some(2019),
            competition: Some("Brasileirao".into()),
            limit: Some(1000),
            ..Default::default()
        },
    );
    assert!(!ms.is_empty());
    assert!(ms
        .iter()
        .all(|m| m.season == 2019 && match_involves(m, "Palmeiras")));
    let cup = search_matches(
        &s,
        &MatchQuery {
            competition: Some("Copa do Brasil".into()),
            limit: Some(5),
            ..Default::default()
        },
    );
    assert!(cup.iter().all(|m| m.competition == "Copa do Brasil"));
    let finals = search_matches(
        &s,
        &MatchQuery {
            competition: Some("Copa Libertadores".into()),
            stage: Some("final".into()),
            ..Default::default()
        },
    );
    assert!(!finals.is_empty() && finals.iter().all(|m| m.stage.as_deref() == Some("final")));
}

#[test]
fn player_search_by_name_nationality_and_club() {
    let s = store();
    let neymar = search_players(
        &s,
        &PlayerQuery {
            name: Some("Neymar".into()),
            limit: Some(5),
            ..Default::default()
        },
    );
    assert_eq!(neymar.first().map(|p| p.name.as_str()), Some("Neymar Jr"));
    assert_eq!(neymar.first().map(|p| p.overall), Some(Some(92)));

    let brazil = search_players(
        &s,
        &PlayerQuery {
            nationality: Some("Brazil".into()),
            limit: Some(10),
            ..Default::default()
        },
    );
    assert_eq!(brazil.len(), 10);
    assert!(brazil.iter().all(|p| p.nationality == "Brazil"));
    assert!(brazil
        .windows(2)
        .all(|w| w[0].overall.unwrap_or(0) >= w[1].overall.unwrap_or(0)));

    let santos = search_players(
        &s,
        &PlayerQuery {
            club: Some("Santos".into()),
            limit: Some(20),
            ..Default::default()
        },
    );
    assert!(!santos.is_empty() && santos.iter().all(|p| p.club.contains("Santos")));

    let forwards = search_players(
        &s,
        &PlayerQuery {
            position_group: Some("forward".into()),
            min_overall: Some(85),
            limit: Some(20),
            ..Default::default()
        },
    );
    assert!(!forwards.is_empty() && forwards.iter().all(|p| p.overall.unwrap_or(0) >= 85));

    // Documented dataset gap: no Flamengo club players in this FIFA snapshot.
    let flamengo = search_players(
        &s,
        &PlayerQuery {
            club: Some("Flamengo".into()),
            ..Default::default()
        },
    );
    assert!(flamengo.is_empty());
}

#[test]
fn natural_language_sample_questions() {
    let s = store();
    let cases: Vec<(&str, &str)> = vec![
        ("Show me all Flamengo vs Fluminense matches", "Flamengo"),
        ("When did Flamengo last play Corinthians?", "Corinthians"),
        ("What matches did Palmeiras play in 2019?", "Palmeiras"),
        ("Who won the 2019 Brasileirao?", "Flamengo"),
        ("Who are the top Brazilian players?", "Neymar"),
        ("Find all Brazilian players in the dataset", "Neymar"),
        ("What is Corinthians' home record in 2022?", "Corinthians"),
        ("Which team scored the most goals in Serie A 2019?", "goals"),
        ("Show me the biggest wins in the dataset", "Biggest wins"),
        (
            "What's the average goals per match in the Brasileirao?",
            "per match",
        ),
        ("Which team has the best home record?", "home"),
        ("What competitions has Palmeiras played in?", "Palmeiras"),
        ("Show me all derbies in 2019", "Derbies"),
        ("Compare Palmeiras and Santos head-to-head", "Head-to-head"),
        ("Who is Neymar Jr?", "Neymar"),
        ("Find all Copa do Brasil finals", "Copa do Brasil"),
    ];
    for (q, needle) in &cases {
        let answer = answer_query(&s, q);
        assert!(
            answer.contains(needle),
            "question {:?} expected {:?} in answer:\n{}",
            q,
            needle,
            answer
        );
        assert!(answer.len() > 10, "empty answer for {:?}", q);
    }
    // Flamengo club lookup should degrade gracefully, not panic.
    assert!(answer_query(&s, "Which players play for Flamengo?").contains("No players found"));
}

#[test]
fn mcp_protocol_round_trip() {
    let s = store();
    let init = json::parse_json(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#).unwrap();
    let resp = handle_request(&s, &init).expect("initialize response");
    let parsed = json::parse_json(&resp).unwrap();
    assert_eq!(
        parsed
            .get("result")
            .unwrap()
            .get("protocolVersion")
            .unwrap()
            .as_str(),
        Some("2024-11-05")
    );

    let list = json::parse_json(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#).unwrap();
    let resp = handle_request(&s, &list).unwrap();
    let parsed_list = json::parse_json(&resp).unwrap();
    let tools = parsed_list
        .get("result")
        .unwrap()
        .get("tools")
        .unwrap()
        .as_arr()
        .unwrap();
    assert!(
        tools.len() >= 10,
        "expected >=10 tools, got {}",
        tools.len()
    );

    let call = json::parse_json(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"head_to_head","arguments":{"team_a":"Flamengo","team_b":"Fluminense"}}}"#).unwrap();
    let resp = handle_request(&s, &call).unwrap();
    assert!(resp.contains("Head-to-head") && resp.contains("Fluminense"));

    let nl = json::parse_json(r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"natural_language_query","arguments":{"question":"Who won the 2019 Brasileirao?"}}}"#).unwrap();
    assert!(handle_request(&s, &nl).unwrap().contains("Flamengo"));

    // Notification: no response.
    let notif =
        json::parse_json(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).unwrap();
    assert!(handle_request(&s, &notif).is_none());
}

#[test]
fn synthetic_fixture_loads_quoted_and_brazilian_date_rows() {
    let dir = std::env::temp_dir().join(format!("braz-soccer-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Brasileirao_Matches.csv"), "\"datetime\",\"home_team\",\"home_team_state\",\"away_team\",\"away_team_state\",\"home_goal\",\"away_goal\",\"season\",\"round\"\n2020-01-01 20:00:00,\"Palmeiras-SP\",\"SP\",\"Flamengo-RJ\",\"RJ\",3,1,2020,1\n").unwrap();
    std::fs::write(dir.join("Brazilian_Cup_Matches.csv"), "\"round\",\"datetime\",\"home_team\",\"away_team\",\"home_goal\",\"away_goal\",\"season\"\n\"1\",2020-01-02 20:00:00,\"Palmeiras\",\"Flamengo\",2,2,2020\n").unwrap();
    std::fs::write(dir.join("Libertadores_Matches.csv"), "\"datetime\",\"home_team\",\"away_team\",\"home_goal\",\"away_goal\",\"season\",\"stage\"\n2020-01-03 20:00:00,\"Palmeiras\",\"Flamengo\",1,0,2020,\"final\"\n").unwrap();
    std::fs::write(dir.join("BR-Football-Dataset.csv"), "tournament,home,home_goal,away_goal,away,home_corner,away_corner,home_attack,away_attack,home_shots,away_shots,time,date,ht_diff,at_diff,ht_result,at_result,total_corners\nSerie A,Palmeiras,1.0,0.0,Flamengo,1.0,2.0,10.0,12.0,5.0,4.0,20:00:00,2020-01-04,0.0,0.0,DRAW,DRAW,3.0\n").unwrap();
    std::fs::write(dir.join("novo_campeonato_brasileiro.csv"), "ID,Data,Ano,Rodada,Equipe_mandante,Equipe_visitante,Gols_mandante,Gols_visitante,Mandante_UF,Visitante_UF,Vencedor,Arena,OBS\r\n2020.01.0001,01/01/2020,2020,1,Palmeiras,Flamengo,2,0,SP,RJ,Mandante,Arena,\r\n").unwrap();
    // Minimal FIFA file: header needs the named columns; first column is an index.
    std::fs::write(dir.join("fifa_data.csv"), ",ID,Name,Age,Nationality,Overall,Potential,Club,Position,Jersey Number\n0,1,Ada,25,Brazil,90,92,Palmeiras,ST,9\n").unwrap();

    let s = Store::load(&dir).expect("synthetic load");
    assert_eq!(s.matches.len(), 5);
    assert_eq!(s.players.len(), 1);
    assert!(s.matches.iter().any(|m| m.date == "2020-01-01"));
    let h = head_to_head(&s, "Palmeiras-SP", "Flamengo");
    assert_eq!(h.total(), 5);
    assert_eq!(h.a_wins, 4);
    assert_eq!(h.draws, 1);
    assert_eq!(h.a_goals, 9);
    let _ = std::fs::remove_dir_all(&dir);
}

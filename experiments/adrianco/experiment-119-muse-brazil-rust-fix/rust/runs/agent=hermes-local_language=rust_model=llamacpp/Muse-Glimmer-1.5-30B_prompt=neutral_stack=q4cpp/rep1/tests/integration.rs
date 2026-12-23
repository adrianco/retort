use brazilian_soccer_mcp::Store;
use std::io::Write;
use std::path::PathBuf;

fn fixture_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("br-soccer-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Brasileirao_Matches.csv"), concat!(
        "\"datetime\",\"home_team\",\"home_team_state\",\"away_team\",\"away_team_state\",\"home_goal\",\"away_goal\",\"season\",\"round\"\n",
        "2023-01-10 18:30:00,\"Flamengo-RJ\",\"RJ\",\"Palmeiras-SP\",\"SP\",2,1,2023,1\n",
        "2023-01-20 18:30:00,\"Palmeiras-SP\",\"SP\",\"Flamengo-RJ\",\"RJ\",0,0,2023,2\n",
        "2023-01-25 18:30:00,\"Flamengo-RJ\",\"RJ\",\"Santos-SP\",\"SP\",3,1,2023,3\n",
    )).unwrap();
    std::fs::write(dir.join("novo_campeonato_brasileiro.csv"), concat!(
        "ID,Data,Ano,Rodada,Equipe_mandante,Equipe_visitante,Gols_mandante,Gols_visitante,Mandante_UF,Visitante_UF,Vencedor,Arena,OBS\r\n",
        "2003.01.0001,29/03/2003,2003,1,Flamengo,Palmeiras,4,2,RJ,SP,Mandante,Maracana,\r\n",
    )).unwrap();
    std::fs::write(dir.join("BR-Football-Dataset.csv"), concat!(
        "tournament,home,home_goal,away_goal,away,home_corner,away_corner,home_attack,away_attack,home_shots,away_shots,time,date,ht_diff,at_diff,ht_result,at_result,total_corners\n",
        "Serie A,Flamengo,2.0,1.0,Palmeiras,3.0,2.0,80.0,70.0,9.0,6.0,18:30:00,2023-01-10,0.0,0.0,DRAW,DRAW,5.0\n",
        "Serie A,Corinthians,1.0,1.0,Sao Paulo,2.0,2.0,60.0,60.0,5.0,5.0,20:00:00,2023-01-12,0.0,0.0,DRAW,DRAW,4.0\n",
    )).unwrap();
    std::fs::write(
        dir.join("fifa_data.csv"),
        concat!(
            ",ID,Name,Age,Nationality,Overall,Potential,Club,Position,Jersey Number\n",
            "0,1,Neymar Jr,31,Brazil,92,94,Paris Saint-Germain,LW,10\n",
            "1,2,Gabriel Jesus,25,Brazil,83,92,Manchester City,ST,7\n",
            "2,3,Harry Kane,29,England,90,90,Tottenham Hotspur,ST,9\n",
        ),
    )
    .unwrap();
    dir
}

#[test]
fn bdd_match_queries() {
    // Given the match data is loaded, When I search between Flamengo and Palmeiras,
    // Then I receive matches with date, scores and competition (deduped across files).
    let store = Store::load_from_dir(&fixture_dir());
    let ms = store.search_matches(
        Some("Flamengo"),
        Some("Palmeiras"),
        None,
        None,
        None,
        None,
        20,
    );
    assert_eq!(
        ms.len(),
        3,
        "2023-01-10 must be deduped across Brasileirao + BR-Football"
    );
    assert_eq!(ms[0].date, "2003-03-29");
    assert_eq!(ms[0].competition, "Brasileirão");
    let h2h = store.head_to_head("Flamengo", "Palmeiras", None, None, 20);
    assert_eq!(h2h["count"], 3);
    assert_eq!(h2h["team_a_wins"], 2);
    assert_eq!(h2h["draws"], 1);
    let last = store.last_match_between("Flamengo", "Palmeiras").unwrap();
    assert_eq!(last.date, "2023-01-20");
}

#[test]
fn bdd_team_stats_and_standings() {
    let store = Store::load_from_dir(&fixture_dir());
    let s = store.team_stats("Flamengo", Some(2023), Some("Brasileirão"));
    assert_eq!((s.played, s.wins, s.draws, s.losses), (3, 2, 1, 0));
    assert_eq!((s.gf, s.ga), (5, 2));
    assert_eq!(s.home_played, 2);
    let table = store.standings(2023, Some("Brasileirão"));
    assert_eq!(table[0]["team"], "Flamengo");
    assert_eq!(table[0]["points"], 7);
}

#[test]
fn bdd_player_queries() {
    let store = Store::load_from_dir(&fixture_dir());
    let brazil = store.search_players(None, Some("Brazil"), None, None, None, 20);
    assert_eq!(brazil.len(), 2);
    assert_eq!(brazil[0].name, "Neymar Jr");
    assert!(
        store.search_players(Some("Gabriel"), None, None, None, None, 5)[0]
            .name
            .contains("Gabriel")
    );
    assert_eq!(
        store
            .search_players(None, None, None, Some("ST"), None, 20)
            .len(),
        2
    );
}

#[test]
fn real_data_loads_all_six_files() {
    let dir = PathBuf::from("data/kaggle");
    if !dir.join("fifa_data.csv").is_file() {
        return;
    } // CI without data: unit tests still cover logic
    let store = Store::load_from_dir(&dir);
    let info = store.dataset_info();
    assert_eq!(info["files"].as_array().unwrap().len(), 6);
    assert!(
        store.players.len() > 18_000,
        "players={}",
        store.players.len()
    );
    assert!(
        store.matches.len() > 15_000,
        "matches={}",
        store.matches.len()
    );
    assert!(!store
        .search_matches(
            Some("Flamengo"),
            Some("Fluminense"),
            None,
            None,
            None,
            None,
            5
        )
        .is_empty());
    assert!(
        store
            .team_stats("Palmeiras", Some(2022), Some("Brasileirão"))
            .played
            > 0
    );
    let brazil = store.search_players(None, Some("Brazil"), None, None, None, 5);
    assert!(!brazil.is_empty());
    assert_eq!(brazil[0].name, "Neymar Jr");
    let table = store.standings(2019, Some("Brasileirão"));
    assert!(!table.is_empty());
    // Dedup across Brasileirao + novo + BR-Football (whose dates are +1 day)
    // must leave exactly the 380 matches of a 20-team double round-robin.
    assert_eq!(
        store.competition_stats(Some("Brasileirão"), Some(2019))["matches"],
        380
    );
    assert!(
        table[0]["played"].as_i64().unwrap() <= 38,
        "top row: {}",
        table[0]
    );
    assert!(table[0]["points"].as_i64().unwrap() <= 114);
    assert!(
        store.competition_stats(Some("Brasileirão"), None)["matches"]
            .as_i64()
            .unwrap()
            > 0
    );
}

#[test]
fn missing_files_are_tolerated() {
    let dir = std::env::temp_dir().join(format!("br-soccer-empty-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = Store::load_from_dir(&dir);
    assert_eq!(store.matches.len(), 0);
    assert_eq!(store.players.len(), 0);
    let mut f = std::fs::File::create(dir.join("unused")).unwrap();
    let _ = f.write_all(b"x");
}

//! BDD-style scenarios for team name variations.
//!
//! Given the datasets use different naming conventions for the same club...

use brazilian_soccer_mcp::teams::{fold_text, parse_team};

fn key(raw: &str) -> String {
    parse_team(raw).key
}

#[test]
fn scenario_state_suffix_is_ignored_for_unambiguous_clubs() {
    // When I search for "Palmeiras-SP" or "Palmeiras"
    // Then both resolve to the same team
    assert_eq!(key("Palmeiras-SP"), key("Palmeiras"));
    assert_eq!(key("Flamengo - RJ"), key("Flamengo"));
}

#[test]
fn scenario_accents_and_case_do_not_matter() {
    assert_eq!(key("São Paulo"), key("sao paulo"));
    assert_eq!(key("GRÊMIO"), key("Gremio"));
    assert_eq!(fold_text("Avaí"), "avai");
}

#[test]
fn scenario_full_names_resolve_to_short_names() {
    assert_eq!(key("Sport Club Corinthians Paulista"), key("Corinthians"));
    assert_eq!(key("Sociedade Esportiva Palmeiras"), key("Palmeiras"));
}

#[test]
fn scenario_same_club_different_spellings() {
    assert_eq!(key("Athletico-PR"), key("Athletico Paranaense"));
    assert_eq!(key("Vasco Da Gama RJ"), key("Vasco"));
    assert_eq!(key("Red Bull Bragantino"), key("Bragantino-SP"));
    assert_eq!(key("EC Bahia"), key("Bahia"));
}

#[test]
fn scenario_clubs_sharing_a_base_name_stay_distinct() {
    assert_ne!(key("Atlético-MG"), key("Atlético-PR"));
    assert_ne!(key("America-RN"), key("America-MG"));
    assert_eq!(key("Atlético-MG"), key("Atlético Mineiro"));
}

#[test]
fn scenario_historical_parenthetical_names_are_cleaned() {
    let parsed = parse_team("Boavista Sport Club (antigo Esporte Clube Barreira) - RJ");
    assert_eq!(parsed.display, "Boavista Sport Club");
    assert!(!parsed.key.contains('('));
}

"""Scenarios: natural-language questions are routed to the right answer."""

from soccer_mcp.nl import find_competition, find_teams, ask
from soccer_mcp.normalize import normalize_key


def test_given_question_naming_two_teams_when_finding_teams_then_order_kept(ds):
    keys = find_teams(ds, normalize_key("Compare Fluminense and Flamengo"))
    assert keys == ["fluminense", "flamengo"]


def test_given_question_naming_competition_when_detected_then_canonical_name(ds):
    assert find_competition(normalize_key("Who won the 2019 Copa do Brasil?")) == "Copa do Brasil"


def test_given_head_to_head_question_when_asked_then_matches_listed(ds):
    answer = ask(ds, "Show me all Flamengo vs Fluminense matches")
    assert "Flamengo vs Fluminense" in answer
    assert "2023-09-03: Flamengo 2-1 Fluminense" in answer
    assert "Head-to-head in dataset" in answer


def test_given_who_won_question_when_asked_then_champion_named(ds):
    answer = ask(ds, "Who won the 2019 Brasileirão?")
    assert answer.startswith("Flamengo won the 2019 Brasileirão")


def test_given_relegation_question_when_asked_then_bottom_rows_returned(ds):
    answer = ask(ds, "Which teams were relegated in 2019 Brasileirão?")
    assert "bottom four" in answer


def test_given_team_record_question_when_asked_then_record_returned(ds):
    answer = ask(ds, "What is Corinthians' home record in 2022?")
    assert "Corinthians record" in answer and "Win rate: 66.7%" in answer


def test_given_average_goals_question_when_asked_then_average_returned(ds):
    answer = ask(ds, "What's the average goals per match in the Brasileirão 2019?")
    assert "Average goals per match: 2.67" in answer


def test_given_player_club_question_when_asked_then_club_players_listed(ds):
    answer = ask(ds, "Which players play for Flamengo?")
    assert "Gabriel Barbosa" in answer


def test_given_who_is_question_when_asked_then_player_found(ds):
    answer = ask(ds, "Who is Gabriel Barbosa?")
    assert "Gabriel Barbosa" in answer and "Overall: 80" in answer


def test_given_best_home_question_when_asked_then_ranking_or_threshold_message(ds):
    # The fixture is too small for the default 10-match threshold
    answer = ask(ds, "Which team has the best home record?")
    assert answer.startswith("No teams meet the criteria for home win rate")


def test_given_unintelligible_question_when_asked_then_helpful_message(ds):
    answer = ask(ds, "What is the meaning of life?")
    assert "couldn't answer" in answer


def test_given_unknown_team_when_asked_then_not_found_message(ds):
    answer = ask(ds, "How did Zzz Futebol Clube do in 2023?")
    assert "couldn't" in answer or "Unknown" in answer or "recognised" in answer


def test_given_last_meeting_question_when_asked_then_only_most_recent_match_shown(ds):
    answer = ask(ds, "When did Flamengo last play Fluminense?")
    assert answer.startswith("Most recent meeting")
    assert answer.count("\n- ") == 1


def test_given_two_seasons_when_compared_then_both_statistics_returned(ds):
    answer = ask(ds, "Compare the 2019 and 2022 seasons")
    assert answer.count("Statistics for") == 2


def test_given_cup_finals_when_asked_then_final_tie_returned(ds):
    answer = ask(ds, "Show me all Copa do Brasil finals")
    assert "Copa do Brasil finals" in answer and "Athletico" in answer


def test_given_relegation_question_without_competition_when_asked_then_brasileirao_used(ds):
    answer = ask(ds, "Which teams were relegated in 2019?")
    assert answer.startswith("2019 Brasileirão bottom four")

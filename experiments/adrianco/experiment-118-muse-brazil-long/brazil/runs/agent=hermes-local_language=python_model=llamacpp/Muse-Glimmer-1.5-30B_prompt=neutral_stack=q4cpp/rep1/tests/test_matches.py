"""Feature: Match Queries

Scenario: Find matches between two teams
Scenario: Get team statistics
Scenario: Find matches by team and season
Scenario: Find matches by date range
Scenario: Find finals
"""
from brazil_soccer import queries as q


def test_head_to_head_fla_flu(data):
    # Given the match data is loaded
    # When I search for matches between "Flamengo" and "Fluminense"
    res = q.head_to_head(data, "Flamengo", "Fluminense")
    # Then I should receive a list of matches
    assert res["wins_a"] + res["wins_b"] + res["draws"] == len(res["matches"]) > 20
    assert res["wins_a"] > 0 and res["wins_b"] > 0
    # And each match should have date, scores, and competition
    for m in res["matches"]:
        assert m["date"] and m["home_goals"] is not None and m["away_goals"] is not None
        assert m["competition"]


def test_last_match_between(data):
    res = q.last_match_between(data, "Flamengo", "Corinthians")
    assert res["match"]["date"] == "2023-10-08"
    assert res["match"]["home_team"] == "Corinthians"
    assert res["match"]["score"] == "1-1"


def test_team_stats_home_2022(data):
    res = q.team_stats(data, "Corinthians", competition="Brasileirão", season=2022, home_only=True)
    assert res["matches"] == 21 and res["wins"] == 14 and res["draws"] == 4 and res["losses"] == 3
    assert res["goals_for"] == 27 and res["goals_against"] == 11
    assert res["win_rate"] == 66.7


def test_team_name_variants_agree(data):
    assert q.team_stats(data, "Palmeiras-SP", competition="Brasileirão", season=2023) == \
        q.team_stats(data, "Palmeiras", competition="Brasileirão", season=2023)
    assert q.team_stats(data, "Sao Paulo", competition="Brasileirão", season=2023) == \
        q.team_stats(data, "São Paulo", competition="Brasileirão", season=2023)


def test_matches_by_team_and_season(data):
    res = q.search_matches(data, team="Palmeiras", season=2023)
    assert res["count"] >= 38  # 38 league fixtures in a 20-team season
    assert all(m["season"] == 2023 for m in res["matches"])


def test_matches_by_date_range(data):
    res = q.search_matches(data, team="Flamengo", date_from="2023-04-01", date_to="2023-05-31")
    assert res["count"] > 0
    assert all("2023-04" <= m["date"][:7] <= "2023-05" for m in res["matches"])


def test_atletico_mineiro_and_paranaense_are_separate(data):
    mg = q.team_stats(data, "Atlético Mineiro", competition="Brasileirão", season=2019)
    pr = q.team_stats(data, "Atlético Paranaense", competition="Brasileirão", season=2019)
    assert mg["matches"] == 38 and pr["matches"] == 38
    assert mg["team"] != pr["team"]


def test_libertadores_finals_2018(data):
    res = q.finals(data, "Copa Libertadores", 2018)
    assert len(res["matches"]) == 2  # first and second leg
    assert all(m["stage"] == "final" for m in res["matches"])


def test_copa_do_brasil_finals_are_round_8(data):
    res = q.finals(data, "Copa do Brasil")
    assert res["count"] > 0
    assert all(m["round"] == "8" for m in res["matches"])


def test_no_duplicates_across_files(data):
    # 2019 Brasileirão: every team plays 38 league matches; duplicates
    # across Brasileirao_Matches / novo / BR-Football must be deduplicated.
    assert q.team_stats(data, "Flamengo", competition="Brasileirão", season=2019)["matches"] == 38
    assert q.search_matches(data, competition="Brasileirão", season=2019)["count"] == 380

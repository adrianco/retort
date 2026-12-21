"""Feature: Team, Competition and Statistical queries

Scenario: Standings are calculated from match results
Scenario: Champion is the standings leader
Scenario: Competition statistics (averages, biggest wins)
Scenario: Best home record ranking
Scenario: Most goals by team
"""
from brazil_soccer import queries as q


def test_standings_2019_matches_spec_example(data):
    res = q.standings(data, "Brasileirão", 2019)
    assert res["champion"] == "Flamengo"
    top3 = [(r["team"], r["points"], r["wins"], r["draws"], r["losses"]) for r in res["standings"][:3]]
    assert top3[0] == ("Flamengo", 90, 28, 6, 4)
    assert top3[1] == ("Santos", 74, 22, 8, 8)
    assert top3[2] == ("Palmeiras", 74, 21, 11, 6)
    assert len(res["standings"]) == 20
    assert all(r["points"] == 3 * r["wins"] + r["draws"] for r in res["standings"])


def test_standings_sorted_by_points(data):
    res = q.standings(data, "Brasileirão", 2023)
    pts = [r["points"] for r in res["standings"]]
    assert pts == sorted(pts, reverse=True)


def test_competition_stats(data):
    res = q.competition_stats(data, "Brasileirão", 2023)
    assert res["matches"] == 377  # 380 fixtures minus 3 unplayed ("NA") rows
    assert 1.5 < res["average_goals_per_match"] < 3.5
    assert 0 < res["home_win_rate"] < 100
    assert res["biggest_wins"] and abs(res["biggest_wins"][0]["home_goals"] - res["biggest_wins"][0]["away_goals"]) >= 3


def test_best_home_record(data):
    res = q.best_record(data, competition="Brasileirão", season=2023, home_only=True)
    assert res["best"] and all(r["win_rate"] > 0 for r in res["best"])
    assert all(r["matches"] >= 5 for r in res["best"])
    rates = [r["win_rate"] for r in res["best"]]
    assert rates == sorted(rates, reverse=True)


def test_most_goals_team(data):
    res = q.most_goals_team(data, "Brasileirão", 2023)
    assert res["top"] and res["top"][0]["goals"] > res["top"][-1]["goals"]


def test_derbies(data):
    res = q.derbies(data, season=2023)
    assert res["count"] > 0
    assert all(m["season"] == 2023 for m in res["matches"])
    pairs = {frozenset((m["home_team"], m["away_team"])) for m in res["matches"]}
    assert any("Flamengo" in pair for pair in pairs) or any("Palmeiras" in pair for pair in pairs)


def test_team_competitions_cross_file(data):
    res = q.team_competitions(data, "Palmeiras")
    names = {c["competition"] for c in res["competitions"]}
    assert "Brasileirão" in names and "Copa Libertadores" in names

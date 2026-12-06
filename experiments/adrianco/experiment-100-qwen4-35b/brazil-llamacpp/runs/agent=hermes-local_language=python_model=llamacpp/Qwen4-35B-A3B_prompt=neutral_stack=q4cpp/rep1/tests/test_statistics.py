"""BDD tests for statistical analysis (specification section 5).

Feature: Statistical Analysis

  Scenario: Average goals per match
    Given the match data is loaded
    When I ask for the average goals per match in the Brasileirão
    Then I get a plausible average with match counts
"""

from soccer_mcp import queries


class TestAverageGoals:
    def test_average_goals_brasileirao(self, store):
        """What's the average goals per match in the Brasileirão?"""
        result = queries.average_goals(store, competition="Brasileirao")
        assert result["matches"] > 5000
        assert 2.0 < result["avg_goals_per_match"] < 3.0
        assert abs(result["total_goals"] / result["matches"]
                   - result["avg_goals_per_match"]) < 0.01
        assert result["home_wins"] + result["draws"] + result["away_wins"] == result["matches"]

    def test_average_goals_season_filter(self, store):
        result = queries.average_goals(store, competition="Brasileirao", season="2019")
        assert result["matches"] == 380
        assert result["avg_goals_per_match"] > 0

    def test_average_goals_everything(self, store):
        result = queries.average_goals(store)
        # primary (de-duplicated) records across all competitions
        assert result["matches"] > 15000


class TestBiggestWins:
    def test_biggest_wins_dataset(self, store):
        """Show me the biggest wins in the dataset."""
        result = queries.biggest_wins(store, n=10)
        assert len(result["wins"]) == 10
        margins = [w["margin"] for w in result["wins"]]
        assert margins == sorted(margins, reverse=True)
        assert margins[0] >= 7

    def test_biggest_win_brasileirao(self, store):
        result = queries.biggest_wins(store, competition="Brasileirao", n=5)
        assert result["wins"]
        assert all(w["competition"] == "Brasileirao" for w in result["wins"])
        for w in result["wins"]:
            assert w["home_goal"] is not None and w["away_goal"] is not None

    def test_biggest_win_score_consistent(self, store):
        result = queries.biggest_wins(store, n=3)
        for w in result["wins"]:
            assert w["margin"] == abs(w["home_goal"] - w["away_goal"])


class TestBestTeamRecords:
    def test_best_home_record_2022(self, store):
        """Which team has the best home record? (2022 Brasileirão)"""
        result = queries.best_team_records(store, venue="home",
                                           competition="Brasileirao", season="2022")
        assert result["ranking"]
        top = result["ranking"][0]
        rates = [r["win_rate_pct"] for r in result["ranking"]]
        assert rates == sorted(rates, reverse=True)
        assert top["win_rate_pct"] >= 50

    def test_best_away_record(self, store):
        """Which team has the best away record?"""
        result = queries.best_team_records(store, venue="away",
                                           competition="Brasileirao", season="2019")
        assert result["ranking"]
        assert result["venue"] == "away"

    def test_min_matches_enforced(self, store):
        result = queries.best_team_records(store, venue="home", season="2019",
                                           min_matches=19)
        # in a full double round robin every team played 19 home games
        assert result["ranking"]
        for row in result["ranking"]:
            assert row["matches"] >= 19

    def test_invalid_venue(self, store):
        import pytest
        with pytest.raises(ValueError):
            queries.best_team_records(store, venue="neutral")


class TestCrossFileQueries:
    def test_player_and_match_data_together(self, store):
        """Cross-file query: a club's players plus its match record."""
        players = queries.search_players(store, club="Grêmio", limit=50)
        record = queries.team_record(store, team="Grêmio", competition="Brasileirao",
                                     season="2019")
        assert players["count"] > 0
        assert record["matches"] > 0
        # both sources agree the club exists in the dataset
        assert players["players"][0]["club"]

    def test_extended_stats_attached(self, store):
        """BR-Football match statistics (corners, shots) are queryable."""
        result = queries.search_matches(store, team="Flamengo", season="2023", limit=5)
        assert result["count"] > 0
        with_stats = [m for m in result["matches"] if "stats" in m]
        assert with_stats
        stats = with_stats[0]["stats"]
        assert "total_corners" in stats or "home_shots" in stats
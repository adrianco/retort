"""BDD tests for competition queries (specification section 4).

Feature: Competition Queries

  Scenario: Who won the 2019 Brasileirão?
    Given the match data is loaded
    When I request the 2019 Brasileirão standings
    Then Flamengo is champion with 90 points (28W, 6D, 4L)
"""

import pytest

from soccer_mcp import queries


class TestStandings:
    def test_who_won_2019_brasileirao(self, store):
        """Who won the 2019 Brasileirão?"""
        result = queries.standings(store, competition="Brasileirao", season="2019")
        table = result["table"]
        assert table[0]["champion"] is True
        assert table[0]["team"] == "flamengo rj"
        assert table[0]["points"] == 90
        assert (table[0]["wins"], table[0]["draws"], table[0]["losses"]) == (28, 6, 4)
        assert table[0]["played"] == 38

    def test_2019_runner_ups(self, store):
        result = queries.standings(store, season="2019")
        table = result["table"]
        # Palmeiras and Santos both on 74; Santos ahead on goal difference (+27 vs +29? no:)
        by_team = {row["team"]: row for row in table}
        assert by_team["palmeiras"]["points"] == 74
        assert by_team["santos sp"]["points"] == 74
        assert by_team["palmeiras"]["rank"] < by_team["santos sp"]["rank"]  # GD +29 > +27

    def test_table_sorted_and_complete(self, store):
        result = queries.standings(store, season="2019")
        table = result["table"]
        assert len(table) == 20
        for row in table:
            assert row["played"] == row["wins"] + row["draws"] + row["losses"]
            assert row["points"] == 3 * row["wins"] + row["draws"]
        points = [r["points"] for r in table]
        assert points == sorted(points, reverse=True)

    def test_historical_season_2003(self, store):
        """Standings can be calculated for pre-2012 seasons too."""
        result = queries.standings(store, season="2003")
        assert result["table"]
        assert result["table"][0]["points"] >= result["table"][-1]["points"]

    def test_2023_season_from_extended_dataset(self, store):
        """2023 exists only in BR-Football-Dataset (Serie A)."""
        result = queries.standings(store, season="2023")
        assert result["table"]
        assert len(result["table"]) == 20

    def test_missing_season_note(self, store):
        result = queries.standings(store, season="1999")
        assert result["table"] == []
        assert "note" in result

    def test_season_required(self, store):
        with pytest.raises(ValueError):
            queries.standings(store, season="")


class TestCompareSeasons:
    def test_compare_2018_2019(self, store):
        """Compare the 2018 and 2019 seasons."""
        result = queries.compare_seasons(store, season_a="2018", season_b="2019")
        a, b = result["season_a"], result["season_b"]
        assert a["season"] == "2018" and b["season"] == "2019"
        assert a["matches"] > 1000 and b["matches"] > 1000
        assert a["avg_goals_per_match"] > 0
        assert 0 <= a["home_win_rate_pct"] <= 100

    def test_compare_single_competition(self, store):
        result = queries.compare_seasons(store, season_a="2019", season_b="2020",
                                         competition="Brasileirao")
        assert result["season_a"]["matches"] >= 300
        assert result["season_b"]["matches"] >= 300
"""BDD-style tests for competition queries (TASK.md capability #4).

Scenario: Who won the 2019 Brasileirão?
  Given the match data is loaded
  When I ask for the 2019 standings
  Then Flamengo top the table with 90 points (28W, 6D, 4L)
"""

import pytest

from soccer_mcp import queries
from soccer_mcp.normalization import COMPETITION_BRASILEIRAO


class TestStandings:
    def test_scenario_2019_champion(self, store):
        data = queries.standings(store, season=2019)
        table = data["table"]
        assert table[0]["team"] == "Flamengo"
        assert table[0]["points"] == 90
        assert (table[0]["wins"], table[0]["draws"], table[0]["losses"]) == \
            (28, 6, 4)
        assert table[0]["champion"] is True
        # Santos and Palmeiras both on 74, Santos ahead on goals scored
        assert table[1]["team"] == "Santos" and table[1]["points"] == 74
        assert table[2]["team"] == "Palmeiras" and table[2]["points"] == 74

    def test_points_and_record_consistency(self, store):
        data = queries.standings(store, season=2019)
        for row in data["table"]:
            assert row["points"] == 3 * row["wins"] + row["draws"]
            assert row["played"] == row["wins"] + row["draws"] + \
                row["losses"]
            assert row["goal_difference"] == row["goals_for"] - \
                row["goals_against"]
        # total goals must balance across the league
        gf = sum(r["goals_for"] for r in data["table"])
        ga = sum(r["goals_against"] for r in data["table"])
        assert gf == ga

    def test_source_policy_per_season(self, store):
        assert queries.standings(store, season=2003)["sources_used"] == \
            ["novo_campeonato_brasileiro.csv"]
        assert queries.standings(store, season=2015)["sources_used"] == \
            ["Brasileirao_Matches.csv"]
        assert queries.standings(store, season=2023)["sources_used"] == \
            ["BR-Football-Dataset.csv"]

    def test_2003_champion_from_historical_file(self, store):
        data = queries.standings(store, season=2003)
        assert data["table"][0]["team"] == "Cruzeiro"
        assert data["table"][0]["points"] == 100
        assert data["teams"] == 24

    def test_2023_from_brfootball(self, store):
        data = queries.standings(store, season=2023)
        assert data["table"][0]["team"] == "Grêmio"
        assert data["table"][0]["points"] == 68
        assert data["teams"] == 20

    def test_explicit_source_override(self, store):
        data = queries.standings(store, season=2019,
                                 source="BR-Football-Dataset.csv")
        assert data["sources_used"] == ["BR-Football-Dataset.csv"]

    def test_relegation_zone_flagged(self, store):
        data = queries.standings(store, season=2020)
        bottom = [r for r in data["table"] if r.get("relegation_zone")]
        assert len(bottom) == 4
        assert bottom[-1]["rank"] == len(data["table"])

    def test_cup_competition_rejected(self, store):
        with pytest.raises(queries.QueryError):
            queries.standings(store, competition="Copa do Brasil",
                              season=2019)

    def test_all_seasons_table(self, store):
        data = queries.standings(store)
        assert data["season"] is None
        assert data["table"]
        assert data["matches_counted"] > 5000


class TestCompetitionSummary:
    def test_brasileirao_2019_summary(self, store):
        data = queries.competition_summary(store, "Brasileirão", season=2019)
        assert data["champion"]["team"] == "Flamengo"
        assert 2.0 < data["avg_goals_per_match"] < 3.2
        rates = (data["home_win_rate"] + data["draw_rate"]
                 + data["away_win_rate"])
        assert abs(rates - 100.0) < 0.5

    def test_all_time_brasileirao(self, store):
        data = queries.competition_summary(store, "Brasileirão")
        assert data["matches_with_result"] == 8321
        assert data["avg_goals_per_match"] == 2.57

    def test_top_scorers_limitation_documented(self, store):
        data = queries.competition_summary(store, "Copa do Brasil")
        assert any("top scorers" in n.lower() for n in data["notes"])

    def test_copa_do_brasil_summary(self, store):
        data = queries.competition_summary(store, "Copa do Brasil")
        assert data["matches"] > 1000
        assert data["top_teams_by_goals"]


class TestTeamsByGoals:
    def test_2023_top_scorers_team(self, store):
        data = queries.teams_by_goals(store, "Serie A", 2023)
        assert data["teams"][0]["team"] == "Grêmio"
        assert data["teams"][0]["goals_scored"] == 63
        goals = [t["goals_scored"] for t in data["teams"]]
        assert goals == sorted(goals, reverse=True)


class TestCupStructure:
    def test_copa_do_brasil_finals_two_legs(self, store):
        data = queries.search_matches(store, competition="Copa do Brasil",
                                      finals_only=True, season=2015)
        assert data["total_count"] == 2
        scores = {(m["home_team"], m["score"], m["away_team"])
                  for m in data["matches"]}
        assert ("Santos", "1-0", "Palmeiras") in scores
        assert ("Palmeiras", "2-1", "Santos") in scores

    def test_libertadores_2018_stages(self, store):
        data = queries.search_matches(store, competition="Libertadores",
                                      season=2018, limit=1000)
        stages = {m["stage"] for m in data["matches"]}
        assert "group stage" in stages
        assert "final" in stages
        assert data["total_count"] > 100

    def test_libertadores_has_foreign_clubs(self, store):
        data = queries.search_matches(store, competition="Libertadores",
                                      limit=1000)
        teams = {m["home_team"] for m in data["matches"]} | \
            {m["away_team"] for m in data["matches"]}
        assert "Boca Juniors" in teams or "River Plate" in teams


class TestSeasonComparison:
    def test_compare_2018_2019(self, store):
        data = queries.season_comparison(store, 2018, 2019)
        assert data["season_b"]["champion"] == "Flamengo"
        assert data["season_a"]["champion"]
        assert data["season_a"]["matches"] > 0
        assert "deltas" in data
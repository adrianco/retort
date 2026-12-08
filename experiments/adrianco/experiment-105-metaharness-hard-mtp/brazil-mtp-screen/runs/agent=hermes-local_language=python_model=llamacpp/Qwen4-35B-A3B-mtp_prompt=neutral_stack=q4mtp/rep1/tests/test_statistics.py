"""BDD-style tests for statistical analysis (TASK.md capability #5).

Scenario: Biggest wins
  Given the match data is loaded
  When I ask for the biggest wins
  Then results are sorted by goal margin and cross-file duplicates
    are removed
"""

from soccer_mcp import queries


class TestBiggestWins:
    def test_top_win_is_sp_9_1(self, store):
        data = queries.biggest_wins(store, limit=10)
        top = data["wins"][0]
        assert top["home_team"] == "São Paulo"
        assert top["score"] == "9-1"
        assert top["margin"] == 8
        assert top["competition"] == "Copa do Brasil"

    def test_sorted_by_margin(self, store):
        data = queries.biggest_wins(store, limit=25)
        margins = [w["margin"] for w in data["wins"]]
        assert margins == sorted(margins, reverse=True)

    def test_no_duplicate_across_sources(self, store):
        data = queries.biggest_wins(store, limit=50)
        keys = [(w["date"], w["home_team"], w["away_team"], w["score"])
                for w in data["wins"]]
        assert len(keys) == len(set(keys))

    def test_filter_by_season(self, store):
        data = queries.biggest_wins(store, season=2021, limit=10)
        assert all(w["season"] == 2021 for w in data["wins"])
        assert data["wins"][0]["score"] == "9-1"


class TestRecordRankings:
    def test_best_home_record(self, store):
        data = queries.record_rankings(store, venue="home", limit=10)
        rows = data["rankings"]
        assert rows
        rates = [r["win_rate"] for r in rows]
        assert rates == sorted(rates, reverse=True)
        assert all(r["matches"] >= data["min_matches"] for r in rows)

    def test_best_away_record(self, store):
        data = queries.record_rankings(store, venue="away", limit=10)
        assert data["rankings"]
        assert all(r["matches"] >= 10 for r in data["rankings"])

    def test_invalid_venue(self, store):
        import pytest
        with pytest.raises(queries.QueryError):
            queries.record_rankings(store, venue="sideways")

    def test_min_matches_respected(self, store):
        data = queries.record_rankings(store, venue="home", min_matches=30,
                                       limit=50)
        assert all(r["matches"] >= 30 for r in data["rankings"])


class TestLeagueAverages:
    def test_goals_per_match_in_range(self, store):
        data = queries.competition_summary(store, "Brasileirão")
        assert 2.0 < data["avg_goals_per_match"] < 3.0
        assert data["total_goals"] == 21363

    def test_win_rates_sum_to_one(self, store):
        for comp in ("Brasileirão", "Copa do Brasil", "Libertadores"):
            data = queries.competition_summary(store, comp)
            total = (data["home_win_rate"] + data["draw_rate"]
                     + data["away_win_rate"])
            assert abs(total - 100.0) < 0.6, comp

    def test_home_advantage_present(self, store):
        data = queries.competition_summary(store, "Brasileirão")
        assert data["home_win_rate"] > data["away_win_rate"]


class TestDatasetOverview:
    def test_overview_contents(self, store):
        data = queries.dataset_overview(store)
        assert data["matches_total"] == 23954
        assert data["players_total"] == 18207
        assert data["players_brazilian"] == 827
        assert len(data["files"]) == 5
        assert len(data["competitions"]) == 5
        assert data["knowledge_graph"]["nodes"] > 18000
        file_names = {f["file"] for f in data["files"]}
        assert "Brasileirao_Matches.csv" in file_names
        assert "novo_campeonato_brasileiro.csv" in file_names
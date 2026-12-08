"""BDD-style scenario tests mirroring TASK.md.

Each test follows the Given/When/Then shape from the specification's
"Testing Approach" section and covers the "Sample Questions and Expected
Behaviors" tables, so the acceptance criteria are traceable to tests.
"""

import time

import pytest

from brazilian_soccer_mcp.store import QueryError


class TestGherkinScenarios:
    """The two scenarios spelled out verbatim in TASK.md."""

    def test_scenario_find_matches_between_two_teams(self, store):
        # Given the match data is loaded
        # When I search for matches between "Flamengo" and "Fluminense"
        # Then I should receive a list of matches
        # And each match should have date, scores, and competition
        result = store.search_matches(home="Flamengo", away="Fluminense", limit=200)
        assert result["total"] > 0
        for m in result["matches"]:
            assert m["date"]
            assert m["score"]
            assert m["competition"]
            assert m["home_team"] == "Flamengo"
            assert m["away_team"] == "Fluminense"

    def test_scenario_get_team_statistics(self, store):
        # Given the match data is loaded
        # When I request statistics for "Palmeiras" in season "2023"
        # Then I should receive wins, losses, draws, and goals
        result = store.team_record("Palmeiras", season=2023)
        rec = result["record"]
        for key in ("matches", "wins", "draws", "losses", "goals_for", "goals_against", "points"):
            assert key in rec
        assert rec["wins"] + rec["draws"] + rec["losses"] == rec["matches"]
        assert rec["points"] == 3 * rec["wins"] + rec["draws"]


class TestSimpleLookups:
    def test_when_did_flamengo_last_play_corinthians(self, store):
        result = store.head_to_head("Flamengo", "Corinthians", limit=1)
        assert result["total_matches"] > 0
        latest = result["recent_matches"][0]
        assert {latest["home_team"], latest["away_team"]} == {"Flamengo", "Corinthians"}
        assert latest["score"]  # "What was the score?" is answerable
        # recent_matches is ordered newest first
        dates = [m["date"] for m in result["recent_matches"]]
        assert dates == sorted(dates, reverse=True)

    def test_who_is_gabriel_barbosa(self, store):
        # The FIFA snapshot does not contain Gabriel Barbosa; the honest
        # answer is an error payload with the closest names.
        result = store.get_player("Gabriel Barbosa")
        assert "error" in result
        assert any("Gabriel" in s["name"] for s in result.get("suggestions", []))

    def test_who_is_neymar(self, store):
        result = store.get_player("Neymar")
        assert result["player"]["name"] == "Neymar Jr"


class TestRelationshipQueries:
    def test_which_players_play_for_flamengo(self, store):
        # Filter FIFA data by club. The FIFA 19 snapshot contains no Flamengo
        # players (the club is not in the game's Brazilian club list), so the
        # correct behaviour is a well-formed empty result, not a crash.
        result = store.search_players(club="Flamengo", limit=10)
        assert result["total_matched"] == 0
        assert result["players"] == []

    def test_which_players_play_for_santos(self, store):
        result = store.search_players(club="Santos", limit=50)
        assert result["total_matched"] > 0
        assert all(p["club"] == "Santos" for p in result["players"])

    def test_show_me_all_derbies_in_2023(self, store):
        from brazilian_soccer_mcp.normalize import RIVALRIES

        pairs = [{r.team_a, r.team_b} for r in RIVALRIES]
        result = store.derby_matches(season=2023, limit=200)
        assert result["total"] > 0
        for m in result["derby_matches"]:
            assert m["rivalry"]
            # every derby match must be between a known rivalry pair
            assert {m["home_team"], m["away_team"]} in pairs

    def test_competitions_palmeiras_played_in(self, store):
        result = store.team_competitions("Palmeiras")
        names = {c["competition"] for c in result["competitions"]}
        assert "Brasileirão Série A" in names
        assert "Copa do Brasil" in names


class TestAnalyticalQueries:
    def test_best_home_record(self, store):
        result = store.best_records(venue="home", competition="Brasileirão", season=2019, limit=5)
        rates = [r["win_rate_pct"] for r in result["ranking"]]
        assert rates == sorted(rates, reverse=True)
        assert result["ranking"][0]["team"]

    def test_top_brazilian_players(self, store):
        result = store.top_players(nationality="Brazil", limit=10)
        overalls = [p["overall"] for p in result["players"]]
        assert overalls == sorted(overalls, reverse=True)
        assert result["players"][0]["name"] == "Neymar Jr"

    def test_compare_2018_2019_seasons(self, store):
        result = store.compare_seasons("Brasileirão", 2018, 2019)
        assert result["season_a"]["season"] == 2018
        assert result["season_b"]["season"] == 2019
        assert "matches" in result["season_a"]
        assert "avg_goals_per_match" in result["season_b"]

    def test_2019_brasileirao_champion(self, store):
        result = store.league_table("Brasileirão", season=2019)
        assert result["table"][0]["team"] == "Flamengo"
        assert result["table"][0]["points"] == 90

    def test_copa_do_brasil_finals(self, store):
        result = store.find_finals("Copa do Brasil")
        assert len(result["finals"]) >= 7
        for f in result["finals"]:
            assert f["season"]
            assert f["legs"]


class TestDataCoverage:
    def test_all_six_files_loadable(self, store):
        result = store.list_datasets()
        assert len(result["datasets"]) == 6
        for report_key in (
            "Brasileirao_Matches.csv",
            "Brazilian_Cup_Matches.csv",
            "Libertadores_Matches.csv",
            "BR-Football-Dataset.csv",
            "novo_campeonato_brasileiro.csv",
            "fifa_data.csv",
        ):
            assert store.reports[report_key].rows_read > 0

    def test_cross_file_player_club_query(self, store):
        # Joins the FIFA player file with the Brazilian club alias map built
        # from the match files.
        result = store.players_at_brazilian_clubs(nationality="Brazil")
        assert result["total_players"] > 0
        assert result["clubs"]

    def test_performance_simple_lookup_under_2s(self, store):
        t0 = time.perf_counter()
        store.get_player("Neymar")
        assert time.perf_counter() - t0 < 2.0

    def test_performance_aggregate_under_5s(self, store):
        t0 = time.perf_counter()
        store.league_table("Brasileirão", season=2019)
        store.goal_statistics(competition="Brasileirão")
        store.best_records(venue="away", competition="Brasileirão", season=2019)
        assert time.perf_counter() - t0 < 5.0
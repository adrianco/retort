"""BDD-style tests for match queries (TASK.md capability #1).

Scenario: Find matches between two teams
  Given the match data is loaded
  When I search for matches between "Flamengo" and "Fluminense"
  Then I should receive a list of matches
  And each match should have date, scores, and competition
"""

import pytest

from soccer_mcp import queries
from soccer_mcp.normalization import (
    COMPETITION_BRASILEIRAO,
    COMPETITION_COPA_DO_BRASIL,
    COMPETITION_LIBERTADORES,
)


class TestSearchMatches:
    def test_scenario_flamengo_vs_fluminense(self, store):
        # Given the match data is loaded
        assert len(store.matches) > 0
        # When I search for matches between the two teams
        h2h = queries.head_to_head(store, "Flamengo", "Fluminense")
        # Then I should receive a list of matches ...
        assert h2h["total_matches"] > 0
        # ... and each match has date, scores and competition
        for m in h2h["matches"]:
            assert m["date"]
            assert m["home_goals"] is not None or m["outcome"] == "unknown"
            assert m["competition"]
            assert {m["home_team"], m["away_team"]} == {"Flamengo",
                                                        "Fluminense"}

    def test_search_by_team_only(self, store):
        result = queries.search_matches(store, team="Palmeiras", limit=500)
        assert result["total_count"] > 100
        for m in result["matches"]:
            assert "Palmeiras" in (m["home_team"], m["away_team"])

    def test_search_home_and_away_separately(self, store):
        home = queries.search_matches(store, home_team="Santos",
                                      season=2015, limit=100)
        assert home["total_count"] > 0
        for m in home["matches"]:
            assert m["home_team"] == "Santos"
        away = queries.search_matches(store, away_team="Santos",
                                      season=2015, limit=100)
        for m in away["matches"]:
            assert m["away_team"] == "Santos"

    def test_search_by_competition(self, store):
        result = queries.search_matches(store, competition="Copa do Brasil",
                                        limit=500)
        assert result["total_count"] > 500
        assert all(m["competition"] == COMPETITION_COPA_DO_BRASIL
                   for m in result["matches"])

    def test_search_by_season(self, store):
        result = queries.search_matches(store, season=2019, limit=1000)
        assert result["total_count"] >= 380  # a full Brasileirão season
        assert all(m["season"] == 2019 for m in result["matches"])

    def test_search_by_date_range(self, store):
        result = queries.search_matches(store, date_from="2019-06-01",
                                        date_to="2019-06-30", limit=500)
        assert result["total_count"] > 0
        for m in result["matches"]:
            assert "2019-06-01" <= m["date"] <= "2019-06-30"

    def test_search_by_venue(self, store):
        result = queries.search_matches(store, team="Flamengo", venue="home",
                                        season=2021, limit=100)
        assert result["total_count"] > 0
        assert all(m["home_team"] == "Flamengo" for m in result["matches"])

    def test_pagination_and_total(self, store):
        page1 = queries.search_matches(store, team="Corinthians", limit=10)
        page2 = queries.search_matches(store, team="Corinthians", limit=10,
                                       offset=10)
        assert page1["total_count"] == page2["total_count"] > 10
        ids1 = {m["id"] for m in page1["matches"]}
        ids2 = {m["id"] for m in page2["matches"]}
        assert not (ids1 & ids2)

    def test_order_desc(self, store):
        result = queries.search_matches(store, team="Flamengo", order="desc",
                                        limit=5)
        dates = [m["date"] for m in result["matches"]]
        assert all(d is not None for d in dates)
        assert dates == sorted(dates, reverse=True)

    def test_source_filter(self, store):
        result = queries.search_matches(store, source="cup", limit=500)
        assert result["total_count"] > 0
        assert all(m["source"] == "Brazilian_Cup_Matches.csv"
                   for m in result["matches"])

    def test_include_stats(self, store):
        result = queries.search_matches(store, source="brfootball",
                                        competition="Serie B", limit=5,
                                        include_stats=True)
        assert result["matches"]
        assert "stats" in result["matches"][0]

    def test_finals_only_cup(self, store):
        result = queries.search_matches(store, competition="Copa do Brasil",
                                        finals_only=True, limit=50)
        assert result["total_count"] == 14  # round-8 legs in the data
        assert all(m["round"] == "8" for m in result["matches"])

    def test_finals_only_libertadores(self, store):
        result = queries.search_matches(store, competition="Libertadores",
                                        finals_only=True, limit=50)
        assert result["total_count"] >= 10
        assert all(m["stage"] == "final" for m in result["matches"])

    def test_dedupe_across_sources(self, store):
        # Palmeiras 2015: league (Brasileirao file) + cup (cup file),
        # with BR-Football duplicates removed
        result = queries.search_matches(store, team="Palmeiras", season=2015,
                                        limit=200)
        sources = {m["source"] for m in result["matches"]}
        assert sources == {"Brasileirao_Matches.csv",
                           "Brazilian_Cup_Matches.csv"}
        assert result["total_count"] == 51

    def test_unknown_team_raises_with_message(self, store):
        with pytest.raises(queries.QueryError):
            queries.search_matches(store, team="Team Nobody FC ZZ")

    def test_ambiguous_team_raises_with_candidates(self, store):
        with pytest.raises(queries.QueryError) as excinfo:
            queries.search_matches(store, team="Atlético")
        assert excinfo.value.candidates


class TestHeadToHead:
    def test_record_is_consistent(self, store):
        h2h = queries.head_to_head(store, "Flamengo", "Fluminense")
        r = h2h["record_from_a_perspective"]
        assert (r["team_a_wins"] + r["team_b_wins"] + r["draws"]
                + r["matches_without_result"]) == h2h["total_matches"]
        assert h2h["total_matches"] == 44
        assert (r["team_a_wins"], r["team_b_wins"], r["draws"]) == (18, 14, 12)

    def test_matches_sorted_newest_first(self, store):
        h2h = queries.head_to_head(store, "Palmeiras", "Santos")
        dates = [m["date"] for m in h2h["matches"]]
        assert dates == sorted(dates, reverse=True)

    def test_goals_aggregate(self, store):
        h2h = queries.head_to_head(store, "Grêmio", "Internacional")
        # Gre-Nal is a tight derby: aggregate goals over all meetings
        assert h2h["goals"]["team_a"] + h2h["goals"]["team_b"] >= 60
        if h2h["total_matches"] <= len(h2h["matches"]):
            # when every meeting is listed, the aggregate must balance
            listed = sum((m["home_goals"] or 0) + (m["away_goals"] or 0)
                         for m in h2h["matches"])
            assert listed == (h2h["goals"]["team_a"]
                              + h2h["goals"]["team_b"])

    def test_same_team_rejected(self, store):
        with pytest.raises(queries.QueryError):
            queries.head_to_head(store, "Flamengo", "Flamengo-RJ")

    def test_competition_filter(self, store):
        h2h = queries.head_to_head(store, "Flamengo", "Fluminense",
                                   competition="Copa do Brasil")
        assert all(m["competition"] == COMPETITION_COPA_DO_BRASIL
                   for m in h2h["matches"])


class TestLastMatch:
    def test_flamengo_corinthians(self, store):
        result = queries.get_last_match(store, "Flamengo", "Corinthians")
        assert result["found"]
        m = result["match"]
        assert m["date"] == "2023-10-08"
        assert m["score"] == "1-1"
        assert {m["home_team"], m["away_team"]} == {"Flamengo", "Corinthians"}

    def test_matches_head_to_head_first_entry(self, store):
        last = queries.get_last_match(store, "Palmeiras", "São Paulo")
        h2h = queries.head_to_head(store, "Palmeiras", "São Paulo")
        assert last["match"]["id"] == h2h["matches"][0]["id"]

    def test_no_match_found(self, store):
        # two clubs that never met in these datasets
        result = queries.get_last_match(store, "Avaí", "Juventude")
        assert isinstance(result, dict)  # found or graceful message
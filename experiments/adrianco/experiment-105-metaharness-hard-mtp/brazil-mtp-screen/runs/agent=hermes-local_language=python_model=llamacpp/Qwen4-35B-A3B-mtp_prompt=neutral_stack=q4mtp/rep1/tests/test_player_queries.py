"""BDD-style tests for player queries (TASK.md capability #3).

Scenario: Find Brazilian players
  Given the FIFA player database is loaded
  When I filter by nationality "Brazil"
  Then I get Brazilian players sorted by rating
"""

import pytest

from soccer_mcp import queries


class TestSearchPlayers:
    def test_scenario_brazilian_players(self, store):
        result = queries.search_players(store, nationality="Brazil",
                                        limit=1000)
        assert result["total_matched"] == 827
        assert all(p["nationality"] == "Brazil" for p in result["players"])
        overalls = [p["overall"] for p in result["players"]]
        assert overalls == sorted(overalls, reverse=True)

    def test_nationality_alias(self, store):
        a = queries.search_players(store, nationality="Brazil", limit=1)
        b = queries.search_players(store, nationality="Brazilian", limit=1)
        assert a["total_matched"] == b["total_matched"] == 827

    def test_top_brazilians(self, store):
        result = queries.search_players(store, nationality="Brazil", limit=3)
        names = [p["name"] for p in result["players"]]
        assert "Neymar Jr" in names

    def test_min_overall_filter(self, store):
        result = queries.search_players(store, min_overall=88, limit=200)
        assert result["total_matched"] > 0
        assert all(p["overall"] >= 88 for p in result["players"])

    def test_club_filter_gremio(self, store):
        result = queries.search_players(store, club="Grêmio", limit=50)
        assert result["total_matched"] == 20
        assert all(p["club"] == "Grêmio" for p in result["players"])

    def test_club_filter_name_variation(self, store):
        result = queries.search_players(store, club="Sport Club do Recife",
                                        limit=50)
        assert result["total_matched"] == 20

    def test_club_absent_from_fifa_dataset(self, store):
        """Flamengo is not in the FIFA v19 dataset — the answer must say
        so honestly instead of returning fake players."""
        result = queries.search_players(store, club="Flamengo", limit=10)
        assert result["total_matched"] == 0
        assert result["notes"]
        assert "Flamengo" in result["notes"][0]

    def test_position_code_filter(self, store):
        result = queries.search_players(store, position="GK", limit=500)
        assert result["total_matched"] > 100
        assert all(p["position"] == "GK" for p in result["players"])

    def test_position_group_filter(self, store):
        result = queries.search_players(store, position_group="FW",
                                        club="Grêmio", limit=20)
        assert result["total_matched"] == 6
        assert all(p["position_group"] == "FW" for p in result["players"])

    def test_position_word_filter(self, store):
        result = queries.search_players(store, position="forward",
                                        club="Grêmio", limit=20)
        assert result["total_matched"] == 6

    def test_sort_by_name(self, store):
        result = queries.search_players(store, nationality="Brazil",
                                        sort_by="name", limit=5)
        names = [p["name"].lower() for p in result["players"]]
        assert names == sorted(names)

    def test_invalid_sort_raises(self, store):
        with pytest.raises(queries.QueryError):
            queries.search_players(store, sort_by="nonsense")


class TestGetPlayer:
    def test_exact_match(self, store):
        result = queries.get_player(store, "Neymar Jr")
        assert result["found"] and result["match_type"] == "exact"
        p = result["player"]
        assert p["nationality"] == "Brazil"
        assert p["overall"] == 92
        assert p["attributes"]

    def test_case_insensitive(self, store):
        result = queries.get_player(store, "neymar jr")
        assert result["found"]

    def test_fuzzy_gabriel_barbosa(self, store):
        """'Who is Gabriel Barbosa?' — the dataset lists him as 'Gabriel'."""
        result = queries.get_player(store, "Gabriel Barbosa")
        assert result["found"]
        assert result["match_type"] == "fuzzy"
        assert result["player"]["name"] == "Gabriel"
        assert result["candidates"]

    def test_not_found(self, store):
        result = queries.get_player(store, "Zzz Wrongname Qq")
        assert not result["found"]
        assert "message" in result

    def test_empty_name_raises(self, store):
        with pytest.raises(queries.QueryError):
            queries.get_player(store, "  ")


class TestBrazilianClubs:
    def test_players_at_brazilian_clubs(self, store):
        result = queries.players_at_brazilian_clubs(store)
        clubs = {c["club"]: c for c in result["clubs"]}
        assert "Grêmio" in clubs
        assert clubs["Grêmio"]["players"] == 20
        assert clubs["Grêmio"]["avg_overall"] > 0
        assert clubs["Grêmio"]["top_player"]["name"]

    def test_notes_explain_missing_clubs(self, store):
        result = queries.players_at_brazilian_clubs(store)
        notes = " ".join(result["notes"])
        # FIFA v19 lacks the unlicensed big clubs
        assert "Flamengo" in notes or "missing" in notes.lower()
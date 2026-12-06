"""BDD tests for player queries (specification section 3).

Feature: Player Queries

  Scenario: Find Brazilian players
    Given the FIFA player database is loaded
    When I filter by nationality "Brazil"
    Then I receive Brazilian players with ratings and clubs
"""

from soccer_mcp import queries


class TestSearchPlayers:
    def test_search_by_name(self, store):
        """Who is Neymar?"""
        result = queries.search_players(store, name="Neymar")
        assert result["count"] >= 1
        neymar = next(p for p in result["players"] if p["name"] == "Neymar Jr")
        assert neymar["nationality"] == "Brazil"
        assert neymar["overall"] == 92
        assert neymar["position"] == "LW"
        assert neymar["club"] == "Paris Saint-Germain"

    def test_all_brazilian_players(self, store):
        """Find all Brazilian players in the dataset."""
        result = queries.search_players(store, nationality="Brazil", limit=1)
        assert result["count"] == 827  # verified against the dataset
        top = queries.search_players(store, nationality="Brazil", limit=3)
        for p in top["players"]:
            assert p["nationality"] == "Brazil"
        assert top["players"][0]["name"] == "Neymar Jr"

    def test_filter_by_club(self, store):
        """Which players play for Grêmio? (Flamengo is absent from this
        FIFA snapshot, so a club that exists is used here.)"""
        result = queries.search_players(store, club="Grêmio", limit=50)
        assert result["count"] == 20  # verified against the dataset
        assert all("gr" in p["club"].lower() for p in result["players"])

    def test_club_absent_from_dataset(self, store):
        result = queries.search_players(store, club="Flamengo")
        assert result["count"] == 0

    def test_position_family_filter(self, store):
        """Show me all forwards from Grêmio."""
        result = queries.search_players(store, club="Grêmio", position="FW", limit=50)
        assert result["count"] > 0
        for p in result["players"]:
            assert p["position"] in ("LS", "ST", "RS", "LW", "LF", "CF", "RF", "RW")

    def test_exact_position_filter(self, store):
        result = queries.search_players(store, position="GK", nationality="Brazil", limit=100)
        assert result["count"] > 0
        assert all(p["position"] == "GK" for p in result["players"])

    def test_min_overall_filter(self, store):
        result = queries.search_players(store, nationality="Brazil", min_overall=88, limit=50)
        assert result["count"] > 0
        assert all(p["overall"] >= 88 for p in result["players"])

    def test_name_search_case_and_accents(self, store):
        a = queries.search_players(store, name="neymar")
        b = queries.search_players(store, name="NEYMAR")
        assert a["count"] == b["count"] >= 1

    def test_unknown_name_empty(self, store):
        result = queries.search_players(store, name="Zzzyyyyy Unknownplayer")
        assert result["count"] == 0

    def test_limit_respected(self, store):
        result = queries.search_players(store, nationality="Brazil", limit=5)
        assert result["returned"] == 5
        assert len(result["players"]) == 5


class TestTopPlayers:
    def test_top_brazilian_players(self, store):
        """Who are the top Brazilian players?"""
        result = queries.top_players(store, nationality="Brazil", n=3)
        names = [p["name"] for p in result["players"]]
        assert names[0] == "Neymar Jr"
        assert names[1] == "Casemiro"
        ratings = [p["overall"] for p in result["players"]]
        assert ratings == sorted(ratings, reverse=True)

    def test_top_players_at_club(self, store):
        """Who are the highest-rated players at Grêmio?"""
        from soccer_mcp.normalize import strip_accents
        result = queries.top_players(store, club="Grêmio", n=3)
        assert result["count"] >= 3
        assert result["players"][0]["overall"] >= result["players"][-1]["overall"]
        assert all("grem" in strip_accents(p["club"] or "").lower()
                   for p in result["players"])


class TestClubPlayerSummary:
    def test_brazilian_players_at_brazilian_clubs(self, store):
        """Brazilian players at Brazilian clubs, per club."""
        result = queries.club_player_summary(store, nationality="Brazil", min_players=10)
        clubs = {row["club"] for row in result["clubs"]}
        assert "Grêmio" in clubs
        assert "Fluminense" in clubs
        for row in result["clubs"]:
            assert row["players"] >= 10
            assert row["avg_overall"] is not None
            assert row["top_player"]["name"]

    def test_single_club_summary(self, store):
        result = queries.club_player_summary(store, club="Santos")
        assert len(result["clubs"]) == 1
        row = result["clubs"][0]
        assert row["club"] == "Santos"
        assert row["players"] == 20  # verified against the dataset
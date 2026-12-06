"""BDD tests for team queries (specification section 2).

Feature: Team Queries

  Scenario: Get team statistics
    Given the match data is loaded
    When I request statistics for "Palmeiras" in season "2023"
    Then I should receive wins, losses, draws, and goals
"""

from soccer_mcp import queries


class TestTeamRecord:
    def test_palmeiras_2023(self, store):
        """When I request statistics for "Palmeiras" in season "2023"
        Then I should receive wins, losses, draws, and goals"""
        rec = queries.team_record(store, team="Palmeiras", season="2023")
        assert rec["matches"] > 0
        assert rec["wins"] + rec["draws"] + rec["losses"] == rec["matches"]
        assert rec["goals_for"] > 0
        assert rec["goals_against"] >= 0
        assert 0 <= rec["win_rate_pct"] <= 100

    def test_corinthians_home_record_2022(self, store):
        """What is Corinthians' home record in 2022? (Brasileirão)"""
        rec = queries.team_record(store, team="Corinthians", season="2022",
                                  competition="Brasileirao", venue="home")
        # the dataset records 19 home fixtures, 15 of them with scores
        assert rec["matches"] == 15
        assert rec["wins"] + rec["draws"] + rec["losses"] == rec["matches"]
        assert rec["venue"] == "home"

    def test_record_uses_primary_records_only(self, store):
        """Overlapping datasets must not double count: 2019 Brasileirão
        totals come from a single authoritative source."""
        rec = queries.team_record(store, team="Flamengo", season="2019",
                                  competition="Brasileirao")
        assert rec["matches"] == 38  # double round robin, no duplicates

    def test_venue_away(self, store):
        rec = queries.team_record(store, team="Santos", season="2019", venue="away")
        assert rec["venue"] == "away"
        assert rec["matches"] > 0

    def test_name_variants_same_record(self, store):
        a = queries.team_record(store, team="Palmeiras", season="2019")
        b = queries.team_record(store, team="Palmeiras-SP", season="2019")
        assert a["matches"] == b["matches"]
        assert a["wins"] == b["wins"]

    def test_unknown_team_zero(self, store):
        rec = queries.team_record(store, team="Nonexistent FC", season="2019")
        assert rec["matches"] == 0
        assert rec["win_rate_pct"] == 0.0


class TestTeamCompetitions:
    def test_palmeiras_competitions(self, store):
        """What competitions has Palmeiras played in?"""
        result = queries.team_competitions(store, team="Palmeiras")
        comps = {c["competition"] for c in result["competitions"]}
        assert "Brasileirao" in comps
        assert "Copa do Brasil" in comps
        assert "Libertadores" in comps
        for c in result["competitions"]:
            assert c["matches"] > 0
            assert c["seasons"]

    def test_brazilian_club_in_multiple_competitions(self, store):
        result = queries.team_competitions(store, team="Atlético-MG")
        assert len(result["competitions"]) >= 2


class TestTopScorerTeam:
    def test_most_goals_serie_a_2023(self, store):
        """Which team scored the most goals in Serie A 2023?"""
        result = queries.top_scorer_team(store, competition="Brasileirao", season="2023")
        assert result["top_scorers"]
        top = result["top_scorers"][0]
        assert top["team"] == "gremio"  # verified against the dataset
        assert top["goals"] == 63
        # ranked descending
        goals = [t["goals"] for t in result["top_scorers"]]
        assert goals == sorted(goals, reverse=True)

    def test_all_seasons_brasileirao(self, store):
        result = queries.top_scorer_team(store, competition="Brasileirao", n=3)
        assert len(result["top_scorers"]) == 3
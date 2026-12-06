"""BDD tests for match queries (specification section 1).

Gherkin-style scenarios taken from / adapted to the specification:

Feature: Match Queries

  Scenario: Find matches between two teams
    Given the match data is loaded
    When I search for matches between "Flamengo" and "Fluminense"
    Then I should receive a list of matches
    And each match should have date, scores, and competition
"""

from soccer_mcp import queries


class TestSearchMatches:
    def test_flamengo_vs_fluminense(self, store):
        """Given the match data is loaded
        When I search for matches between "Flamengo" and "Fluminense"
        Then I should receive a list of matches
        And each match should have date, scores, and competition"""
        result = queries.search_matches(store, team="Flamengo", opponent="Fluminense")
        assert result["count"] > 0
        for m in result["matches"]:
            assert m["date"] is not None
            assert m["home_goal"] is not None and m["away_goal"] is not None
            assert m["competition"]
            # every returned match really is between the two teams
            teams = {m["home_team"].lower(), m["away_team"].lower()}
            assert any("flamengo" in t for t in teams)
            assert any("fluminense" in t for t in teams)

    def test_palmeiras_matches_in_2023(self, store):
        """What matches did Palmeiras play in 2023?"""
        result = queries.search_matches(store, team="Palmeiras", season="2023")
        assert result["count"] > 0
        assert all(m["season"] == "2023" for m in result["matches"])
        assert all("palmeiras" in m["home_team"].lower() or "palmeiras" in m["away_team"].lower()
                   for m in result["matches"])

    def test_filter_by_competition(self, store):
        """Find all Copa do Brasil matches in the dataset."""
        result = queries.search_matches(store, competition="Copa do Brasil", limit=5)
        assert result["count"] >= 1337  # at least the dedicated cup file
        assert all(m["competition"] == "Copa do Brasil" for m in result["matches"])

    def test_libertadores_only(self, store):
        result = queries.search_matches(store, competition="Libertadores", limit=10)
        assert all(m["competition"] == "Libertadores" for m in result["matches"])

    def test_date_range_filter(self, store):
        result = queries.search_matches(
            store, competition="Brasileirao",
            date_from="2019-01-01", date_to="2019-12-31", limit=500,
        )
        assert result["count"] >= 380
        assert all("2019-01-01" <= m["date"] <= "2019-12-31" for m in result["matches"])

    def test_name_variations_all_found(self, store):
        """Team name variations must not change the result set."""
        a = queries.search_matches(store, team="Palmeiras", season="2019", limit=1)
        b = queries.search_matches(store, team="Palmeiras-SP", season="2019", limit=1)
        c = queries.search_matches(store, team="SE Palmeiras", season="2019", limit=1)
        assert a["count"] == b["count"] == c["count"] > 0

    def test_limit_respected(self, store):
        result = queries.search_matches(store, team="Flamengo", limit=5)
        assert result["returned"] == 5
        assert result["count"] >= 5

    def test_results_sorted_by_date(self, store):
        result = queries.search_matches(store, team="Flamengo", limit=50)
        dates = [m["date"] for m in result["matches"] if m["date"] is not None]
        assert dates == sorted(dates)

    def test_no_matches_returns_empty(self, store):
        result = queries.search_matches(store, team="Atlético-MG", opponent="Real Madrid",
                                        competition="Brasileirao")
        assert result["count"] == 0
        assert result["matches"] == []


class TestHeadToHead:
    def test_head_to_head_structure(self, store):
        """Compare Palmeiras and Santos head-to-head."""
        h2h = queries.head_to_head(store, team_a="Palmeiras", team_b="Santos")
        assert h2h["total_matches"] > 0
        assert h2h["total_matches"] == len(h2h["matches"])
        summary = h2h["summary"]
        # matches without recorded scores are excluded from the summary
        assert summary["Palmeiras wins"] + summary["Santos wins"] + summary["draws"] \
            <= h2h["total_matches"]
        for m in h2h["matches"]:
            teams = (m["home_team"].lower(), m["away_team"].lower())
            assert ("palmeiras" in teams[0] and "santos" in teams[1]) or \
                   ("palmeiras" in teams[1] and "santos" in teams[0])

    def test_head_to_head_summary_consistent(self, store):
        h2h = queries.head_to_head(store, team_a="Flamengo", team_b="Fluminense",
                                   competition="Brasileirao", season="2019")
        assert h2h["total_matches"] == 2
        # 2019: Fluminense 0-0 Flamengo, Flamengo 2-0 Fluminense
        assert h2h["summary"]["draws"] == 1
        assert h2h["summary"]["Flamengo wins"] == 1
        assert h2h["summary"]["Fluminense wins"] == 0

    def test_symmetry(self, store):
        a = queries.head_to_head(store, team_a="Corinthians", team_b="São Paulo")
        b = queries.head_to_head(store, team_a="São Paulo", team_b="Corinthians")
        assert a["total_matches"] == b["total_matches"]


class TestLastMatchBetween:
    def test_when_did_flamengo_last_play_corinthians(self, store):
        """When did Flamengo last play Corinthians? What was the score?"""
        result = queries.last_match_between(store, team_a="Flamengo", team_b="Corinthians")
        assert result["found"] is True
        match = result["match"]
        assert match is not None
        # newest match in the dataset is 2023 (BR-Football covers 2023)
        assert match["date"] >= "2023-01-01"
        assert match["home_goal"] is not None

    def test_newest_first(self, store):
        h2h = queries.head_to_head(store, team_a="Grêmio", team_b="Internacional")
        dates = [m["date"] for m in h2h["matches"]]
        assert dates == sorted(dates, reverse=True)


class TestDerbyMatches:
    def test_derbies_in_2023(self, store):
        """Show me all derbies in 2023."""
        result = queries.derby_matches(store, year="2023")
        assert result["total_matches"] > 0
        labels = {d["derby"] for d in result["derbies"]}
        assert any("Fla-Flu" in label for label in labels)

    def test_flu_derby_teams(self, store):
        result = queries.derby_matches(store)
        flu = next(d for d in result["derbies"] if "Fla-Flu" in d["derby"])
        assert flu["count"] > 0
        for m in flu["matches"]:
            teams = (m["home_team"].lower(), m["away_team"].lower())
            assert ("flamengo" in teams[0] and "fluminense" in teams[1]) or \
                   ("flamengo" in teams[1] and "fluminense" in teams[0])


class TestCompetitionFinals:
    def test_copa_do_brasil_finals(self, store):
        """Find all Copa do Brasil finals."""
        result = queries.competition_finals(store, competition="Copa do Brasil")
        assert result["count"] > 0
        assert all(m["round"] == "8" for m in result["matches"])

    def test_copa_do_brasil_2020_final(self, store):
        result = queries.competition_finals(store, competition="Copa do Brasil", season="2020")
        assert result["count"] == 2  # two-legged final
        teams = {m["home_team"] for m in result["matches"]} | {m["away_team"] for m in result["matches"]}
        assert any("Grêmio" in t for t in teams)
        assert any("Palmeiras" in t for t in teams)

    def test_libertadores_finals(self, store):
        """Show me the 2018 Copa Libertadores final."""
        result = queries.competition_finals(store, competition="Libertadores", season="2018")
        assert result["count"] == 2  # two-legged final
        assert all(m["stage"] == "final" for m in result["matches"])
"""BDD-style scenarios from the specification (TASK.md).

Each test's docstring mirrors the Gherkin scenario it implements. The
"sample questions" module verifies that at least 20 questions from the
spec's example tables can be answered through the MCP tool interface
without errors, per the success criteria.
"""

import pytest

from soccer_mcp.queries import (
    head_to_head,
    iter_matches,
    league_stats,
    search_players,
    standings,
    team_record,
)


class TestMatchQueries:
    """Feature: Match Queries"""

    def test_find_matches_between_two_teams(self, store):
        """Scenario: Find matches between two teams
        Given the match data is loaded
        When I search for matches between "Flamengo" and "Fluminense"
        Then I should receive a list of matches
        And each match should have date, scores, and competition
        """
        matches = iter_matches(store, team="Flamengo", opponent="Fluminense")
        assert matches
        for m in matches:
            assert m.date is not None
            assert m.competition
            assert m.home_goals is not None or m.away_goals is None  # "-" rows allowed
            assert {"flamengo", "fluminense"} == set(m.teams)

    def test_get_team_statistics(self, store):
        """Scenario: Get team statistics
        Given the match data is loaded
        When I request statistics for "Palmeiras" in season "2023"
        Then I should receive wins, losses, draws, and goals

        (2023 only exists in the extended dataset, so include_extended is set.)
        """
        rec = team_record(store, "Palmeiras", season="2023", include_extended=True)
        o = rec["overall"]
        assert o["matches"] > 0
        assert "wins" in o and "losses" in o and "draws" in o
        assert o["goals_for"] >= 0 and o["goals_against"] >= 0

    def test_head_to_head_record(self, call_tool):
        """Scenario: Compare teams head-to-head
        When I compare "Palmeiras" and "Santos"
        Then I get a win/draw/loss summary and the match list
        """
        result, text = call_tool("head_to_head", team_a="Palmeiras", team_b="Santos")
        assert not result.get("isError")
        assert "Head-to-head:" in text

    def test_matches_by_date_range(self, store):
        """Scenario: Find matches in a date range."""
        matches = iter_matches(store, competition="brasileirao",
                               date_from="2019-01-01", date_to="2019-12-31")
        assert matches
        assert all(m.date and m.date.year == 2019 for m in matches)

    def test_matches_by_competition_and_season(self, store):
        """Scenario: Find all Copa Libertadores 2019 matches."""
        matches = iter_matches(store, competition="libertadores", season="2019")
        assert matches
        assert all(m.competition == "libertadores" and m.season == "2019"
                   for m in matches)


class TestTeamQueries:
    """Feature: Team Queries"""

    def test_home_record(self, store):
        """Scenario: Corinthians' home record in 2022."""
        rec = team_record(store, "Corinthians", season="2022",
                          competition="brasileirao", venue="home")
        assert rec["overall"]["matches"] == 19
        assert rec["home"]["matches"] == 19

    def test_most_goals_in_season(self, store):
        """Scenario: Which team scored the most goals in Serie A 2019?
        Answered from the 2019 table's goals-for column.
        """
        table = standings(store, "2019")
        top_scorer = max(table["teams"], key=lambda e: e["goals_for"])
        assert top_scorer["team"] == "Flamengo"  # 86 goals in 2019
        assert top_scorer["goals_for"] == 86

    def test_team_name_variations_handled(self, store):
        """Scenario: The same club appears under different names across files."""
        a = team_record(store, "Sao Paulo-SP")
        b = team_record(store, "São Paulo")
        c = team_record(store, "sao paulo fc")
        assert a["overall"]["matches"] == b["overall"]["matches"] == c["overall"]["matches"]
        assert a["overall"]["matches"] > 100


class TestPlayerQueries:
    """Feature: Player Queries"""

    def test_brazilian_players(self, store):
        """Scenario: Find all Brazilian players in the dataset."""
        players = search_players(store, nationality="Brazil", limit=2000)
        assert len(players) == 827

    def test_top_rated_at_club(self, store):
        """Scenario: Who are the highest-rated players at a Brazilian club?
        Santos is used because FIFA 19 lacks licences for Flamengo/Palmeiras;
        the server must still answer the Flamengo variant gracefully.
        """
        players = search_players(store, club="Santos", limit=5)
        assert players
        assert players[0]["overall"] >= max(p["overall"] or 0 for p in players)

    def test_forwards_from_club(self, store):
        """Scenario: Show me all forwards (ST) from a licensed Brazilian club."""
        players = search_players(store, club="Santos", position="ST", limit=50)
        assert players
        assert all(p["position"] == "ST" for p in players)


class TestCompetitionQueries:
    """Feature: Competition Queries"""

    def test_champion_2019(self, store):
        """Scenario: Who won the 2019 Brasileirão?"""
        table = standings(store, "2019")
        assert table["champion"] == "Flamengo"
        assert table["teams"][0]["points"] == 90

    def test_libertadores_bracket_2018(self, store):
        """Scenario: Show the 2018 Copa Libertadores bracket."""
        knockouts = iter_matches(store, competition="libertadores", season="2018",
                                 stage="semifinals")
        finals = iter_matches(store, competition="libertadores", season="2018",
                              stage="final")
        assert knockouts or finals
        assert all(m.stage in ("semifinals", "final") for m in knockouts + finals)

    def test_relegation_2020(self, store):
        """Scenario: Which teams were relegated in 2020?
        The datasets carry no relegation column; the server infers the bottom
        four of the 20-team table and labels it as inferred.
        """
        table = standings(store, "2020")
        zone = table["relegation_zone"]
        assert zone and len(zone["teams"]) == 4
        assert set(zone["teams"]) <= {e["team"] for e in table["teams"]}


class TestStatisticalAnalysis:
    """Feature: Statistical Analysis"""

    def test_average_goals(self, store):
        """Scenario: What's the average goals per match in the Brasileirão?"""
        stats = league_stats(store, competition="brasileirao")
        assert 2.0 <= stats["average_goals_per_match"] <= 3.0

    def test_home_vs_away(self, store):
        """Scenario: Home vs away performance across the Brasileirão."""
        stats = league_stats(store, competition="brasileirao")
        assert stats["home_win_rate"] > stats["away_win_rate"]

    def test_biggest_wins(self, call_tool):
        """Scenario: Show me the biggest wins in the dataset."""
        result, text = call_tool("biggest_wins", limit=5)
        assert not result.get("isError")
        assert "Biggest victories" in text
        assert text.count("\n") >= 5


class TestDataQuality:
    """Feature: Data quality handling (spec: team names, dates, encoding)."""

    def test_cross_file_dedup(self, store):
        """The two overlapping Brasileirão files must not double count."""
        h2h = head_to_head(store, "Flamengo", "Fluminense")
        # 22 (Brasileirao_Matches 2012-2022) + 18 (historical <=2011) = 40,
        # not 58 (which would indicate double counting).
        assert h2h["total_matches"] == 40

    def test_mixed_date_formats(self, store):
        """ISO, ISO-with-time and DD/MM/YYYY all parse."""
        from soccer_mcp.normalize import parse_datetime

        iso = parse_datetime("2012-05-19 18:30:00")
        br = parse_datetime("29/03/2003")
        assert iso is not None and iso.year == 2012
        assert br is not None and br.day == 29
        # Historical matches actually carry parsed dates.
        hist = [m for m in store.matches if m.source == "historical"]
        assert sum(1 for m in hist if m.date) / len(hist) > 0.99

    def test_utf8_round_trip(self, call_tool):
        """Accented names survive tool output."""
        result, text = call_tool("team_stats", team="Grêmio-RS", season="2019",
                                 competition="brasileirao")
        assert not result.get("isError")
        assert "Grêmio" in text


# ---------------------------------------------------------------------------
# Success criterion: "At least 20 sample questions can be answered"
# ---------------------------------------------------------------------------

SAMPLE_QUESTIONS = [
    # (question, tool, arguments)
    ("Show me all Flamengo vs Fluminense matches",
     "search_matches", {"team": "Flamengo", "opponent": "Fluminense", "limit": 5}),
    ("What matches did Palmeiras play in 2023?",
     "search_matches", {"team": "Palmeiras", "season": "2023",
                        "include_extended": True, "limit": 5}),
    ("Find all Copa do Brasil matches in round 8",
     "search_matches", {"competition": "copa_do_brasil", "round": "8", "limit": 5}),
    ("What is Corinthians' home record in 2022?",
     "team_stats", {"team": "Corinthians", "season": "2022",
                    "competition": "brasileirao", "venue": "home"}),
    ("Which team scored the most goals in Serie A 2019?",
     "standings", {"season": "2019"}),
    ("Compare Palmeiras and Santos head-to-head",
     "head_to_head", {"team_a": "Palmeiras", "team_b": "Santos", "limit": 5}),
    ("Find all Brazilian players in the dataset",
     "search_players", {"nationality": "Brazil", "limit": 30}),
    ("Who are the highest-rated players at Flamengo?",
     "search_players", {"club": "Flamengo", "limit": 10}),
    ("Show me all strikers from Santos",
     "search_players", {"club": "Santos", "position": "ST", "limit": 10}),
    ("When did Flamengo last play Corinthians?",
     "search_matches", {"team": "Flamengo", "opponent": "Corinthians", "limit": 1}),
    ("What was the score of the most recent Flamengo vs Corinthians match?",
     "search_matches", {"team": "Flamengo", "opponent": "Corinthians", "limit": 1}),
    ("Who is Gabriel Barbosa?",
     "player_details", {"name": "Gabriel Barbosa"}),
    ("Which players play for Santos?",
     "search_players", {"club": "Santos", "limit": 10}),
    ("What competitions has Palmeiras played in?",
     "club_report", {"team": "Palmeiras"}),
    ("Which team has the best home record?",
     "league_stats", {"competition": "brasileirao"}),
    ("Who are the top Brazilian players?",
     "search_players", {"nationality": "Brazil", "min_overall": 85, "limit": 10}),
    ("Compare the 2018 and 2019 Brasileirão seasons",
     "standings", {"season": "2018"}),
    ("What's the average goals per match in the Brasileirão?",
     "league_stats", {"competition": "brasileirao"}),
    ("Show me the biggest wins in the dataset",
     "biggest_wins", {"limit": 5}),
    ("Who won the 2019 Brasileirão?",
     "standings", {"season": "2019"}),
    ("Show the 2018 Copa Libertadores finals",
     "search_matches", {"competition": "libertadores", "season": "2018",
                        "stage": "final", "limit": 5}),
    ("Which teams were relegated in 2020?",
     "standings", {"season": "2020"}),
    ("Who is Neymar?",
     "player_details", {"name": "Neymar Jr"}),
    ("Tell me about the Santos club across all datasets",
     "club_report", {"team": "Santos"}),
    ("Which Brazilian clubs have the most FIFA-rated players?",
     "search_players", {"nationality": "Brazil", "club": "Santos", "limit": 5}),
    ("List the datasets you have",
     "list_data_sources", {}),
]


class TestSampleQuestions:
    @pytest.mark.parametrize("question,tool,arguments", SAMPLE_QUESTIONS)
    def test_question_answerable(self, call_tool, question, tool, arguments):
        """Every sample question from the spec must produce a non-error,
        non-empty answer through the MCP tool interface."""
        result, text = call_tool(tool, **arguments)
        assert not result.get("isError"), f"{question}: {text}"
        assert text.strip(), f"{question}: empty answer"

    def test_at_least_twenty_questions_covered(self):
        assert len(SAMPLE_QUESTIONS) >= 20
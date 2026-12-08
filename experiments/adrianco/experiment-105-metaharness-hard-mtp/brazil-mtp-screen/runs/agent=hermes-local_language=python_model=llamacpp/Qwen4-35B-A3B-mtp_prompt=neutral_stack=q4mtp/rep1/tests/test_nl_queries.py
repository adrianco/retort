"""BDD-style tests for the natural-language router.

TASK.md requires that "at least 20 sample questions can be answered".
Each sample question from the specification (plus close variants) is
asserted here: the router must pick the right intent and the answer must
contain the expected facts.
"""

import pytest

from soccer_mcp.nl_query import nl_query
from soccer_mcp.queries import QueryError


def ask(store, question):
    return nl_query(store, question)


class TestSimpleLookups:
    def test_last_meeting(self, store):
        r = ask(store, "When did Flamengo last play Corinthians?")
        assert r["intent"] == "last_match"
        assert r["data"]["found"]
        assert r["data"]["match"]["date"] == "2023-10-08"
        assert "2023-10-08" in r["answer"]

    def test_score_without_context_asks_for_clarification(self, store):
        r = ask(store, "What was the score?")
        assert r["intent"] == "needs_context"
        assert "which match" in r["answer"].lower()

    def test_who_is_gabriel_barbosa(self, store):
        r = ask(store, "Who is Gabriel Barbosa?")
        assert r["intent"] == "player"
        assert r["data"]["player"]["name"] == "Gabriel"

    def test_who_is_neymar(self, store):
        r = ask(store, "Who is Neymar Jr?")
        assert r["intent"] == "player"
        assert r["data"]["player"]["nationality"] == "Brazil"


class TestRelationshipQueries:
    def test_players_for_flamengo(self, store):
        r = ask(store, "Which players play for Flamengo?")
        assert r["intent"] == "players_at_club"
        assert r["data"]["total_matched"] == 0
        assert r["data"]["notes"]  # honest note about the FIFA dataset

    def test_highest_rated_at_flamengo(self, store):
        r = ask(store, "Who are the highest-rated players at Flamengo?")
        assert r["intent"] == "players_at_club"
        assert r["data"]["total_matched"] == 0

    def test_forwards_from_sao_paulo(self, store):
        r = ask(store, "Show me all forwards from São Paulo FC")
        assert r["intent"] == "players_by_position"
        assert r["data"]["total_matched"] == 0
        assert r["data"]["notes"]

    def test_forwards_from_gremio(self, store):
        r = ask(store, "Show me all forwards from Grêmio")
        assert r["intent"] == "players_by_position"
        assert r["data"]["total_matched"] == 6

    def test_derbies_2023(self, store):
        r = ask(store, "Show me all derbies in 2023")
        assert r["intent"] == "derbies"
        assert r["data"]["total_matches"] == 24
        names = " ".join(d["derby"] for d in r["data"]["derbies"])
        assert "Fla-Flu" in names and "Gre-Nal" in names

    def test_named_derby(self, store):
        r = ask(store, "Show me the Gre-Nal matches")
        assert r["intent"] == "derbies"
        assert len(r["data"]["derbies"]) == 1
        assert r["data"]["derbies"][0]["derby"] == "Gre-Nal"

    def test_competitions_of_team(self, store):
        r = ask(store, "What competitions has Palmeiras played in?")
        assert r["intent"] == "team_network"
        comps = r["data"]["competitions"]
        assert "Brasileirão (Série A)" in comps
        assert "Copa do Brasil" in comps


class TestAnalyticalQueries:
    def test_best_home_record(self, store):
        r = ask(store, "Which team has the best home record?")
        assert r["intent"] == "best_home_record"
        rows = r["data"]["rankings"]
        assert rows
        rates = [x["win_rate"] for x in rows]
        assert rates == sorted(rates, reverse=True)

    def test_best_away_record(self, store):
        r = ask(store, "Which team has the best away record?")
        assert r["intent"] == "best_away_record"
        assert r["data"]["rankings"]

    def test_top_brazilian_players(self, store):
        r = ask(store, "Who are the top Brazilian players?")
        assert r["intent"] == "brazilian_players"
        assert r["data"]["total_matched"] == 827
        assert "Neymar" in r["answer"]

    def test_all_brazilian_players_count(self, store):
        r = ask(store, "Find all Brazilian players in the dataset")
        assert r["intent"] == "brazilian_players"
        assert r["data"]["total_matched"] == 827

    def test_compare_seasons(self, store):
        r = ask(store, "Compare the 2018 and 2019 seasons")
        assert r["intent"] == "season_comparison"
        assert r["data"]["season_b"]["champion"] == "Flamengo"

    def test_biggest_wins(self, store):
        r = ask(store, "Show me the biggest wins in the dataset")
        assert r["intent"] == "biggest_wins"
        assert r["data"]["wins"][0]["score"] == "9-1"


class TestMatchAndTeamQuestions:
    def test_flamengo_fluminense_matches(self, store):
        r = ask(store, "Show me all Flamengo vs Fluminense matches")
        assert r["intent"] == "head_to_head"
        assert r["data"]["total_matches"] == 44

    def test_palmeiras_2023_matches(self, store):
        r = ask(store, "What matches did Palmeiras play in 2023?")
        assert r["intent"] == "team_matches"
        assert r["data"]["total_count"] == 43

    def test_copa_do_brasil_finals(self, store):
        r = ask(store, "Find all Copa do Brasil finals")
        assert r["intent"] == "cup_finals"
        assert r["data"]["total_count"] == 14
        assert "2015" in r["answer"]
        assert "Palmeiras" in r["answer"] and "Santos" in r["answer"]

    def test_corinthians_home_record_2022(self, store):
        r = ask(store, "What is Corinthians' home record in 2022?")
        assert r["intent"] == "team_record"
        assert r["data"]["filters"]["venue"] == "home"
        assert r["data"]["filters"]["season"] == 2022
        assert r["data"]["home"]["matches"] >= 15

    def test_most_goals_serie_a_2023(self, store):
        r = ask(store, "Which team scored the most goals in Serie A 2023?")
        assert r["intent"] == "teams_by_goals"
        assert r["data"]["teams"][0]["team"] == "Grêmio"
        assert r["data"]["teams"][0]["goals_scored"] == 63

    def test_compare_palmeiras_santos(self, store):
        r = ask(store, "Compare Palmeiras and Santos head-to-head")
        assert r["intent"] == "head_to_head"
        assert r["data"]["total_matches"] == 41


class TestCompetitionQuestions:
    def test_who_won_2019(self, store):
        r = ask(store, "Who won the 2019 Brasileirão?")
        assert r["intent"] == "champion"
        assert "Flamengo" in r["answer"]
        assert "90" in r["answer"]

    def test_libertadores_2018_bracket(self, store):
        r = ask(store, "Show the 2018 Copa Libertadores bracket")
        assert r["intent"] == "bracket"
        assert r["data"]["total_count"] > 0
        assert "final" in r["answer"]

    def test_relegated_2020(self, store):
        r = ask(store, "Which teams were relegated in 2020?")
        assert r["intent"] == "relegation"
        bottom = [x for x in r["data"]["table"] if x.get("relegation_zone")]
        assert len(bottom) == 4

    def test_average_goals(self, store):
        r = ask(store, "What's the average goals per match in the "
                       "Brasileirão?")
        assert r["intent"] == "averages"
        assert r["data"]["avg_goals_per_match"] == 2.57


class TestRouterBehaviour:
    def test_empty_question_raises(self, store):
        with pytest.raises(QueryError):
            nl_query(store, "   ")

    def test_fallback_offers_guidance(self, store):
        r = ask(store, "Tell me about quantum football theories")
        assert r["intent"] == "fallback"
        assert "dataset_overview" in r["answer"] or "tools" in r["answer"]

    def test_answer_has_structured_data(self, store):
        r = ask(store, "Who won the 2019 Brasileirão?")
        assert "answer" in r and "intent" in r and "data" in r
        assert r["data"]["table"][0]["team"] == "Flamengo"
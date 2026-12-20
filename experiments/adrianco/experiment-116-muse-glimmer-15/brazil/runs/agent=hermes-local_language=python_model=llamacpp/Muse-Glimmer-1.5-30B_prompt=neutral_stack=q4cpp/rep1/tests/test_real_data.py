"""Real-data acceptance tests: all 6 shipped CSVs load and answer queries."""
from pathlib import Path

import pytest

from soccer import SoccerData
from soccer.queries import (answer_question, head_to_head, search_matches,
                            standings, team_stats, top_players)

DATA = Path(__file__).resolve().parents[1] / "data" / "kaggle"


@pytest.fixture(scope="module")
def data():
    return SoccerData(DATA)


def test_all_six_files_loadable(data):
    """Given the shipped data/kaggle When loaded Then all 6 files have rows."""
    assert set(data.file_counts) == {
        "Brasileirao_Matches.csv", "Brazilian_Cup_Matches.csv", "Libertadores_Matches.csv",
        "BR-Football-Dataset.csv", "novo_campeonato_brasileiro.csv", "fifa_data.csv"}
    assert not data.missing_files
    assert data.file_counts["fifa_data.csv"] == 18207
    assert data.file_counts["BR-Football-Dataset.csv"] == 10296
    assert len(data.matches) > 15000


def test_2019_brasileirao_has_one_row_per_team_per_round(data):
    """Given duplicate sources When standings are calculated Then Flamengo has
    exactly 38 matches and 90 points (the known 2019 result)."""
    rows = standings(data, "Brasileirao", 2019)
    assert rows[0]["team_key"] == "flamengo"
    assert rows[0]["matches"] == 38
    assert rows[0]["points"] == 90


def test_head_to_head_flamengo_fluminense(data):
    h2h = head_to_head(data, "Flamengo", "Fluminense")
    assert h2h["total"] >= 40
    assert h2h["a_wins"] + h2h["b_wins"] + h2h["draws"] == h2h["total"]


def test_search_matches_by_team_and_season(data):
    assert len(search_matches(data, team="Palmeiras", season=2023, limit=100)) >= 30
    assert all(m.season == 2023 for m in search_matches(data, team="Palmeiras", season=2023))


def test_team_stats_corinthians_home_2022(data):
    # The Brasileirao file has 81 "NA" (unplayed) scores in 2022, which are
    # skipped; the BR dataset fills in most, so 19 <= home matches <= 22.
    s = team_stats(data, "Corinthians", competition="Brasileirao", season=2022, home_only=True)
    assert 19 <= s["matches"] <= 22
    assert s["wins"] + s["draws"] + s["losses"] == s["matches"]
    assert s["goals_for"] > 0 and 0 <= s["win_rate"] <= 100


def test_top_brazilian_players(data):
    top = top_players(data, nationality="Brazil", limit=1)
    assert top[0].name == "Neymar Jr" and top[0].overall == 92


@pytest.mark.parametrize("question", [
    "Show me all Flamengo vs Fluminense matches",
    "What matches did Palmeiras play in 2023?",
    "Find all Copa do Brasil finals",
    "What is Corinthians' home record in 2022?",
    "Which team scored the most goals in Serie A 2023?",
    "Compare Palmeiras and Santos head-to-head",
    "Who won the 2019 Brasileirao?",
    "Which teams were relegated in 2020?",
    "Show me the biggest wins in the dataset",
    "What's the average goals per match in the Brasileirao?",
    "Which team has the best away record?",
    "Find all Brazilian players in the dataset",
    "Who are the highest-rated players at Flamengo?",
    "When did Flamengo last play Corinthians?",
    "What was the score?",
    "Who is Gabriel Barbosa?",
    "Which players play for Flamengo?",
    "Show me all derbies in 2023",
    "What competitions has Palmeiras played in?",
    "Which team has the best home record?",
    "Who are the top Brazilian players?",
    "Compare the 2018 and 2019 seasons",
])
def test_sample_questions_answered(data, question):
    """Given any of the 20+ sample questions in TASK.md When answered
    Then a non-empty, non-error response is returned."""
    answer = answer_question(data, question)
    assert answer and len(answer) > 20
    assert "Traceback" not in answer

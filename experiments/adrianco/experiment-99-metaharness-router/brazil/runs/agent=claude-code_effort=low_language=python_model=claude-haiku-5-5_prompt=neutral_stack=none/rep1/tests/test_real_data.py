"""Scenarios against the real provided datasets (skipped if data/kaggle is absent)."""

from pathlib import Path

import pytest

from soccer_mcp.dataset import Dataset
from soccer_mcp.nl import ask

DATA_DIR = Path(__file__).resolve().parents[1] / "data" / "kaggle"
pytestmark = pytest.mark.skipif(not DATA_DIR.exists(), reason="real datasets not present")


@pytest.fixture(scope="module")
def real():
    return Dataset.load(DATA_DIR)


def test_given_all_provided_files_when_loaded_then_substantial_match_and_player_counts(real):
    assert len(real.matches) > 15000
    assert len(real.players) > 18000


def test_given_real_data_when_asking_fla_flu_then_matches_found(real):
    matches = real.search_matches(team="Flamengo", opponent="Fluminense")
    assert len(matches) > 20


def test_given_real_data_when_asking_2019_standings_then_champion_is_flamengo(real):
    rows = real.standings("Brasileirão", 2019)
    assert rows[0].team == "Flamengo"
    assert rows[0].points == 90


def test_given_real_data_when_asking_brazilian_players_then_nonempty(real):
    assert len(real.search_players(nationality="Brazil", limit=100)) > 50


def test_given_real_data_when_asking_natural_question_then_answer_returned(real):
    answer = ask(real, "What is Corinthians' home record in 2022?")
    assert "Corinthians record" in answer

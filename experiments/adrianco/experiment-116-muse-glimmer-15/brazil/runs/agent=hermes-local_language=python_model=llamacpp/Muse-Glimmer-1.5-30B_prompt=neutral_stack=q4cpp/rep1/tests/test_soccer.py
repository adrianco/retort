"""BDD-style tests for the Brazilian Soccer MCP server.

Each test is written Given / When / Then in its docstring, per TASK.md.
Synthetic fixtures exercise the query engine deterministically; a second
module (test_real_data.py) checks the shipped Kaggle files end-to-end.
"""
import csv
from pathlib import Path

import pytest

from soccer import SoccerData
from soccer.data import load_brasileirao, load_historical, load_players
from soccer.normalize import display_team, fold, normalize_team, parse_date
from soccer.queries import (answer_question, best_records, biggest_wins,
                            competition_averages, competitions_for_team,
                            derbies, head_to_head, last_match, search_matches,
                            search_players, standings, team_stats, top_players)


def _write_csv(path: Path, header, rows):
    with open(path, "w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=header)
        w.writeheader()
        w.writerows(rows)


@pytest.fixture()
def mini_data(tmp_path):
    """Given a tiny two-file dataset with known results."""
    _write_csv(tmp_path / "Brasileirao_Matches.csv",
               ["datetime", "home_team", "home_team_state", "away_team", "away_team_state",
                "home_goal", "away_goal", "season", "round"],
               [{"datetime": "2023-01-01 18:00:00", "home_team": "Flamengo-RJ", "home_team_state": "RJ",
                 "away_team": "Fluminense-RJ", "away_team_state": "RJ", "home_goal": "2", "away_goal": "1", "season": "2023", "round": "1"},
                {"datetime": "2023-01-08 18:00:00", "home_team": "Fluminense-RJ", "home_team_state": "RJ",
                 "away_team": "Flamengo-RJ", "away_team_state": "RJ", "home_goal": "0", "away_goal": "0", "season": "2023", "round": "2"},
                {"datetime": "2023-01-15 18:00:00", "home_team": "Palmeiras-SP", "home_team_state": "SP",
                 "away_team": "Flamengo-RJ", "away_team_state": "RJ", "home_goal": "1", "away_goal": "3", "season": "2023", "round": "3"}])
    _write_csv(tmp_path / "fifa_data.csv",
               ["ID", "Name", "Age", "Nationality", "Overall", "Potential", "Club", "Position", "Jersey Number"],
               [{"ID": "1", "Name": "Gabigol", "Age": "28", "Nationality": "Brazil", "Overall": "82", "Potential": "84", "Club": "Flamengo", "Position": "ST", "Jersey Number": "9"},
                {"ID": "2", "Name": "Neymar Jr", "Age": "31", "Nationality": "Brazil", "Overall": "92", "Potential": "93", "Club": "Paris Saint-Germain", "Position": "LW", "Jersey Number": "10"},
                {"ID": "3", "Name": "Cristiano Ronaldo", "Age": "38", "Nationality": "Portugal", "Overall": "91", "Potential": "91", "Club": "Al Nassr", "Position": "ST", "Jersey Number": "7"}])
    return SoccerData(tmp_path)


# --- Normalization -------------------------------------------------------

def test_state_suffix_and_full_name_normalize_the_same():
    """Given 'Palmeiras-SP' and 'palmeiras'
    When normalized Then both are the same canonical key."""
    assert normalize_team("Palmeiras-SP") == normalize_team("palmeiras") == "palmeiras"
    assert normalize_team("Sport Club Corinthians Paulista") == "corinthians"
    assert normalize_team("São Paulo") == normalize_team("Sao Paulo") == "sao paulo"
    assert normalize_team("Grêmio") == "gremio"
    assert normalize_team("Atlético-PR") == normalize_team("Athletico Paranaense") == "atletico-pr"
    assert normalize_team("Atlético-MG") == "atletico-mg"
    assert normalize_team("Botafogo RJ") == normalize_team("Botafogo") == "botafogo"
    assert normalize_team("Vasco da Gama") == "vasco"
    assert normalize_team("Nacional (URU)") == "nacional"


def test_parse_date_formats():
    """Given ISO, ISO+time and DD/MM/YYYY dates When parsed Then all give dates."""
    assert str(parse_date("2023-09-24")) == "2023-09-24"
    assert str(parse_date("2012-05-19 18:30:00")) == "2012-05-19"
    assert str(parse_date("29/03/2003")) == "2003-03-29"
    assert parse_date("not-a-date") is None


def test_display_team_strips_suffixes():
    assert display_team("Palmeiras-SP") == "Palmeiras"
    assert display_team("Athletico Paranaense") == "Athletico Paranaense"


# --- Loaders -------------------------------------------------------------

def test_loaders_accept_each_file_format(tmp_path):
    _write_csv(tmp_path / "novo.csv", ["ID", "Data", "Ano", "Rodada", "Equipe_mandante",
               "Equipe_visitante", "Gols_mandante", "Gols_visitante", "Mandante_UF", "Visitante_UF",
               "Vencedor", "Arena", "OBS"],
               [{"ID": "1", "Data": "29/03/2003", "Ano": "2003", "Rodada": "1",
                 "Equipe_mandante": "Guarani", "Equipe_visitante": "Vasco", "Gols_mandante": "4",
                 "Gols_visitante": "2", "Mandante_UF": "SP", "Visitante_UF": "RJ", "Vencedor": "Mandante",
                 "Arena": "Brinco de Ouro", "OBS": ""}])
    ms = load_historical(tmp_path / "novo.csv")
    assert len(ms) == 1 and ms[0].season == 2003 and ms[0].home_goal == 4 and ms[0].stadium == "Brinco de Ouro"


def test_missing_files_do_not_crash(tmp_path):
    """Given an empty directory When loading Then no matches and all files reported missing."""
    d = SoccerData(tmp_path)
    assert d.matches == [] and d.players == [] and len(d.missing_files) == 6


# --- Match / team queries -------------------------------------------------

def test_find_matches_between_two_teams(mini_data):
    """Given the match data is loaded When I search for Flamengo vs Fluminense
    Then I should receive matches with date, scores and competition."""
    h2h = head_to_head(mini_data, "Flamengo", "Fluminense")
    assert h2h["total"] == 2 and h2h["a_wins"] == 1 and h2h["draws"] == 1
    assert all(m.competition == "Brasileirao" and m.date for m in h2h["matches"])


def test_search_by_team_season_and_date_range(mini_data):
    assert len(search_matches(mini_data, team="Palmeiras-SP", season=2023)) == 1
    assert len(search_matches(mini_data, team="Flamengo", start="2023-01-08", end="2023-01-31")) == 2
    assert len(search_matches(mini_data, team="Flamengo", start="08/01/2023")) == 2


def test_team_statistics_home_only(mini_data):
    """Given matches When I request Palmeiras' home record Then wins/draws/losses and goals match."""
    s = team_stats(mini_data, "Palmeiras", home_only=True)
    assert (s["matches"], s["wins"], s["losses"], s["goals_for"], s["goals_against"]) == (1, 0, 1, 1, 3)
    assert team_stats(mini_data, "Flamengo", home_only=True)["wins"] == 1


def test_standings_calculated_from_results(mini_data):
    """Given 2023 results When standings are requested Then Flamengo leads on 4 points."""
    rows = standings(mini_data, "Brasileirao", 2023)
    assert rows[0]["team_key"] == "flamengo" and rows[0]["points"] == 7  # 2 wins + 1 draw
    assert rows[0]["position"] == 1


def test_last_match_biggest_wins_and_averages(mini_data):
    m = last_match(mini_data, "Flamengo", "Fluminense")
    assert m and m.date.isoformat() == "2023-01-08"
    assert biggest_wins(mini_data, limit=1)[0].margin == 2
    avg = competition_averages(mini_data)
    assert avg["matches"] == 3 and avg["avg_goals_per_match"] == 2.33


def test_best_records_and_derbies(mini_data):
    assert best_records(mini_data, venue="home", min_matches=1)[0]["team_key"] == "flamengo"
    assert len(derbies(mini_data, season=2023)) == 2  # two Fla-Flu meetings


def test_competitions_for_team(mini_data):
    assert competitions_for_team(mini_data, "Flamengo")["competitions"] == {"Brasileirao": 3}


# --- Players ---------------------------------------------------------------

def test_search_and_top_players(mini_data):
    assert [p.name for p in top_players(mini_data, nationality="Brazil", limit=1)] == ["Neymar Jr"]
    assert search_players(mini_data, name="gabigol")[0].club == "Flamengo"
    assert len(search_players(mini_data, position_group="forward")) == 3  # ST, LW, ST
    assert search_players(mini_data, min_overall=90)[0].name == "Neymar Jr"


# --- Natural language -------------------------------------------------------

@pytest.mark.parametrize("question,needle", [
    ("Flamengo vs Fluminense", "head-to-head"),
    ("Who won the 2023 Brasileirao?", "Flamengo"),
    ("What is Flamengo's home record in 2023?", "home record"),
    ("When did Flamengo last play Fluminense?", "Most recent"),
    ("Top Brazilian players", "Neymar Jr"),
    ("Who is Gabigol?", "Gabigol"),
    ("What is the average goals per match in the Brasileirao?", "Average goals per match"),
])
def test_answer_question(mini_data, question, needle):
    """Given a sample question from TASK.md When answered Then the expected content appears."""
    assert needle in answer_question(mini_data, question)

"""BDD-style tests: Given/When/Then scenarios from TASK.md.

Integration tests use the real data/kaggle CSVs (loaded once, module
scope). Unit tests for normalization use synthetic inputs.
"""
import json
import subprocess
import sys
from datetime import date

import pytest

from soccer import SoccerStore, get_default_store
from soccer.mcp_server import call_tool, handle_request
from soccer.normalize import parse_date, team_key, team_matches
from soccer.tools import ask


@pytest.fixture(scope="module")
def store():
    return get_default_store()


# --- Given/When/Then: match queries -------------------------------------

def test_head_to_head_flamengo_fluminense(store):
    # Given the match data is loaded
    # When I search for matches between "Flamengo" and "Fluminense"
    result = store.head_to_head("Flamengo", "Fluminense")
    # Then I should receive a list of matches
    assert result["matches"] >= 20
    assert result["team_a_wins"] + result["team_b_wins"] + result["draws"] == result["matches"]
    # And each match should have date, scores, and competition
    for m in result["matches_list"]:
        assert m["date"] and m["home_goals"] is not None and m["away_goals"] is not None
        assert m["competition"]


def test_team_statistics_palmeiras_2023(store):
    # Given the match data is loaded
    # When I request statistics for "Palmeiras" in season "2023"
    stats = store.team_statistics("Palmeiras", season=2023)
    # Then I should receive wins, losses, draws, and goals
    assert stats["matches"] > 0
    assert stats["wins"] + stats["draws"] + stats["losses"] == stats["matches"]
    assert stats["goals_for"] > 0 and stats["win_rate"] >= 0


def test_search_matches_by_competition_and_season(store):
    rows = store.search_matches(competition="Copa do Brasil", season=2023, limit=10)
    assert rows and all(r["competition"] == "Copa do Brasil" and r["season"] == 2023 for r in rows)


def test_search_matches_libertadores_final(store):
    rows = store.search_matches(competition="Libertadores", stage="final", limit=10)
    assert rows and all(r["stage"] == "final" for r in rows)


def test_search_matches_date_range(store):
    rows = store.search_matches(team="Flamengo", date_from="2023-01-01", date_to="2023-12-31", limit=0)
    assert rows and all("2023-01-01" <= r["date"] <= "2023-12-31" for r in rows)


def test_last_match_between(store):
    last = store.last_match_between("Flamengo", "Corinthians")
    assert last is not None
    assert last["date"] >= "2012-01-01"  # data starts 2012


# --- Team / competition queries -----------------------------------------

def test_standings_2019_champion_is_flamengo_90_points(store):
    # The exact example in TASK.md.
    table = store.standings(season=2019, competition="Brasileirão Serie A", limit=3)
    assert table["matches"] == 380
    assert "Flamengo" in table["standings"][0]["team"]
    assert table["standings"][0]["points"] == 90
    assert table["standings"][0]["wins"] == 28


def test_corinthians_home_record_2022(store):
    stats = store.team_statistics("Corinthians", season=2022, home_only=True)
    assert stats["matches"] > 0
    assert stats["wins"] + stats["draws"] + stats["losses"] == stats["matches"]


def test_biggest_wins_sorted_by_margin(store):
    wins = store.biggest_wins(limit=5)
    margins = [abs(w["home_goals"] - w["away_goals"]) for w in wins]
    assert margins == sorted(margins, reverse=True)
    assert margins[0] >= 5


def test_competition_statistics_average_goals(store):
    st = store.competition_statistics(competition="Brasileirão Serie A", season=2019)
    assert st["matches"] == 380
    assert 1.5 < st["average_goals_per_match"] < 3.5
    assert st["home_wins"] + st["away_wins"] + st["draws"] == 380


def test_top_scoring_team_2019(store):
    top = store.top_scoring_team(season=2019, competition="Brasileirão Serie A")
    assert "Flamengo" in top["team"] and top["goals"] == 86


def test_competitions_for_team(store):
    result = store.competitions_for_team("Palmeiras")
    names = {c["competition"] for c in result["competitions"]}
    assert "Brasileirão Serie A" in names


def test_derbies_2023(store):
    rows = store.derbies(season=2023, limit=10)
    assert rows and all("derby" in r for r in rows)


def test_compare_seasons(store):
    cmp = store.compare_seasons(2018, 2019)
    assert cmp["season_a"]["matches"] == 380 and cmp["season_b"]["matches"] == 380


def test_dataset_summary_covers_all_six_files(store):
    summary = store.dataset_summary()
    assert summary["players_loaded"] == 18207
    assert set(summary["files"]) == {
        "Brasileirao_Matches.csv", "Brazilian_Cup_Matches.csv", "Libertadores_Matches.csv",
        "novo_campeonato_brasileiro.csv", "BR-Football-Dataset.csv", "fifa_data.csv"}


# --- Player queries ------------------------------------------------------

def test_top_brazilian_players(store):
    rows = store.top_players(nationality="Brazil", limit=5)
    assert rows and all(p["nationality"] == "Brazil" for p in rows)
    assert rows[0]["name"] == "Neymar Jr" and rows[0]["overall"] == 92
    assert [p["overall"] for p in rows] == sorted((p["overall"] for p in rows), reverse=True)


def test_search_players_by_name(store):
    hits = store.search_players(name="Neymar")
    assert hits and hits[0]["name"] == "Neymar Jr"


def test_search_players_brazilian_count(store):
    assert len(store.search_players(nationality="Brazil", limit=0)) == 827


def test_players_by_club_forward_filter(store):
    # Cross-file: FIFA club search with a position filter.
    rows = store.players_by_club("Real Madrid", position="ST", limit=10)
    assert rows and all(p["club"] == "Real Madrid" and p["position"] == "ST" for p in rows)


# --- Normalization (unit) -------------------------------------------------

@pytest.mark.parametrize("name,expected", [
    ("Palmeiras-SP", "palmeiras"), ("São Paulo", "sao paulo"),
    ("Sport Club Corinthians Paulista", "corinthians"),
    ("Atletico-MG", "atletico mineiro"), ("Atlético Mineiro", "atletico mineiro"),
    ("Athletico-PR", "atletico paranaense"), ("Nacional (URU)", "nacional"),
    ("Vasco Da Gama", "vasco"), ("América - MG", "america"),
    ("Grêmio", "gremio"),
])
def test_team_key(name, expected):
    assert team_key(name) == expected


def test_team_matches_tolerates_variants():
    assert team_matches("São Paulo", "Sao Paulo-SP")
    assert team_matches("Palmeiras", "Palmeiras-SP")
    assert team_matches("Atlético Mineiro", "Atletico-MG")
    assert not team_matches("Palmeiras", "Flamengo")


def test_parse_date_formats():
    assert parse_date("2023-09-24") == date(2023, 9, 24)
    assert parse_date("2012-05-19 18:30:00") == date(2012, 5, 19)
    assert parse_date("29/03/2003") == date(2003, 3, 29)
    assert parse_date("not a date") is None


# --- Natural-language ask() ----------------------------------------------

@pytest.mark.parametrize("question,needle", [
    ("Show me all Flamengo vs Fluminense matches", "Head-to-head"),
    ("What is Corinthians home record in 2022?", "Corinthians"),
    ("Who won the 2019 Brasileirão?", "Flamengo"),
    ("Who are the highest-rated Brazilian players?", "Neymar"),
    ("What was the average goals per match in the Brasileirão?", "Average goals per match"),
    ("Show me the biggest wins", "Biggest victories"),
    ("When did Flamengo last play Corinthians?", "Flamengo"),
    ("Which team scored the most goals in Serie A 2019?", "Flamengo"),
    ("Show me all derbies in 2023", "Derbies"),
    ("Compare the 2018 and 2019 seasons", "2018"),
    ("Find all Brazilian players in the dataset", "Neymar"),
    ("What matches did Palmeiras play in 2023?", "Palmeiras"),
    ("Which competitions has Palmeiras played in?", "Palmeiras"),
])
def test_ask_sample_questions(store, question, needle):
    assert needle in ask(store, question)


# --- MCP protocol ----------------------------------------------------------

def test_mcp_initialize_and_tools_list(store):
    init = handle_request({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                           "params": {"protocolVersion": "2024-11-05"}}, store=store)
    assert init["result"]["serverInfo"]["name"] == "brazilian-soccer-mcp"
    listing = handle_request({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}, store=store)
    names = {t["name"] for t in listing["result"]["tools"]}
    assert {"search_matches", "head_to_head", "standings", "search_players", "ask"} <= names


def test_mcp_tools_call_roundtrip(store):
    resp = handle_request({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                           "params": {"name": "standings", "arguments": {"season": 2019, "limit": 1}}},
                          store=store)
    payload = json.loads(resp["result"]["content"][0]["text"])
    assert payload["standings"][0]["points"] == 90


def test_mcp_unknown_tool_is_error_not_crash(store):
    resp = handle_request({"jsonrpc": "2.0", "id": 4, "method": "tools/call",
                           "params": {"name": "nope", "arguments": {}}}, store=store)
    assert "error" in resp


def test_mcp_server_stdio_smoke():
    proc = subprocess.run(
        [sys.executable, "-m", "soccer", "serve"], input=(
            '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}\n'
            '{"jsonrpc":"2.0","method":"notifications/initialized"}\n'
            '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"dataset_summary","arguments":{}}}\n'),
        capture_output=True, text=True, timeout=60)
    assert proc.returncode == 0, proc.stderr
    lines = [json.loads(line) for line in proc.stdout.strip().splitlines()]
    assert len(lines) == 2  # notification gets no response
    assert lines[1]["result"]["content"][0]["type"] == "text"

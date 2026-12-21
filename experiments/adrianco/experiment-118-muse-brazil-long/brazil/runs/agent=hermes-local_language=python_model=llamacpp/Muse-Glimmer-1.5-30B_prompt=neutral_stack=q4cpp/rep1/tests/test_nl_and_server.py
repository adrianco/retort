"""Feature: Natural-language questions and the MCP tool layer

Scenario: At least 20 sample questions can be answered
Scenario: MCP tools dispatch through call_tool
Scenario: Unknown tools and questions fail gracefully
"""
import pytest

from brazil_soccer.nl import answer_question
from brazil_soccer.server import call_tool, run_stdio_fallback, tool_schemas

# (question, expected intent) — one row per spec sample question, plus extras.
QUESTIONS = [
    ("When did Flamengo last play Corinthians?", "last_match"),
    ("What was the score?", "help"),  # follow-up without context: honest fallback
    ("Who is Neymar Jr?", "player_by_name"),
    ("Which players play for Grêmio?", "players_by_club"),
    ("What competitions has Palmeiras played in?", "team_competitions"),
    ("Which team has the best home record?", "best_record"),
    ("Who are the top Brazilian players?", "top_brazilian_players"),
    ("Compare the 2018 and 2019 Brasileirão seasons", "season_comparison"),
    ("Show me all Flamengo vs Fluminense matches", "head_to_head"),
    ("What matches did Palmeiras play in 2023?", "team_matches"),
    ("What is Corinthians' home record in 2022?", "team_stats"),
    ("Compare Palmeiras and Santos head-to-head", "head_to_head"),
    ("Who won the 2019 Brasileirão?", "standings"),
    ("Which teams were relegated in 2020?", "relegated"),
    ("Which team scored the most goals in Serie A 2023?", "most_goals"),
    ("What's the average goals per match in the Brasileirão?", "competition_stats"),
    ("Show me the biggest wins in the dataset", "biggest_wins"),
    ("Find all Copa do Brasil finals", "finals"),
    ("Show me all derbies in 2023", "derbies"),
    ("Find all Brazilian players", "top_brazilian_players"),
    ("Who are the highest-rated players at Grêmio?", "players_by_club"),
    ("Show me all forwards from Grêmio", "players_by_position"),
]


@pytest.mark.parametrize("question,intent", QUESTIONS)
def test_sample_questions(data, question, intent):
    result = answer_question(data, question)
    assert result["intent"] == intent, question
    assert result["answer"].strip()


def test_unknown_question_returns_help(data):
    assert answer_question(data, "What is the weather in São Paulo?")["intent"] == "help"
    assert answer_question(data, "")["intent"] == "help"


def test_answer_quality(data):
    # Flamengo's last match vs Corinthians is a real, checkable fixture.
    assert "2023-10-08" in answer_question(data, "When did Flamengo last play Corinthians?")["answer"]
    assert "Flamengo" in answer_question(data, "Who won the 2019 Brasileirão?")["answer"]
    assert "Neymar Jr" in answer_question(data, "Who are the top Brazilian players?")["answer"]


def test_mcp_tools_dispatch(data):
    assert call_tool(data, "dataset_info")["match_count"] == len(data.matches)
    h2h = call_tool(data, "head_to_head", {"team_a": "Flamengo", "team_b": "Fluminense"})
    assert h2h["wins_a"] + h2h["wins_b"] + h2h["draws"] > 20
    assert call_tool(data, "answer_question", {"question": "Who won the 2019 Brasileirão?"})["answer"]


def test_tool_schemas_cover_all_tools(data):
    names = {t["name"] for t in tool_schemas()}
    assert {"search_matches", "head_to_head", "team_stats", "standings",
            "search_players", "answer_question", "dataset_info"} <= names
    for schema in tool_schemas():
        assert schema["inputSchema"]["type"] == "object"


def test_unknown_tool_raises(data):
    with pytest.raises(KeyError):
        call_tool(data, "no_such_tool")


def test_stdio_fallback_protocol(data, monkeypatch, capsys):
    import io, json
    requests = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2024-11-05"}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
        {"jsonrpc": "2.0", "id": 3, "method": "tools/call",
         "params": {"name": "answer_question", "arguments": {"question": "Who won the 2019 Brasileirão?"}}},
        {"jsonrpc": "2.0", "id": 4, "method": "nope"},
    ]
    monkeypatch.setattr("sys.stdin", io.StringIO("\n".join(json.dumps(r) for r in requests)))
    run_stdio_fallback(data)
    responses = [json.loads(line) for line in capsys.readouterr().out.splitlines()]
    assert responses[0]["result"]["serverInfo"]["name"] == "brazilian-soccer"
    assert len(responses[1]["result"]["tools"]) >= 10
    assert "Flamengo" in responses[2]["result"]["content"][0]["text"]
    assert responses[3]["error"]["code"] == -32601

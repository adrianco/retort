"""Scenarios: the MCP server speaks JSON-RPC and answers tool calls."""

import io
import json

from soccer_mcp.server import TOOLS, handle_message, serve


def _call(ds, method, params=None, req_id=1):
    message = {"jsonrpc": "2.0", "id": req_id, "method": method}
    if params is not None:
        message["params"] = params
    return handle_message(ds, message)


def _text(response):
    return response["result"]["content"][0]["text"]


def test_given_initialize_when_requested_then_tools_capability_advertised(ds):
    response = _call(ds, "initialize", {"protocolVersion": "2024-11-05"})
    assert response["result"]["capabilities"] == {"tools": {}}
    assert response["result"]["serverInfo"]["name"] == "brazilian-soccer-mcp"


def test_given_tools_list_when_requested_then_every_tool_has_schema(ds):
    names = {t["name"] for t in _call(ds, "tools/list")["result"]["tools"]}
    assert {"ask", "search_matches", "team_record", "head_to_head", "standings",
            "search_players", "rank_teams"} <= names
    for tool in TOOLS:
        assert tool["inputSchema"]["type"] == "object"


def test_given_notification_when_received_then_no_response(ds):
    assert handle_message(ds, {"jsonrpc": "2.0", "method": "notifications/initialized"}) is None


def test_given_unknown_method_when_received_then_method_not_found_error(ds):
    response = _call(ds, "resources/list")
    assert response["error"]["code"] == -32601


def test_given_ask_tool_when_called_then_answer_returned(ds):
    response = _call(ds, "tools/call", {"name": "ask", "arguments": {"question": "Who won the 2019 Brasileirão?"}})
    assert response["result"]["isError"] is False
    assert _text(response).startswith("Flamengo won the 2019 Brasileirão")


def test_given_standings_tool_when_called_then_table_returned(ds):
    response = _call(ds, "tools/call", {"name": "standings",
                                        "arguments": {"competition": "Brasileirão", "season": 2019}})
    assert "1. Flamengo - 6 pts" in _text(response)


def test_given_string_integer_argument_when_called_then_coerced(ds):
    response = _call(ds, "tools/call", {"name": "team_record",
                                        "arguments": {"team": "Corinthians", "season": "2022",
                                                      "venue": "home"}})
    assert "Matches: 3" in _text(response)


def test_given_invalid_date_when_called_then_tool_error_not_exception(ds):
    response = _call(ds, "tools/call", {"name": "search_matches",
                                        "arguments": {"team": "Flamengo", "start_date": "yesterday"}})
    assert response["result"]["isError"] is True
    assert "Unrecognised date" in _text(response)


def test_given_unknown_team_when_called_then_tool_error(ds):
    response = _call(ds, "tools/call", {"name": "team_record", "arguments": {"team": "Nope FC"}})
    assert response["result"]["isError"] is True


def test_given_missing_required_argument_when_called_then_tool_error(ds):
    response = _call(ds, "tools/call", {"name": "head_to_head", "arguments": {"team_a": "Flamengo"}})
    assert response["result"]["isError"] is True


def test_given_unknown_tool_when_called_then_tool_error(ds):
    response = _call(ds, "tools/call", {"name": "drop_tables", "arguments": {}})
    assert response["result"]["isError"] is True


def test_given_stdio_session_when_run_then_one_json_line_per_request(ds):
    requests = "\n".join([
        json.dumps({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
        json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        "not json",
        json.dumps({"jsonrpc": "2.0", "id": 2, "method": "ping"}),
    ]) + "\n"
    out = io.StringIO()
    serve(ds, stdin=io.StringIO(requests), stdout=out)
    lines = [json.loads(line) for line in out.getvalue().splitlines()]
    assert [line.get("id") for line in lines] == [1, None, 2]
    assert lines[1]["error"]["code"] == -32700
    assert lines[2]["result"] == {}

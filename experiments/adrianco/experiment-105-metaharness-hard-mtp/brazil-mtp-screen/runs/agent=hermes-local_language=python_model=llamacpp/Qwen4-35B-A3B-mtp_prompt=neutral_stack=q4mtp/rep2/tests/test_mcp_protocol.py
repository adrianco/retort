"""Tests for the MCP protocol layer: handshake, tool dispatch, errors,
resources, the stdio loop, and an end-to-end subprocess session."""

import json
import subprocess
import sys
import time
from io import StringIO
from pathlib import Path

import pytest

from soccer_mcp.mcp import (
    INVALID_PARAMS,
    INVALID_REQUEST,
    METHOD_NOT_FOUND,
    PARSE_ERROR,
    MCPServer,
    ToolError,
)

ROOT = Path(__file__).resolve().parents[1]

EXPECTED_TOOLS = {
    "list_data_sources",
    "search_matches",
    "head_to_head",
    "team_stats",
    "standings",
    "league_stats",
    "biggest_wins",
    "search_players",
    "player_details",
    "club_report",
    "graph_query",
    "graph_summary",
}


def request(method, params=None, id=1):
    msg = {"jsonrpc": "2.0", "id": id, "method": method}
    if params is not None:
        msg["params"] = params
    return msg


class TestHandshake:
    def test_initialize(self, mcp_server):
        resp = mcp_server.handle_message(request("initialize", {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "pytest", "version": "0"},
        }))
        result = resp["result"]
        assert result["protocolVersion"] == "2024-11-05"
        assert "tools" in result["capabilities"]
        assert result["serverInfo"]["name"] == "brazilian-soccer-mcp"
        assert result["serverInfo"]["version"]

    def test_initialize_unsupported_version_falls_back(self, mcp_server):
        resp = mcp_server.handle_message(request(
            "initialize", {"protocolVersion": "1999-01-01"}))
        assert resp["result"]["protocolVersion"] == "2024-11-05"

    def test_ping(self, mcp_server):
        assert mcp_server.handle_message(request("ping"))["result"] == {}

    def test_notification_gets_no_response(self, mcp_server):
        assert mcp_server.handle_message(
            {"jsonrpc": "2.0", "method": "notifications/initialized"}) is None


class TestToolsList:
    def test_all_tools_present_with_schemas(self, mcp_server):
        resp = mcp_server.handle_message(request("tools/list"))
        tools = resp["result"]["tools"]
        assert {t["name"] for t in tools} == EXPECTED_TOOLS
        for tool in tools:
            assert tool["description"]
            assert isinstance(tool["inputSchema"], dict)
            assert tool["inputSchema"].get("type") == "object"


class TestToolsCall:
    def test_search_matches(self, call_tool):
        result, text = call_tool("search_matches", team="Flamengo", limit=5)
        assert not result.get("isError")
        assert "Flamengo" in text
        assert text.count("\n- ") <= 6

    def test_standings(self, call_tool):
        result, text = call_tool("standings", season="2019")
        assert not result.get("isError")
        assert "Flamengo" in text
        assert "Champion" in text
        assert "90 pts" in text

    def test_head_to_head(self, call_tool):
        result, text = call_tool("head_to_head", team_a="Flamengo",
                                 team_b="Fluminense", limit=3)
        assert not result.get("isError")
        assert "40 meetings" in text
        assert "Head-to-head:" in text

    def test_team_stats(self, call_tool):
        result, text = call_tool("team_stats", team="Corinthians", season="2022",
                                 competition="brasileirao", venue="home")
        assert not result.get("isError")
        assert "Wins:" in text
        assert "Matches: 19" in text

    def test_search_players(self, call_tool):
        result, text = call_tool("search_players", nationality="Brazil",
                                 min_overall=90, limit=5)
        assert not result.get("isError")
        assert "Neymar Jr" in text

    def test_player_details_not_found_is_graceful(self, call_tool):
        result, text = call_tool("player_details", name="Gabriel Barbosa")
        assert not result.get("isError")
        assert "No player found" in text
        assert "Gabriel Jesus" in text  # suggestions offered

    def test_club_report(self, call_tool):
        result, text = call_tool("club_report", team="Santos")
        assert not result.get("isError")
        assert "cross-file" in text.lower()
        assert "FIFA-database players" in text

    def test_graph_tools(self, call_tool):
        result, text = call_tool("graph_summary")
        assert not result.get("isError")
        assert "Nodes:" in text
        result, text = call_tool("graph_query", subject="Flamengo",
                                 predicate="PLAYS_IN", limit=5)
        assert not result.get("isError")
        assert "PLAYS_IN" in text

    def test_list_data_sources(self, call_tool):
        result, text = call_tool("list_data_sources")
        assert not result.get("isError")
        for fname in ("Brasileirao_Matches.csv", "fifa_data.csv",
                      "novo_campeonato_brasileiro.csv"):
            assert fname in text

    def test_tool_error_is_reported_not_raised(self, call_tool):
        # Same team twice -> graceful isError result, not a protocol error.
        result, text = call_tool("head_to_head", team_a="Flamengo", team_b="Flamengo")
        assert result.get("isError") is True
        assert text.startswith("Error:")

    def test_invalid_argument_type(self, call_tool):
        result, text = call_tool("search_matches", limit="abc")
        assert result.get("isError") is True

    def test_unknown_tool(self, mcp_server):
        resp = mcp_server.handle_message(request(
            "tools/call", {"name": "no_such_tool", "arguments": {}}))
        assert resp["error"]["code"] == INVALID_PARAMS

    def test_graph_query_requires_filter(self, call_tool):
        result, text = call_tool("graph_query")
        assert result.get("isError") is True


class TestProtocolErrors:
    def test_unknown_method(self, mcp_server):
        resp = mcp_server.handle_message(request("bogus/method"))
        assert resp["error"]["code"] == METHOD_NOT_FOUND

    def test_missing_jsonrpc_field(self, mcp_server):
        resp = mcp_server.handle_message({"id": 1, "method": "ping"})
        assert resp["error"]["code"] == INVALID_REQUEST

    def test_batch(self, mcp_server):
        resp = mcp_server.handle_message([request("ping", id=1),
                                          request("tools/list", id=2)])
        assert isinstance(resp, list)
        assert len(resp) == 2
        assert resp[0]["result"] == {}
        assert "tools" in resp[1]["result"]

    def test_batch_with_notification(self, mcp_server):
        resp = mcp_server.handle_message([
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
            request("ping", id=7),
        ])
        assert len(resp) == 1
        assert resp[0]["id"] == 7


class TestResources:
    def test_resources_listed(self, mcp_server):
        resp = mcp_server.handle_message(request("resources/list"))
        uris = [r["uri"] for r in resp["result"]["resources"]]
        assert len(uris) == 6
        assert any("Brasileirao_Matches.csv" in u for u in uris)
        assert any("fifa_data.csv" in u for u in uris)

    def test_resource_read(self, mcp_server, store):
        uri = f"file://{store.data_dir / 'Brasileirao_Matches.csv'}"
        resp = mcp_server.handle_message(request("resources/read", {"uri": uri}))
        content = resp["result"]["contents"][0]
        assert content["uri"] == uri
        assert content["mimeType"] == "text/csv"
        assert "home_team" in content["text"].splitlines()[0]

    def test_resource_read_unknown(self, mcp_server):
        resp = mcp_server.handle_message(request(
            "resources/read", {"uri": "file:///nope.csv"}))
        assert resp["error"]["code"] == INVALID_PARAMS


class TestStdioLoop:
    def test_serve_stdio_processes_lines(self):
        server = MCPServer("test", "0.0.0")
        server.add_tool("echo", "echo", {"type": "object"},
                        lambda args: f"echo:{args.get('msg', '')}")
        stdin_text = (
            "\n"  # blank line ignored
            "not json at all\n"  # parse error
            + json.dumps(request("initialize", {"protocolVersion": "2024-11-05"})) + "\n"
            + json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n"
            + json.dumps(request("tools/call", {"name": "echo",
                                                "arguments": {"msg": "hi"}})) + "\n"
        )
        out = StringIO()
        server.serve_stdio(StringIO(stdin_text), out)
        lines = [json.loads(line) for line in out.getvalue().splitlines() if line.strip()]
        assert len(lines) == 3  # parse error + initialize + tool call
        assert lines[0]["error"]["code"] == PARSE_ERROR
        assert lines[1]["result"]["protocolVersion"] == "2024-11-05"
        assert lines[2]["result"]["content"][0]["text"] == "echo:hi"

    def test_tool_error_in_stdio(self):
        server = MCPServer("test", "0.0.0")

        def boom(args):
            raise ToolError("kaboom")

        server.add_tool("boom", "boom", {"type": "object"}, boom)
        stdin_text = json.dumps(request(
            "tools/call", {"name": "boom", "arguments": {}})) + "\n"
        out = StringIO()
        server.serve_stdio(StringIO(stdin_text), out)
        resp = json.loads(out.getvalue())
        assert resp["result"]["isError"] is True
        assert "kaboom" in resp["result"]["content"][0]["text"]


class TestSubprocessEndToEnd:
    """Run `python -m soccer_mcp` as a real stdio server."""

    def test_full_session(self, tmp_path):
        proc = subprocess.Popen(
            [sys.executable, "-m", "soccer_mcp"],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            text=True, cwd=str(ROOT),
        )
        assert proc.stdin is not None and proc.stdout is not None
        stdin, stdout = proc.stdin, proc.stdout
        try:
            def send(obj):
                stdin.write(json.dumps(obj) + "\n")
                stdin.flush()

            def recv():
                line = stdout.readline()
                assert line, "server closed the connection"
                return json.loads(line)

            send(request("initialize", {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "e2e", "version": "0"},
            }))
            init = recv()
            assert init["result"]["serverInfo"]["name"] == "brazilian-soccer-mcp"

            send({"jsonrpc": "2.0", "method": "notifications/initialized"})

            send(request("tools/list", id=2))
            tools = recv()
            assert len(tools["result"]["tools"]) == len(EXPECTED_TOOLS)

            send(request("tools/call", id=3, params={
                "name": "search_matches",
                "arguments": {"team": "Palmeiras", "season": "2015", "limit": 3},
            }))
            call = recv()
            text = call["result"]["content"][0]["text"]
            assert not call["result"].get("isError")
            assert "Palmeiras" in text

            send(request("tools/call", id=4, params={
                "name": "standings", "arguments": {"season": "2019"},
            }))
            call = recv()
            assert "Flamengo" in call["result"]["content"][0]["text"]
        finally:
            stdin.close()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()
        assert proc.returncode == 0


class TestPerformance:
    """Spec targets: simple lookups < 2s, aggregate queries < 5s."""

    def test_simple_lookup_under_2s(self, store):
        from soccer_mcp.queries import iter_matches, player_details

        start = time.perf_counter()
        iter_matches(store, team="Flamengo", season="2019")
        player_details(store, "Neymar Jr")
        elapsed = time.perf_counter() - start
        assert elapsed < 2.0, f"simple lookups took {elapsed:.2f}s"

    def test_aggregates_under_5s(self, store):
        from soccer_mcp.queries import (biggest_wins, head_to_head, league_stats,
                                        standings)

        start = time.perf_counter()
        standings(store, "2019")
        head_to_head(store, "Flamengo", "Fluminense")
        league_stats(store, competition="brasileirao")
        biggest = biggest_wins(store)
        elapsed = time.perf_counter() - start
        assert elapsed < 5.0, f"aggregate queries took {elapsed:.2f}s"
        assert biggest
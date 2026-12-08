"""Protocol-level tests for the MCP server.

Two layers are covered:

1. In-process: build the server with ``create_server(store)`` and call
   tools through ``MCPServer.call_tool`` (fast, covers every tool).
2. End-to-end: spawn ``python -m soccer_mcp`` as a stdio subprocess and
   talk real MCP protocol to it with the official client SDK.
"""

import asyncio
import json
import sys
from pathlib import Path

import pytest
from mcp.types import TextContent

from soccer_mcp.server import create_server

EXPECTED_TOOLS = {
    "dataset_overview", "search_matches", "head_to_head", "get_last_match",
    "get_team_record", "team_network", "get_standings",
    "competition_summary", "teams_by_goals", "biggest_wins",
    "record_rankings", "season_comparison", "derby_matches",
    "search_players", "get_player", "players_at_brazilian_clubs", "ask",
}


def _first_text(result) -> str:
    for block in result.content:
        if isinstance(block, TextContent):
            return block.text
    raise AssertionError(f"no text content in result: {result!r}")


def _payload(result):
    """Extract the JSON payload from a CallToolResult."""
    assert not result.is_error
    return json.loads(_first_text(result))


@pytest.fixture(scope="module")
def server(store):
    return create_server(store)


class TestInProcess:
    def test_all_tools_registered(self, server):
        tools = asyncio.run(server.list_tools())
        names = {t.name for t in tools}
        assert names == EXPECTED_TOOLS

    def test_tool_schemas_are_json_schema_objects(self, server):
        tools = asyncio.run(server.list_tools())
        for t in tools:
            assert t.input_schema.get("type") == "object"
            assert t.description

    def test_dataset_overview(self, server):
        result = asyncio.run(server.call_tool("dataset_overview", {}))
        data = _payload(result)
        assert data["matches_total"] == 23954

    def test_search_matches(self, server):
        result = asyncio.run(server.call_tool(
            "search_matches", {"team": "Flamengo", "season": 2019,
                               "limit": 3}))
        data = _payload(result)
        assert data["total_count"] >= 30
        assert len(data["matches"]) == 3
        assert all("Flamengo" in (m["home_team"], m["away_team"])
                   for m in data["matches"])

    def test_head_to_head(self, server):
        result = asyncio.run(server.call_tool(
            "head_to_head", {"team_a": "Flamengo", "team_b": "Fluminense"}))
        data = _payload(result)
        assert data["total_matches"] == 44

    def test_get_standings(self, server):
        result = asyncio.run(server.call_tool(
            "get_standings", {"season": 2019}))
        data = _payload(result)
        assert data["table"][0]["team"] == "Flamengo"

    def test_search_players(self, server):
        result = asyncio.run(server.call_tool(
            "search_players", {"nationality": "Brazil", "limit": 2}))
        data = _payload(result)
        assert data["total_matched"] == 827

    def test_ask_tool(self, server):
        result = asyncio.run(server.call_tool(
            "ask", {"question": "Who won the 2019 Brasileirão?"}))
        data = _payload(result)
        assert data["intent"] == "champion"
        assert "Flamengo" in data["answer"]

    def test_ambiguous_team_returns_error_payload(self, server):
        """User-facing errors come back as payloads with candidates so an
        LLM client can self-correct."""
        result = asyncio.run(server.call_tool(
            "search_matches", {"team": "Atlético"}))
        data = _payload(result)
        assert "error" in data
        assert data.get("candidates")


class TestStdioProtocol:
    """End-to-end: real subprocess, real JSON-RPC over stdio."""

    def test_stdio_server_roundtrip(self, repo_root):
        from mcp import ClientSession
        from mcp.client.stdio import StdioServerParameters, stdio_client

        async def run():
            params = StdioServerParameters(
                command=sys.executable,
                args=["-m", "soccer_mcp"],
                cwd=str(repo_root),
            )
            async with stdio_client(params) as (read, write):
                async with ClientSession(read, write) as session:
                    init = await session.initialize()
                    assert init.server_info.name == "brazilian-soccer"

                    tools = await session.list_tools()
                    assert {t.name for t in tools.tools} == EXPECTED_TOOLS

                    result = await session.call_tool(
                        "get_standings", {"season": 2019})
                    assert not result.is_error
                    data = json.loads(_first_text(result))
                    assert data["table"][0]["team"] == "Flamengo"
                    assert data["table"][0]["points"] == 90

                    result = await session.call_tool(
                        "get_last_match",
                        {"team_a": "Flamengo", "team_b": "Corinthians"})
                    data = json.loads(_first_text(result))
                    assert data["found"]
                    assert data["match"]["date"] == "2023-10-08"

        asyncio.run(run())
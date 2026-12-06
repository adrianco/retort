"""Tests for the MCP server itself: tool registration, direct invocation,
a full in-memory protocol round-trip, and the query-performance criteria
from the specification (simple lookups < 2s, aggregate queries < 5s).
"""

import asyncio
import json
import time

import pytest

from mcp import ClientSession
from mcp.client._memory import InMemoryTransport
from mcp.server import MCPServer

from soccer_mcp import queries
from soccer_mcp.server import create_server

EXPECTED_TOOLS = {
    "search_matches", "head_to_head", "last_match_between", "derby_matches",
    "competition_finals", "team_record", "team_competitions", "top_scorer_team",
    "standings", "compare_seasons", "average_goals", "biggest_wins",
    "best_team_records", "search_players", "top_players", "club_player_summary",
    "dataset_overview",
}


@pytest.fixture(scope="module")
def server() -> MCPServer:
    return create_server()


def _result_text(result) -> str:
    for content in result.content:
        if hasattr(content, "text"):
            return content.text
    return ""


class TestToolRegistration:
    def test_all_tools_registered(self, server):
        tools = asyncio.run(server.list_tools())
        names = {t.name for t in tools}
        assert names == EXPECTED_TOOLS

    def test_every_tool_has_description(self, server):
        tools = asyncio.run(server.list_tools())
        for t in tools:
            assert t.description, f"tool {t.name} has no description"

    def test_server_metadata(self, server):
        assert server.name == "brazilian-soccer-mcp"
        assert server.instructions


class TestDirectInvocation:
    """Call tools through the server object without a transport."""

    def test_search_matches_tool(self, server):
        result = asyncio.run(server.call_tool(
            "search_matches", {"team": "Flamengo", "opponent": "Fluminense", "season": "2019"}))
        assert not getattr(result, "is_error", False)
        payload = json.loads(_result_text(result))
        assert payload["count"] == 2

    def test_standings_tool(self, server):
        result = asyncio.run(server.call_tool("standings", {"season": "2019"}))
        payload = json.loads(_result_text(result))
        assert payload["table"][0]["team"] == "flamengo rj"
        assert payload["table"][0]["points"] == 90

    def test_search_players_tool(self, server):
        result = asyncio.run(server.call_tool(
            "search_players", {"name": "Neymar", "limit": 5}))
        payload = json.loads(_result_text(result))
        assert payload["players"][0]["name"] == "Neymar Jr"

    def test_unknown_tool_raises(self, server):
        from mcp.server.mcpserver.exceptions import ToolError
        with pytest.raises(ToolError):
            asyncio.run(server.call_tool("no_such_tool", {}))

    def test_invalid_arguments_raise(self, server):
        # standings requires a season; the ValueError surfaces as a ToolError
        from mcp.server.mcpserver.exceptions import ToolError
        with pytest.raises(ToolError):
            asyncio.run(server.call_tool("standings", {}))


class TestProtocolRoundTrip:
    """Full MCP client/server exchange over the in-memory transport."""

    def test_initialize_list_and_call(self, server):
        async def run():
            async with InMemoryTransport(server) as (read, write):
                async with ClientSession(read, write) as session:
                    init = await session.initialize()
                    assert init.server_info.name == "brazilian-soccer-mcp"

                    tools = await session.list_tools()
                    assert {t.name for t in tools.tools} == EXPECTED_TOOLS

                    result = await session.call_tool(
                        "team_record",
                        {"team": "Corinthians", "season": "2022",
                         "competition": "Brasileirao", "venue": "home"},
                    )
                    assert not getattr(result, "is_error", False)
                    payload = json.loads(_result_text(result))
                    assert payload["matches"] == 15  # 19 fixtures, 15 with recorded scores

                    result = await session.call_tool(
                        "head_to_head", {"team_a": "Palmeiras", "team_b": "Santos"})
                    payload = json.loads(_result_text(result))
                    assert payload["total_matches"] > 0
        asyncio.run(run())

    def test_tool_error_propagates(self, server):
        async def run():
            async with InMemoryTransport(server) as (read, write):
                async with ClientSession(read, write) as session:
                    await session.initialize()
                    result = await session.call_tool("standings", {})
                    assert getattr(result, "is_error", False)
        asyncio.run(run())


class TestQueryPerformance:
    """Specification: simple lookups < 2s, aggregate queries < 5s."""

    def test_simple_lookup_under_2s(self, store):
        start = time.perf_counter()
        queries.search_matches(store, team="Flamengo", opponent="Fluminense")
        queries.last_match_between(store, team_a="Flamengo", team_b="Corinthians")
        queries.search_players(store, name="Neymar")
        elapsed = time.perf_counter() - start
        assert elapsed < 2.0, f"simple lookups took {elapsed:.2f}s"

    def test_aggregate_under_5s(self, store):
        start = time.perf_counter()
        queries.standings(store, season="2019")
        queries.average_goals(store, competition="Brasileirao")
        queries.biggest_wins(store, n=10)
        queries.best_team_records(store, venue="home", competition="Brasileirao",
                                  season="2019")
        queries.compare_seasons(store, season_a="2018", season_b="2019")
        elapsed = time.perf_counter() - start
        assert elapsed < 5.0, f"aggregate queries took {elapsed:.2f}s"

    def test_dataset_load_under_5s(self):
        from soccer_mcp.data_store import DataStore
        start = time.perf_counter()
        DataStore().load()
        elapsed = time.perf_counter() - start
        assert elapsed < 5.0, f"dataset load took {elapsed:.2f}s"


class TestSampleQuestions:
    """The specification requires at least 20 sample questions to be
    answerable; each test here mirrors one of them end to end."""

    def test_sample_questions(self, store):
        answers = {
            "matches between two teams":
                queries.search_matches(store, team="Flamengo", opponent="Fluminense"),
            "palmeiras 2023":
                queries.search_matches(store, team="Palmeiras", season="2023"),
            "copa do brasil finals":
                queries.competition_finals(store, competition="Copa do Brasil"),
            "corinthians home 2022":
                queries.team_record(store, team="Corinthians", season="2022",
                                    competition="Brasileirao", venue="home"),
            "most goals serie a 2023":
                queries.top_scorer_team(store, competition="Brasileirao", season="2023"),
            "palmeiras vs santos":
                queries.head_to_head(store, team_a="Palmeiras", team_b="Santos"),
            "brazilian players":
                queries.search_players(store, nationality="Brazil", limit=5),
            "top rated at gremio":
                queries.top_players(store, club="Grêmio", n=5),
            "forwards from gremio":
                queries.search_players(store, club="Grêmio", position="FW", limit=5),
            "flamengo last vs corinthians":
                queries.last_match_between(store, team_a="Flamengo", team_b="Corinthians"),
            "players at gremio":
                queries.search_players(store, club="Grêmio", limit=50),
            "derbies 2023":
                queries.derby_matches(store, year="2023"),
            "palmeiras competitions":
                queries.team_competitions(store, team="Palmeiras"),
            "best home record":
                queries.best_team_records(store, venue="home", competition="Brasileirao"),
            "top brazilian players":
                queries.top_players(store, nationality="Brazil", n=10),
            "compare 2018 2019":
                queries.compare_seasons(store, season_a="2018", season_b="2019"),
            "average goals brasileirao":
                queries.average_goals(store, competition="Brasileirao"),
            "best away record":
                queries.best_team_records(store, venue="away", competition="Brasileirao"),
            "biggest wins":
                queries.biggest_wins(store, n=10),
            "2019 champion":
                queries.standings(store, season="2019"),
            "2018 libertadores final":
                queries.competition_finals(store, competition="Libertadores", season="2018"),
            "gabriel barbosa lookup":
                queries.search_players(store, name="Gabriel Barbosa"),
            "overview":
                queries.dataset_overview(store),
        }
        assert len(answers) >= 20
        for question, answer in answers.items():
            assert answer is not None, question
            # every answer is JSON-serialisable (MCP tool contract)
            json.dumps(answer, ensure_ascii=False, default=str)
        # the ones that should find something, do
        assert answers["matches between two teams"]["count"] > 0
        assert answers["palmeiras 2023"]["count"] > 0
        assert answers["brazilian players"]["count"] == 827
        assert answers["2019 champion"]["table"][0]["points"] == 90
        assert answers["flamengo last vs corinthians"]["found"] is True
        assert answers["2018 libertadores final"]["count"] == 2
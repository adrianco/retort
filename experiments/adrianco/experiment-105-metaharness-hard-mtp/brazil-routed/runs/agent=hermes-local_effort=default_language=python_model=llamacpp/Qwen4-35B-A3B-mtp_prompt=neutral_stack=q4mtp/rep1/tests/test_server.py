"""End-to-end tests for the MCP server.

These drive the server through the official MCP SDK client in-process (no
sockets): list tools, call tools, read resources and render prompts, and
assert on the JSON payloads the connected LLM would see.
"""

import asyncio
import json

import pytest
from mcp import Client
from mcp.types import TextContent, TextResourceContents

from brazilian_soccer_mcp.server import create_server


TOOL_NAMES = {
    "list_datasets", "list_competitions", "competition_info",
    "search_matches", "head_to_head", "team_record", "list_teams",
    "team_competitions", "league_table", "season_summary", "compare_seasons",
    "find_finals", "goal_statistics", "biggest_wins", "best_records",
    "search_players", "get_player", "top_players",
    "players_at_brazilian_clubs", "list_rivalries", "derby_matches",
}


@pytest.fixture(scope="module")
def server(store):
    # Reuse the session-wide store so the datasets load once.
    return create_server(store)


async def _list_tools(server):
    async with Client(server) as client:
        return await client.list_tools()


async def _call(server, name, args):
    async with Client(server) as client:
        return await client.call_tool(name, args)


async def _read_all(server):
    async with Client(server) as client:
        resources = await client.list_resources()
        rivalries = await client.read_resource("brasileirao://rivalries")
        datasets = await client.read_resource("brasileirao://datasets")
        teams = await client.read_resource("brasileirao://teams")
        prompts = await client.list_prompts()
        rendered = await client.get_prompt(
            "answer_brazilian_soccer_question",
            {"question": "Who won the 2019 Brasileirão?"},
        )
        return resources, rivalries, datasets, teams, prompts, rendered


def _text(blocks) -> str:
    """First text block of a result/resource content list."""
    for block in blocks:
        if isinstance(block, TextContent | TextResourceContents):
            return block.text
    raise AssertionError(f"no text content in {blocks!r}")


def call_tool(server, name, args):
    """Call a tool and return (result, parsed-json-payload)."""
    result = asyncio.run(_call(server, name, args))
    assert not result.is_error, _text(result.content)[:300]
    return result, json.loads(_text(result.content))


class TestToolListing:
    def test_all_tools_registered(self, server):
        tools = asyncio.run(_list_tools(server))
        assert {t.name for t in tools.tools} == TOOL_NAMES

    def test_tool_schemas_have_parameters(self, server):
        tools = asyncio.run(_list_tools(server))
        by_name = {t.name: t for t in tools.tools}
        schema = by_name["search_matches"].input_schema
        props = schema["properties"]
        assert {"team", "competition", "season", "date_from", "date_to", "limit"} <= set(props)
        # Optional string params must allow null.
        assert props["team"].get("anyOf") or props["team"].get("type") == "string"
        # Every tool must carry a description for the LLM.
        for tool in tools.tools:
            assert tool.description, tool.name


class TestToolCalls:
    def test_league_table_2019(self, server):
        _, data = call_tool(server, "league_table", {"competition": "Brasileirão Série A", "season": 2019})
        assert data["table"][0]["team"] == "Flamengo"
        assert data["table"][0]["points"] == 90

    def test_search_matches(self, server):
        _, data = call_tool(server, "search_matches", {"team": "Palmeiras", "season": 2023, "limit": 100})
        assert data["total"] == 43

    def test_head_to_head(self, server):
        _, data = call_tool(server, "head_to_head", {"team_a": "Flamengo", "team_b": "Fluminense"})
        assert data["total_matches"] == 45

    def test_get_player(self, server):
        _, data = call_tool(server, "get_player", {"name": "Neymar"})
        assert data["player"]["name"] == "Neymar Jr"
        assert data["player"]["overall"] == 92

    def test_find_finals(self, server):
        _, data = call_tool(server, "find_finals", {"competition": "Libertadores", "season": 2019})
        assert data["finals"][0]["winner"] == "Flamengo"

    def test_ambiguous_team_returns_error_payload(self, server):
        # Domain errors must be returned as payloads (is_error=False) so the
        # LLM can read the candidates and retry, not as protocol errors.
        result, data = call_tool(server, "team_record", {"team": "america"})
        assert not result.is_error
        assert "Ambiguous" in data["error"]
        assert "América-MG" in data["candidates"]

    def test_unknown_team_returns_suggestions(self, server):
        result, data = call_tool(server, "search_matches", {"team": "Real Madrid"})
        assert not result.is_error
        assert "not found" in data["error"]
        assert isinstance(data.get("suggestions"), list)

    def test_league_table_on_cup_returns_hint(self, server):
        result, data = call_tool(server, "league_table", {"competition": "Copa do Brasil", "season": 2019})
        assert "not a league" in data["error"]
        assert "find_finals" in data.get("hint", "")

    def test_every_tool_callable_with_minimal_args(self, server):
        """Smoke: each tool answers (payload or error dict) without crashing."""
        calls = {
            "list_datasets": {},
            "list_competitions": {},
            "competition_info": {"competition": "Brasileirão"},
            "search_matches": {"team": "Santos", "season": 2019, "limit": 5},
            "head_to_head": {"team_a": "Santos", "team_b": "Palmeiras"},
            "team_record": {"team": "Santos", "season": 2019},
            "list_teams": {"competition": "Brasileirão", "season": 2019},
            "team_competitions": {"team": "Santos"},
            "league_table": {"competition": "Brasileirão", "season": 2019},
            "season_summary": {"competition": "Brasileirão", "season": 2019},
            "compare_seasons": {"competition": "Brasileirão", "season_a": 2018, "season_b": 2019},
            "find_finals": {"competition": "Copa do Brasil"},
            "goal_statistics": {"competition": "Brasileirão", "season": 2019},
            "biggest_wins": {"limit": 3},
            "best_records": {"venue": "home", "competition": "Brasileirão", "season": 2019, "limit": 3},
            "search_players": {"nationality": "Brazil", "limit": 3},
            "get_player": {"name": "Neymar"},
            "top_players": {"nationality": "Brazil", "limit": 3},
            "players_at_brazilian_clubs": {},
            "list_rivalries": {},
            "derby_matches": {"rivalry": "Fla-Flu", "limit": 3},
        }
        assert set(calls) == TOOL_NAMES

        async def run():
            async with Client(server) as client:
                return {name: await client.call_tool(name, args) for name, args in calls.items()}

        results = asyncio.run(run())
        for name, result in results.items():
            assert not result.is_error, f"{name} raised: {_text(result.content)[:200]}"
            data = json.loads(_text(result.content))
            assert isinstance(data, dict), name
            # No tool may return an unhandled crash payload.
            assert "Error executing tool" not in data.get("error", ""), name


class TestResources:
    def test_list_and_read_resources(self, server):
        resources, rivalries, datasets, teams, _, _ = asyncio.run(_read_all(server))
        uris = {str(r.uri) for r in resources.resources}
        assert uris == {"brasileirao://datasets", "brasileirao://teams", "brasileirao://rivalries"}

        data = json.loads(_text(rivalries.contents))
        names = {r["name"] for r in data["rivalries"]}
        assert "Fla-Flu" in names

        datasets_data = json.loads(_text(datasets.contents))
        assert len(datasets_data["datasets"]) == 6

        teams_data = json.loads(_text(teams.contents))
        assert "Palmeiras" in teams_data["major_clubs"]


class TestPrompts:
    def test_prompt_renders_question(self, server):
        _, _, _, _, prompts, rendered = asyncio.run(_read_all(server))
        assert [p.name for p in prompts.prompts] == ["answer_brazilian_soccer_question"]
        text = _text([rendered.messages[0].content])
        assert "Who won the 2019 Brasileirão?" in text
        assert "league_table" in text  # guidance references the tools
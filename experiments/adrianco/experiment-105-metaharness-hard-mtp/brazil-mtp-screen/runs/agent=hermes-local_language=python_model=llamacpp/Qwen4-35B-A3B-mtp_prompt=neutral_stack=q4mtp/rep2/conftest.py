"""Pytest configuration: make the package importable and share heavy fixtures.

The DataStore (six CSVs, ~24k matches + 18k players) and the knowledge
graph are built once per test session.
"""

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

import pytest

from soccer_mcp.graph import KnowledgeGraph
from soccer_mcp.loader import DataStore
from soccer_mcp.server import build_server


@pytest.fixture(scope="session")
def store() -> DataStore:
    return DataStore()


@pytest.fixture(scope="session")
def graph(store) -> KnowledgeGraph:
    return KnowledgeGraph(store)


@pytest.fixture(scope="session")
def mcp_server(store):
    return build_server(store)


@pytest.fixture(scope="session")
def call_tool(mcp_server):
    """Helper: invoke an MCP tool in-process and return (result_dict, text)."""

    def _call(tool_name: str, **arguments):
        response = mcp_server.handle_message({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": tool_name, "arguments": arguments},
        })
        assert response is not None and "result" in response, response
        result = response["result"]
        text = result["content"][0]["text"]
        return result, text

    return _call
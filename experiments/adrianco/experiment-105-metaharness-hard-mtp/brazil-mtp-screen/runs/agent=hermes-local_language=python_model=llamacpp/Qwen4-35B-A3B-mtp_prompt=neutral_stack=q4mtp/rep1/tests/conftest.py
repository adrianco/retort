"""Shared fixtures for the Brazilian Soccer MCP test suite.

The store is loaded once per test session (session scope): loading takes
under a second and every test file exercises queries against the same
in-memory datasets.
"""

import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from soccer_mcp.data_store import SoccerStore  # noqa: E402


@pytest.fixture(scope="session")
def store() -> SoccerStore:
    """Given the match and player data is loaded (session-wide)."""
    return SoccerStore()


@pytest.fixture(scope="session")
def repo_root() -> Path:
    return ROOT
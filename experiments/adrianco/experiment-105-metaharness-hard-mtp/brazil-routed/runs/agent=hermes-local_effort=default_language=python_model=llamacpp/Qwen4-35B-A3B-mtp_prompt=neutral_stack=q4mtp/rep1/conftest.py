"""Shared pytest fixtures.

The store loads all six datasets once per test session (~0.7s) and is reused
by every test module.
"""

import pytest

from brazilian_soccer_mcp.store import SoccerStore


@pytest.fixture(scope="session")
def store() -> SoccerStore:
    return SoccerStore()
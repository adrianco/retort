"""Pytest configuration: make the package importable and share one loaded dataset.

Loading all six CSVs takes under a second, so a single session-scoped
DataStore is shared by every test module.
"""

import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from soccer_mcp.data_store import DataStore, get_store  # noqa: E402


@pytest.fixture(scope="session")
def store() -> DataStore:
    """The fully loaded, shared dataset."""
    return get_store()
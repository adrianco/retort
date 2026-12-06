"""Shared pytest fixtures for the book collection API tests.

Each test gets a fresh application backed by a throwaway SQLite file under
pytest's ``tmp_path``, so tests never see each other's data.
"""

from __future__ import annotations

import sys
from pathlib import Path

import pytest

# Make the project root importable when pytest is invoked from anywhere.
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from book_api import create_app  # noqa: E402  (import after path setup)


@pytest.fixture()
def app(tmp_path):
    """A configured Flask app backed by a temporary database."""
    application = create_app(database=str(tmp_path / "test_books.db"))
    application.config["TESTING"] = True
    return application


@pytest.fixture()
def client(app):
    """A Flask test client for issuing requests against the app."""
    return app.test_client()


@pytest.fixture()
def sample_book(client):
    """Create one book via the API and return its JSON representation."""
    response = client.post(
        "/books",
        json={
            "title": "The Pragmatic Programmer",
            "author": "Andrew Hunt",
            "year": 1999,
            "isbn": "978-0201616224",
        },
    )
    assert response.status_code == 201
    return response.get_json()

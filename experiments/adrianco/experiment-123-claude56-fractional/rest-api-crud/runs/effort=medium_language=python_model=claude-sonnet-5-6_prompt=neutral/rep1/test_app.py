"""Integration tests: a real server on a free port, backed by a temporary database."""

import json
import threading
from http.client import HTTPConnection

import pytest

from app import create_server

DUNE = {"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441172719"}


@pytest.fixture
def api(tmp_path):
    server = create_server(port=0, db_path=str(tmp_path / "test.db"))
    thread = threading.Thread(target=server.serve_forever, args=(0.01,), daemon=True)
    thread.start()

    def request(method, path, body=None):
        conn = HTTPConnection(*server.server_address[:2], timeout=5)
        try:
            if body is not None and not isinstance(body, (str, bytes)):
                body = json.dumps(body)
            conn.request(method, path, body=body)
            response = conn.getresponse()
            raw = response.read()
            if raw:
                assert response.getheader("Content-Type") == "application/json"
            return response.status, json.loads(raw) if raw else None
        finally:
            conn.close()

    yield request
    server.shutdown()
    server.server_close()
    thread.join()


def test_health(api):
    assert api("GET", "/health") == (200, {"status": "ok"})


def test_crud_lifecycle(api):
    status, book = api("POST", "/books", DUNE)
    assert status == 201
    assert book == {"id": book["id"], **DUNE}
    path = f"/books/{book['id']}"

    assert api("GET", path) == (200, book)

    changed = {**DUNE, "title": "Dune Messiah", "year": 1969}
    assert api("PUT", path, changed) == (200, {"id": book["id"], **changed})
    assert api("GET", path)[1]["title"] == "Dune Messiah"

    assert api("DELETE", path) == (204, None)
    assert api("GET", path)[0] == 404
    assert api("DELETE", path)[0] == 404


def test_list_and_author_filter(api):
    assert api("GET", "/books") == (200, [])
    api("POST", "/books", DUNE)
    api("POST", "/books", {"title": "Emma", "author": "Jane Austen"})

    assert [b["title"] for b in api("GET", "/books")[1]] == ["Dune", "Emma"]
    assert [b["title"] for b in api("GET", "/books?author=jane%20austen")[1]] == ["Emma"]
    assert api("GET", "/books?author=Nobody") == (200, [])
    assert api("GET", "/books?author=") == (200, [])


def test_optional_fields_default_to_null(api):
    status, book = api("POST", "/books", {"title": " Emma ", "author": "Jane Austen"})
    assert status == 201
    assert (book["title"], book["year"], book["isbn"]) == ("Emma", None, None)


@pytest.mark.parametrize(
    "body",
    [
        {},
        {"title": "No author"},
        {"author": "No title"},
        {"title": "   ", "author": "A"},
        {"title": 5, "author": "A"},
        {"title": "T", "author": "A", "year": "1999"},
        {"title": "T", "author": "A", "year": True},
        {"title": "T", "author": "A", "year": 10**30},
        {"title": "T", "author": "A", "isbn": 123},
        {"title": "\ud800", "author": "A"},
        [],
        "not json",
        "[" * 100_000,
        b"\xff",
        None,
    ],
)
def test_invalid_input_is_rejected(api, body):
    status, payload = api("POST", "/books", body)
    assert status == 400
    assert payload["error"]
    assert api("GET", "/books") == (200, [])


def test_invalid_update_leaves_book_unchanged(api):
    book = api("POST", "/books", DUNE)[1]
    path = f"/books/{book['id']}"
    assert api("PUT", path, {"title": "Only a title"})[0] == 400
    assert api("GET", path) == (200, book)


@pytest.mark.parametrize("path", ["/books/999", "/books/abc", "/books/" + "9" * 30, "/nope"])
def test_not_found(api, path):
    assert api("GET", path)[0] == 404


def test_update_missing_book(api):
    assert api("PUT", "/books/999", DUNE)[0] == 404


@pytest.mark.parametrize(
    "method, path, status",
    [("DELETE", "/books", 405), ("PATCH", "/books/1", 405), ("POST", "/health", 405),
     ("OPTIONS", "/books", 501)],
)
def test_unsupported_methods(api, method, path, status):
    assert api(method, path)[0] == status

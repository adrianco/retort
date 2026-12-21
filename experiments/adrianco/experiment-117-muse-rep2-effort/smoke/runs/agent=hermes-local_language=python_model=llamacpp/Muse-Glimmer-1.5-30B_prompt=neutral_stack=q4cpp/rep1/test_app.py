"""Integration tests for the Book API (real HTTP server, temp SQLite file)."""

import json
import threading
import urllib.error
import urllib.request

import pytest

from app import create_server

BOOK = {
    "title": "1984",
    "author": "George Orwell",
    "year": 1949,
    "isbn": "978-0451524935",
}


@pytest.fixture()
def base_url(tmp_path):
    server = create_server(db_path=str(tmp_path / "test.db"), port=0)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    yield f"http://127.0.0.1:{server.server_address[1]}"
    server.shutdown()
    server.server_close()
    server.store.close()


def request(base_url, method, path, payload=None, raw=None):
    data = raw.encode() if raw is not None else (
        json.dumps(payload).encode() if payload is not None else None
    )
    req = urllib.request.Request(
        base_url + path, data=data, method=method,
        headers={"Content-Type": "application/json"},
    )
    try:
        with urllib.request.urlopen(req) as resp:
            body = resp.read().decode()
            return resp.status, json.loads(body) if body else None
    except urllib.error.HTTPError as exc:
        body = exc.read().decode()
        return exc.code, json.loads(body) if body else None


def test_health(base_url):
    status, body = request(base_url, "GET", "/health")
    assert status == 200
    assert body == {"status": "ok"}


def test_create_and_get_book(base_url):
    status, body = request(base_url, "POST", "/books", BOOK)
    assert status == 201
    assert body["id"] == 1
    assert body["title"] == "1984"
    assert body["author"] == "George Orwell"
    assert body["year"] == 1949
    assert body["isbn"] == "978-0451524935"

    status, body = request(base_url, "GET", "/books/1")
    assert status == 200
    assert body["title"] == "1984"


def test_list_and_author_filter(base_url):
    request(base_url, "POST", "/books", BOOK)
    request(base_url, "POST", "/books",
            {"title": "Animal Farm", "author": "George Orwell", "year": 1945})
    request(base_url, "POST", "/books",
            {"title": "Dune", "author": "Frank Herbert", "year": 1965})

    status, body = request(base_url, "GET", "/books")
    assert status == 200
    assert len(body) == 3

    status, body = request(base_url, "GET", "/books?author=orwell")
    assert status == 200
    assert len(body) == 2
    assert all("orwell" in b["author"].lower() for b in body)

    status, body = request(base_url, "GET", "/books?author=Herbert")
    assert len(body) == 1 and body[0]["title"] == "Dune"

    status, body = request(base_url, "GET", "/books?author=Nobody")
    assert status == 200 and body == []


def test_validation_missing_title_and_author(base_url):
    for payload in ({}, {"author": "X"}, {"title": "X"}, {"title": "", "author": "Y"},
                    {"title": "  ", "author": "Y"}, {"title": "X", "author": 42}):
        status, body = request(base_url, "POST", "/books", payload)
        assert status == 400, payload
        assert "error" in body

    status, _ = request(base_url, "POST", "/books", raw="{not json")
    assert status == 400

    status, _ = request(base_url, "POST", "/books",
                        {"title": "X", "author": "Y", "year": "nineteen"})
    assert status == 400

    # No invalid book was stored.
    status, body = request(base_url, "GET", "/books")
    assert body == []


def test_update_book(base_url):
    _, created = request(base_url, "POST", "/books", BOOK)
    updated = dict(BOOK, title="Nineteen Eighty-Four", year=1950)
    status, body = request(base_url, "PUT", f"/books/{created['id']}", updated)
    assert status == 200
    assert body["title"] == "Nineteen Eighty-Four" and body["year"] == 1950

    status, _ = request(base_url, "PUT", f"/books/{created['id']}", {"title": "Only title"})
    assert status == 400

    status, _ = request(base_url, "PUT", "/books/999", BOOK)
    assert status == 404


def test_delete_book_and_404s(base_url):
    _, created = request(base_url, "POST", "/books", BOOK)
    status, _ = request(base_url, "DELETE", f"/books/{created['id']}")
    assert status == 204
    status, _ = request(base_url, "GET", f"/books/{created['id']}")
    assert status == 404
    status, _ = request(base_url, "DELETE", f"/books/{created['id']}")
    assert status == 404
    status, _ = request(base_url, "GET", "/books/999")
    assert status == 404
    status, _ = request(base_url, "GET", "/books/not-a-number")
    assert status == 404
    status, _ = request(base_url, "GET", "/unknown")
    assert status == 404


def test_data_persists_in_sqlite(tmp_path):
    db = str(tmp_path / "persist.db")
    server = create_server(db_path=db, port=0)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        port = server.server_address[1]
        status, _ = request(f"http://127.0.0.1:{port}", "POST", "/books", BOOK)
        assert status == 201
    finally:
        server.shutdown(); server.server_close(); server.store.close()

    # Re-open the same file: the row must survive a restart.
    server = create_server(db_path=db, port=0)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        port = server.server_address[1]
        status, body = request(f"http://127.0.0.1:{port}", "GET", "/books")
        assert status == 200 and len(body) == 1 and body[0]["title"] == "1984"
    finally:
        server.shutdown(); server.server_close(); server.store.close()

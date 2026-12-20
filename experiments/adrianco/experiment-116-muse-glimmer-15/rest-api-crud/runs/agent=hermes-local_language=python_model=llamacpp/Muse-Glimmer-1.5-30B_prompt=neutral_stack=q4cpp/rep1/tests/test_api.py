import http.client
import json
import threading

import pytest

from app import create_server


@pytest.fixture()
def server(tmp_path):
    srv = create_server(db_path=str(tmp_path / "test.db"), port=0)
    thread = threading.Thread(target=lambda: srv.serve_forever(poll_interval=0.05), daemon=True)
    thread.start()
    yield srv.server_address[1]
    srv.shutdown()
    srv.server_close()
    srv.store.close()


def request(port, method, path, body=None, raw=None):
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
    headers = {"Content-Type": "application/json"}
    payload = raw if raw is not None else (json.dumps(body) if body is not None else None)
    conn.request(method, path, body=payload, headers=headers)
    resp = conn.getresponse()
    data = resp.read()
    conn.close()
    return resp.status, json.loads(data) if data else None


def create_book(port, **overrides):
    payload = {"title": "Dune", "author": "Frank Herbert", "year": 1965,
               "isbn": "9780441172719"}
    payload.update(overrides)
    status, body = request(port, "POST", "/books", body=payload)
    assert status == 201, body
    return body


def test_health(server):
    status, body = request(server, "GET", "/health")
    assert status == 200
    assert body == {"status": "ok"}


def test_create_book_returns_201_with_id(server):
    book = create_book(server)
    assert book["id"] == 1
    assert book["title"] == "Dune"
    assert book["author"] == "Frank Herbert"
    assert book["year"] == 1965
    assert book["isbn"] == "9780441172719"


def test_create_book_minimal_fields(server):
    status, body = request(server, "POST", "/books",
                           body={"title": "1984", "author": "George Orwell"})
    assert status == 201
    assert body["year"] is None and body["isbn"] is None


@pytest.mark.parametrize("payload", [
    {"author": "Frank Herbert"},                                   # missing title
    {"title": "Dune"},                                             # missing author
    {"title": "   ", "author": "Frank Herbert"},                   # blank title
    {"title": "Dune", "author": ""},                               # blank author
    {"title": "Dune", "author": "Frank Herbert", "year": "1965"},  # year not int
    {"title": "Dune", "author": "Frank Herbert", "year": 3000},    # year out of range
    {"title": 42, "author": "Frank Herbert"},                      # title not string
])
def test_create_book_validation_errors(server, payload):
    status, body = request(server, "POST", "/books", body=payload)
    assert status == 400
    assert "error" in body


def test_create_book_invalid_json(server):
    status, body = request(server, "POST", "/books", raw="{not json")
    assert status == 400
    assert "error" in body


def test_list_books_and_author_filter(server):
    create_book(server)
    create_book(server, title="1984", author="George Orwell", year=1949,
                isbn="9780451524935")
    create_book(server, title="Dune Messiah", author="Frank Herbert", year=1969,
                isbn="9780441172696")

    status, all_books = request(server, "GET", "/books")
    assert status == 200
    assert len(all_books) == 3

    status, filtered = request(server, "GET", "/books?author=Orwell")
    assert status == 200
    assert [b["title"] for b in filtered] == ["1984"]

    # Filter is case-insensitive.
    status, filtered = request(server, "GET", "/books?author=frank%20herbert")
    assert status == 200
    assert len(filtered) == 2

    status, none = request(server, "GET", "/books?author=Nobody")
    assert status == 200 and none == []


def test_get_single_book_and_404(server):
    book = create_book(server)
    status, fetched = request(server, "GET", f"/books/{book['id']}")
    assert status == 200 and fetched == book

    status, body = request(server, "GET", "/books/9999")
    assert status == 404 and "error" in body


def test_update_book(server):
    book = create_book(server)
    status, updated = request(
        server, "PUT", f"/books/{book['id']}",
        body={"title": "Dune (Revised)", "author": "Frank Herbert",
              "year": 1990, "isbn": "9780441172719"})
    assert status == 200
    assert updated["title"] == "Dune (Revised)" and updated["year"] == 1990

    status, fetched = request(server, "GET", f"/books/{book['id']}")
    assert fetched["title"] == "Dune (Revised)"


def test_update_missing_book_and_invalid_payload(server):
    status, _ = request(server, "PUT", "/books/9999",
                        body={"title": "X", "author": "Y"})
    assert status == 404

    book = create_book(server)
    status, body = request(server, "PUT", f"/books/{book['id']}",
                           body={"title": "X"})  # missing author
    assert status == 400 and "error" in body


def test_delete_book(server):
    book = create_book(server)
    status, _ = request(server, "DELETE", f"/books/{book['id']}")
    assert status == 204
    assert request(server, "GET", f"/books/{book['id']}")[0] == 404

    status, body = request(server, "DELETE", f"/books/{book['id']}")
    assert status == 404 and "error" in body


def test_unknown_route_and_method(server):
    assert request(server, "GET", "/nope")[0] == 404
    assert request(server, "PATCH", "/books", body={})[0] == 405


def test_data_persists_in_sqlite_file(tmp_path, server):
    # `server` fixture already uses a temp file; create then re-open the store.
    from app import BookStore

    book = create_book(server)
    assert BookStore(str(tmp_path / "test.db")).get(book["id"])["title"] == "Dune"

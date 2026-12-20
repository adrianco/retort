"""Integration tests for the Book API.

Each test runs against a fresh, temporary SQLite database via
create_app(), using Flask's test client (no live server needed).
Run with:  pytest -q
"""

import pytest

from app import create_app


@pytest.fixture()
def client(tmp_path):
    app = create_app(str(tmp_path / "test.db"))
    app.config.update(TESTING=True)
    with app.test_client() as client:
        yield client
    app.extensions["book_store"].close()


def create_book(client, **overrides):
    payload = {"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441172719"}
    payload.update(overrides)
    resp = client.post("/books", json=payload)
    assert resp.status_code == 201, resp.get_json()
    return resp.get_json()


def test_health_check(client):
    resp = client.get("/health")
    assert resp.status_code == 200
    assert resp.get_json() == {"status": "ok"}


def test_create_book_returns_201_with_id(client):
    book = create_book(client)
    assert book["id"] == 1
    assert book["title"] == "Dune"
    assert book["author"] == "Frank Herbert"
    assert book["year"] == 1965
    assert book["isbn"] == "9780441172719"


def test_create_book_without_optional_fields(client):
    resp = client.post("/books", json={"title": "Emma", "author": "Jane Austen"})
    assert resp.status_code == 201
    body = resp.get_json()
    assert body["year"] is None
    assert body["isbn"] is None


@pytest.mark.parametrize("payload", [
    {},  # missing title and author
    {"author": "Frank Herbert"},  # missing title
    {"title": "Dune"},  # missing author
    {"title": "", "author": "Frank Herbert"},  # empty title
    {"title": "Dune", "author": "   "},  # blank author
    {"title": 123, "author": "Frank Herbert"},  # non-string title
    {"title": "Dune", "author": "Frank Herbert", "year": "1965"},  # year must be int
    {"title": "Dune", "author": "Frank Herbert", "year": True},  # bool is not an int
])
def test_create_book_validation(client, payload):
    resp = client.post("/books", json=payload)
    assert resp.status_code == 400
    assert "error" in resp.get_json()
    # Nothing was persisted.
    assert client.get("/books").get_json() == []


def test_create_book_invalid_json(client):
    resp = client.post("/books", data="{not json", content_type="application/json")
    assert resp.status_code == 400


def test_get_single_book_and_404(client):
    book = create_book(client)
    resp = client.get(f"/books/{book['id']}")
    assert resp.status_code == 200
    assert resp.get_json() == book

    assert client.get("/books/9999").status_code == 404
    assert client.get("/books/not-an-id").status_code == 404


def test_list_books_and_author_filter(client):
    create_book(client, title="Dune", author="Frank Herbert")
    create_book(client, title="Dune Messiah", author="Frank Herbert")
    create_book(client, title="Neuromancer", author="William Gibson")

    all_books = client.get("/books").get_json()
    assert len(all_books) == 3

    herbert = client.get("/books", query_string={"author": "Frank Herbert"}).get_json()
    assert len(herbert) == 2
    assert {b["title"] for b in herbert} == {"Dune", "Dune Messiah"}

    # Filter is case-insensitive.
    assert len(client.get("/books", query_string={"author": "frank herbert"}).get_json()) == 2
    # No match -> empty list, not an error.
    assert client.get("/books", query_string={"author": "Nobody"}).get_json() == []


def test_update_book(client):
    book = create_book(client)
    resp = client.put(f"/books/{book['id']}", json={
        "title": "Dune (revised)", "author": "Frank Herbert",
        "year": 1965, "isbn": "9780441172719",
    })
    assert resp.status_code == 200
    assert resp.get_json()["title"] == "Dune (revised)"
    # Change persisted.
    assert client.get(f"/books/{book['id']}").get_json()["title"] == "Dune (revised)"


def test_update_book_validation_and_404(client):
    book = create_book(client)
    assert client.put(f"/books/{book['id']}", json={"author": "Frank Herbert"}).status_code == 400
    assert client.put("/books/9999", json={"title": "X", "author": "Y"}).status_code == 404
    # Failed update left the original intact.
    assert client.get(f"/books/{book['id']}").get_json()["title"] == "Dune"


def test_delete_book(client):
    book = create_book(client)
    resp = client.delete(f"/books/{book['id']}")
    assert resp.status_code == 204
    assert client.get(f"/books/{book['id']}").status_code == 404
    # Deleting again is a 404.
    assert client.delete(f"/books/{book['id']}").status_code == 404
    assert client.get("/books").get_json() == []


def test_unknown_route_returns_json_404(client):
    resp = client.get("/nope")
    assert resp.status_code == 404
    assert "error" in resp.get_json()

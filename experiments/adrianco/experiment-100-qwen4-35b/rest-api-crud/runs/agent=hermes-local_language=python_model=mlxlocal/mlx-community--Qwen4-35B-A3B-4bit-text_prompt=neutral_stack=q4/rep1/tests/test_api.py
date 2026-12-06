"""Integration tests for the book collection REST API.

Uses Flask's built-in test client against an isolated SQLite database, so no
network or external services are required.
"""

import pytest

from app import create_app


@pytest.fixture()
def app(tmp_path):
    """A fresh app instance backed by a temporary SQLite file."""
    application = create_app(db_path=str(tmp_path / "test.db"))
    application.testing = True
    return application


@pytest.fixture()
def client(app):
    return app.test_client()


def _create(client, **overrides):
    payload = {
        "title": "The Hobbit",
        "author": "J. R. R. Tolkien",
        "year": 1937,
        "isbn": "978-0547928227",
    }
    payload.update(overrides)
    return client.post("/books", json=payload)


# --- health ----------------------------------------------------------------


def test_health(client):
    resp = client.get("/health")
    assert resp.status_code == 200
    assert resp.get_json() == {"status": "ok"}


# --- create ------------------------------------------------------------------


def test_create_book_returns_201_and_persists(client):
    resp = _create(client)
    assert resp.status_code == 201
    book = resp.get_json()
    assert book["id"] == 1
    assert book["title"] == "The Hobbit"
    assert book["author"] == "J. R. R. Tolkien"
    assert book["year"] == 1937
    assert book["isbn"] == "978-0547928227"

    # The book is retrievable afterwards.
    fetched = client.get("/books/1").get_json()
    assert fetched["title"] == "The Hobbit"


def test_create_book_requires_title(client):
    resp = _create(client, title="")
    assert resp.status_code == 400
    assert "title" in resp.get_json()["error"]


def test_create_book_requires_author(client):
    resp = client.post("/books", json={"title": "Some Book"})
    assert resp.status_code == 400
    assert "author" in resp.get_json()["error"]


def test_create_book_rejects_non_object_body(client):
    resp = client.post("/books", data="[1, 2, 3]", content_type="application/json")
    assert resp.status_code == 400


def test_create_book_rejects_non_integer_year(client):
    resp = _create(client, year="not-a-year")
    assert resp.status_code == 400
    assert "year" in resp.get_json()["error"]


def test_create_book_accepts_string_year(client):
    resp = _create(client, year="1999")
    assert resp.status_code == 201
    assert resp.get_json()["year"] == 1999


def test_create_book_optional_fields_default_to_null(client):
    resp = client.post("/books", json={"title": "Only Title", "author": "Only Author"})
    assert resp.status_code == 201
    book = resp.get_json()
    assert book["year"] is None
    assert book["isbn"] is None


# --- list / filter ------------------------------------------------------------


def test_list_books_empty_by_default(client):
    resp = client.get("/books")
    assert resp.status_code == 200
    assert resp.get_json() == {"books": []}


def test_list_books_returns_all(client):
    _create(client, title="Book A", author="Alice")
    _create(client, title="Book B", author="Bob")
    resp = client.get("/books")
    assert resp.status_code == 200
    books = resp.get_json()["books"]
    assert len(books) == 2
    assert {b["title"] for b in books} == {"Book A", "Book B"}


def test_list_books_filters_by_author(client):
    _create(client, title="The Hobbit", author="Tolkien")
    _create(client, title="A Game of Thrones", author="Martin")
    resp = client.get("/books?author=Tolkien")
    assert resp.status_code == 200
    books = resp.get_json()["books"]
    assert len(books) == 1
    assert books[0]["title"] == "The Hobbit"


def test_list_books_filter_is_case_insensitive(client):
    _create(client, title="The Hobbit", author="Tolkien")
    resp = client.get("/books?author=TOLKIEN")
    assert resp.status_code == 200
    assert len(resp.get_json()["books"]) == 1


def test_list_books_filter_no_match(client):
    _create(client, title="The Hobbit", author="Tolkien")
    resp = client.get("/books?author=Unknown")
    assert resp.status_code == 200
    assert resp.get_json() == {"books": []}


# --- retrieve ------------------------------------------------------------------


def test_get_book_by_id(client):
    created = _create(client).get_json()
    resp = client.get(f"/books/{created['id']}")
    assert resp.status_code == 200
    assert resp.get_json()["title"] == "The Hobbit"


def test_get_missing_book_returns_404(client):
    resp = client.get("/books/999999")
    assert resp.status_code == 404
    assert "error" in resp.get_json()


def test_get_book_non_integer_id_returns_404(client):
    resp = client.get("/books/not-an-id")
    assert resp.status_code == 404


# --- update ----------------------------------------------------------------------


def test_update_book(client):
    created = _create(client).get_json()
    resp = client.put(
        f"/books/{created['id']}",
        json={"title": "The Hobbit (revised)", "year": 1937},
    )
    assert resp.status_code == 200
    updated = resp.get_json()
    assert updated["title"] == "The Hobbit (revised)"
    assert updated["year"] == 1937
    # Untouched fields are preserved.
    assert updated["author"] == "J. R. R. Tolkien"
    assert updated["isbn"] == "978-0547928227"


def test_update_book_persists_changes(client):
    created = _create(client).get_json()
    client.put(f"/books/{created['id']}", json={"isbn": "978-0000000000"})
    fetched = client.get(f"/books/{created['id']}").get_json()
    assert fetched["isbn"] == "978-0000000000"


def test_update_missing_book_returns_404(client):
    resp = client.put("/books/999999", json={"title": "Who?"})
    assert resp.status_code == 404


def test_update_book_rejects_invalid_field_value(client):
    created = _create(client).get_json()
    resp = client.put(f"/books/{created['id']}", json={"year": "old"})
    assert resp.status_code == 400


def test_update_book_with_empty_body_is_error(client):
    created = _create(client).get_json()
    resp = client.put(f"/books/{created['id']}", json={})
    assert resp.status_code == 400


# --- delete ------------------------------------------------------------------------


def test_delete_book(client):
    created = _create(client).get_json()
    resp = client.delete(f"/books/{created['id']}")
    assert resp.status_code == 204
    # Gone afterwards.
    assert client.get(f"/books/{created['id']}").status_code == 404


def test_delete_missing_book_returns_404(client):
    resp = client.delete("/books/999999")
    assert resp.status_code == 404


def test_delete_book_removes_only_target(client):
    a = _create(client, title="A", author="Alice").get_json()
    b = _create(client, title="B", author="Bob").get_json()
    client.delete(f"/books/{a['id']}")
    remaining = client.get("/books").get_json()["books"]
    assert [book["id"] for book in remaining] == [b["id"]]


# --- routing / method handling -------------------------------------------------------


def test_unknown_route_returns_404_with_json(client):
    resp = client.get("/books/1/extra")
    assert resp.status_code == 404
    assert resp.is_json


def test_method_not_allowed_returns_json(client):
    # POST is not allowed on the collection's member route.
    resp = client.post("/books/1", json={"title": "Nope"})
    assert resp.status_code == 405
    assert resp.is_json
"""Integration tests for the Book Collection REST API.

Run with:  python -m pytest test_app.py -v
"""

import pytest

from app import create_app


@pytest.fixture()
def client(tmp_path):
    """Test client backed by a fresh temporary SQLite database per test."""
    db_path = tmp_path / "test_books.db"
    app = create_app({"DATABASE": str(db_path), "TESTING": True})
    app.testing = True
    with app.test_client() as client:
        yield client


def make_book(client, **overrides):
    payload = {
        "title": "The Hobbit",
        "author": "J. R. R. Tolkien",
        "year": 1937,
        "isbn": "978-0547928227",
    }
    payload.update(overrides)
    return client.post("/books", json=payload)


# ----------------------------------------------------------------------
# Health check
# ----------------------------------------------------------------------

def test_health_check(client):
    resp = client.get("/health")
    assert resp.status_code == 200
    assert resp.get_json() == {"status": "ok"}


# ----------------------------------------------------------------------
# Create
# ----------------------------------------------------------------------

def test_create_book_returns_201_and_book(client):
    resp = make_book(client)
    assert resp.status_code == 201
    body = resp.get_json()
    assert body["id"] == 1
    assert body["title"] == "The Hobbit"
    assert body["author"] == "J. R. R. Tolkien"
    assert body["year"] == 1937
    assert body["isbn"] == "978-0547928227"


def test_create_book_with_only_required_fields(client):
    resp = client.post("/books", json={"title": "Dune", "author": "Frank Herbert"})
    assert resp.status_code == 201
    body = resp.get_json()
    assert body["year"] is None
    assert body["isbn"] is None


def test_create_book_requires_title(client):
    resp = client.post("/books", json={"author": "Anonymous"})
    assert resp.status_code == 400
    assert "title" in resp.get_json()["error"].lower()


def test_create_book_requires_author(client):
    resp = client.post("/books", json={"title": "Some Book"})
    assert resp.status_code == 400
    assert "author" in resp.get_json()["error"].lower()


def test_create_book_rejects_empty_strings(client):
    resp = client.post("/books", json={"title": "  ", "author": "  "})
    assert resp.status_code == 400


def test_create_book_rejects_non_integer_year(client):
    resp = client.post("/books", json={"title": "T", "author": "A", "year": "old"})
    assert resp.status_code == 400
    assert "year" in resp.get_json()["error"].lower()


def test_create_book_requires_json_body(client):
    resp = client.post("/books", data="not json", content_type="text/plain")
    assert resp.status_code == 400


# ----------------------------------------------------------------------
# Read / list / filter
# ----------------------------------------------------------------------

def test_list_books_empty(client):
    resp = client.get("/books")
    assert resp.status_code == 200
    assert resp.get_json() == []


def test_list_books_returns_all_in_insertion_order(client):
    make_book(client, title="Book A", author="Alice")
    make_book(client, title="Book B", author="Bob")
    make_book(client, title="Book C", author="Alice")

    resp = client.get("/books")
    assert resp.status_code == 200
    titles = [b["title"] for b in resp.get_json()]
    assert titles == ["Book A", "Book B", "Book C"]


def test_list_books_filter_by_author(client):
    make_book(client, title="Book A", author="Alice")
    make_book(client, title="Book B", author="Bob")
    make_book(client, title="Book C", author="Alice")

    resp = client.get("/books?author=Alice")
    assert resp.status_code == 200
    books = resp.get_json()
    assert len(books) == 2
    assert all(b["author"] == "Alice" for b in books)
    assert [b["title"] for b in books] == ["Book A", "Book C"]


def test_list_books_filter_is_case_insensitive(client):
    make_book(client, title="Book A", author="Alice")
    resp = client.get("/books?author=ALICE")
    assert resp.status_code == 200
    assert len(resp.get_json()) == 1


def test_list_books_filter_no_match(client):
    make_book(client, title="Book A", author="Alice")
    resp = client.get("/books?author=Charlie")
    assert resp.status_code == 200
    assert resp.get_json() == []


def test_get_book_by_id(client):
    created = make_book(client).get_json()
    resp = client.get(f"/books/{created['id']}")
    assert resp.status_code == 200
    assert resp.get_json()["title"] == "The Hobbit"


def test_get_book_not_found(client):
    resp = client.get("/books/9999")
    assert resp.status_code == 404
    assert "error" in resp.get_json()


# ----------------------------------------------------------------------
# Update
# ----------------------------------------------------------------------

def test_update_book(client):
    created = make_book(client).get_json()
    resp = client.put(
        f"/books/{created['id']}",
        json={
            "title": "The Hobbit (Revised)",
            "author": "J. R. R. Tolkien",
            "year": 1966,
            "isbn": "978-0261103283",
        },
    )
    assert resp.status_code == 200
    body = resp.get_json()
    assert body["title"] == "The Hobbit (Revised)"
    assert body["year"] == 1966
    assert body["id"] == created["id"]

    # Change persisted
    fetched = client.get(f"/books/{created['id']}").get_json()
    assert fetched["title"] == "The Hobbit (Revised)"


def test_update_book_not_found(client):
    resp = client.put("/books/9999", json={"title": "X", "author": "Y"})
    assert resp.status_code == 404


def test_update_book_validates_fields(client):
    created = make_book(client).get_json()
    resp = client.put(f"/books/{created['id']}", json={"title": "Only title"})
    assert resp.status_code == 400
    # Original book untouched
    assert client.get(f"/books/{created['id']}").get_json()["title"] == "The Hobbit"


# ----------------------------------------------------------------------
# Delete
# ----------------------------------------------------------------------

def test_delete_book(client):
    created = make_book(client).get_json()
    resp = client.delete(f"/books/{created['id']}")
    assert resp.status_code == 204
    assert resp.get_data() == b""

    resp = client.get(f"/books/{created['id']}")
    assert resp.status_code == 404

    resp = client.get("/books")
    assert resp.get_json() == []


def test_delete_book_not_found(client):
    resp = client.delete("/books/9999")
    assert resp.status_code == 404
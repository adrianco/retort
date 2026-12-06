"""Integration tests for the book collection REST API.

These exercise the full request/response cycle through Flask's test client:
status codes, JSON shapes, the author filter, and every validation rule.
"""

from __future__ import annotations


# ---------------------------------------------------------------------------
# Health check
# ---------------------------------------------------------------------------
def test_health_returns_ok(client):
    response = client.get("/health")
    assert response.status_code == 200
    assert response.get_json() == {"status": "ok"}


# ---------------------------------------------------------------------------
# POST /books — creation
# ---------------------------------------------------------------------------
def test_create_book_returns_201_and_persists_fields(client):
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
    data = response.get_json()
    assert data["title"] == "The Pragmatic Programmer"
    assert data["author"] == "Andrew Hunt"
    assert data["year"] == 1999
    assert data["isbn"] == "978-0201616224"
    assert isinstance(data["id"], int)


def test_create_book_without_optional_fields_succeeds(client):
    response = client.post("/books", json={"title": "Dune", "author": "Frank Herbert"})
    assert response.status_code == 201
    data = response.get_json()
    assert data["year"] is None
    assert data["isbn"] is None


def test_create_book_missing_title_is_rejected(client):
    response = client.post("/books", json={"author": "Someone"})
    assert response.status_code == 400
    assert "title" in response.get_json()["error"]


def test_create_book_missing_author_is_rejected(client):
    response = client.post("/books", json={"title": "Some Title"})
    assert response.status_code == 400
    assert "author" in response.get_json()["error"]


def test_create_book_empty_title_is_rejected(client):
    response = client.post("/books", json={"title": "   ", "author": "Someone"})
    assert response.status_code == 400


def test_create_book_with_invalid_json_body_is_rejected(client):
    response = client.post("/books", data="this is not json", content_type="application/json")
    assert response.status_code == 400


def test_create_book_with_unknown_field_is_rejected(client):
    response = client.post(
        "/books",
        json={"title": "X", "author": "Y", "genre": "scifi"},
    )
    assert response.status_code == 400
    assert "Unknown field" in response.get_json()["error"]


def test_create_book_with_non_integer_year_is_rejected(client):
    response = client.post(
        "/books",
        json={"title": "X", "author": "Y", "year": "not-a-number"},
    )
    assert response.status_code == 400


# ---------------------------------------------------------------------------
# GET /books — listing and filtering
# ---------------------------------------------------------------------------
def test_list_books_returns_all_created_books(client, sample_book):
    response = client.get("/books")
    assert response.status_code == 200
    books = response.get_json()
    assert isinstance(books, list)
    assert len(books) == 1
    assert books[0]["title"] == sample_book["title"]


def test_list_books_filter_by_author_returns_only_matches(client):
    client.post("/books", json={"title": "Storm Front", "author": "Butcher"})
    client.post("/books", json={"title": "Small Favor", "author": "Butcher"})
    client.post("/books", json={"title": "Proven Guilty", "author": "Butcher"})
    client.post("/books", json={"title": "American Gods", "author": "Gaiman"})

    response = client.get("/books?author=Butcher")
    assert response.status_code == 200
    books = response.get_json()
    assert len(books) == 3
    assert all(book["author"] == "Butcher" for book in books)


def test_list_books_filter_by_author_is_case_sensitive(client):
    client.post("/books", json={"title": "Stark", "author": "Russell"})
    response = client.get("/books?author=russell")
    assert response.status_code == 200
    assert response.get_json() == []


def test_list_books_filter_with_no_match_returns_empty_list(client):
    client.post("/books", json={"title": "X", "author": "Y"})
    response = client.get("/books?author=Nobody")
    assert response.status_code == 200
    assert response.get_json() == []


def test_list_books_returns_empty_list_with_no_books(client):
    response = client.get("/books")
    assert response.status_code == 200
    assert response.get_json() == []


# ---------------------------------------------------------------------------
# GET /books/<id> — retrieval
# ---------------------------------------------------------------------------
def test_get_existing_book_returns_the_saved_book(client, sample_book):
    response = client.get(f"/books/{sample_book['id']}")
    assert response.status_code == 200
    assert response.get_json() == sample_book


def test_get_missing_book_returns_404(client):
    response = client.get("/books/999999")
    assert response.status_code == 404
    assert response.get_json()["error"] == "Book 999999 not found"


def test_get_book_rejects_non_integer_id(client):
    response = client.get("/books/not-a-number")
    assert response.status_code == 404


# ---------------------------------------------------------------------------
# PUT /books/<id> — updates
# ---------------------------------------------------------------------------
def test_update_book_returns_updated_book(client, sample_book):
    response = client.put(
        f"/books/{sample_book['id']}",
        json={"title": "Pragmatic Programmer, New Edition", "year": 2020},
    )
    assert response.status_code == 200
    data = response.get_json()
    assert data["title"] == "Pragmatic Programmer, New Edition"
    assert data["year"] == 2020
    # untouched fields preserved
    assert data["author"] == "Andrew Hunt"
    assert data["isbn"] == "978-0201616224"


def test_update_book_persists_changes_in_later_reads(client, sample_book):
    client.put(f"/books/{sample_book['id']}", json={"year": 2021})
    response = client.get(f"/books/{sample_book['id']}")
    assert response.get_json()["year"] == 2021


def test_update_book_requires_a_json_body(client, sample_book):
    response = client.put(f"/books/{sample_book['id']}")
    assert response.status_code == 400


def test_update_book_with_invalid_year_is_rejected(client, sample_book):
    response = client.put(
        f"/books/{sample_book['id']}",
        json={"year": "old"},
    )
    assert response.status_code == 400


def test_update_book_with_unknown_field_is_rejected(client, sample_book):
    response = client.put(
        f"/books/{sample_book['id']}",
        json={"climate": "humid"},
    )
    assert response.status_code == 400


def test_update_missing_book_returns_404(client):
    response = client.put("/books/999999", json={"title": "X"})
    assert response.status_code == 404


# ---------------------------------------------------------------------------
# DELETE /books/<id> — removal
# ---------------------------------------------------------------------------
def test_delete_book_removes_it_from_the_collection(client, sample_book):
    response = client.delete(f"/books/{sample_book['id']}")
    assert response.status_code == 200
    assert response.get_json()["title"] == sample_book["title"]

    # The list is now empty.
    assert client.get("/books").get_json() == []

    # A subsequent GET confirms the removal.
    assert client.get(f"/books/{sample_book['id']}").status_code == 404


def test_delete_missing_book_returns_404(client):
    response = client.delete("/books/999999")
    assert response.status_code == 404
    assert response.get_json()["error"] == "Book 999999 not found"


# ---------------------------------------------------------------------------
# Routing / method handling
# ---------------------------------------------------------------------------
def test_unknown_route_returns_404_with_json_body(client):
    response = client.get("/books/12345/not-a-real-endpoint")
    assert response.status_code == 404
    assert response.is_json


def test_method_not_allowed_on_collection_route(client):
    response = client.delete("/books")
    assert response.status_code == 405
    assert response.is_json

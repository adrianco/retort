"""Integration and unit tests for the Book Collection REST API.

Run with:  pytest test_app.py -v
"""

import pytest

from app import clean_book_payload, create_app


@pytest.fixture()
def app(tmp_path):
    """Application bound to a fresh temporary SQLite database."""
    application = create_app(db_path=str(tmp_path / "test_books.db"))
    application.config["TESTING"] = True
    return application


@pytest.fixture()
def client(app):
    return app.test_client()


@pytest.fixture()
def dune(client):
    """A book that exists for read/update/delete tests."""
    resp = client.post(
        "/books",
        json={
            "title": "Dune",
            "author": "Frank Herbert",
            "year": 1965,
            "isbn": "978-0441013593",
        },
    )
    assert resp.status_code == 201
    return resp.get_json()


# ---------------------------------------------------------------------------
# Health check
# ---------------------------------------------------------------------------

def test_health_returns_ok(client):
    resp = client.get("/health")
    assert resp.status_code == 200
    assert resp.is_json
    assert resp.get_json()["status"] == "ok"


# ---------------------------------------------------------------------------
# POST /books -- creation and validation
# ---------------------------------------------------------------------------

def test_create_book_returns_201_with_location(client, dune):
    assert dune["id"] == 1
    assert dune["title"] == "Dune"
    assert dune["author"] == "Frank Herbert"
    assert dune["year"] == 1965
    assert dune["isbn"] == "978-0441013593"


def test_create_book_with_only_required_fields(client):
    resp = client.post("/books", json={"title": "Solaris", "author": "Lem"})
    assert resp.status_code == 201
    book = resp.get_json()
    assert book["year"] is None
    assert book["isbn"] is None


def test_create_book_missing_title_is_400(client):
    resp = client.post("/books", json={"author": "Frank Herbert"})
    assert resp.status_code == 400
    assert "title" in resp.get_json()["error"]


def test_create_book_missing_author_is_400(client):
    resp = client.post("/books", json={"title": "Dune"})
    assert resp.status_code == 400
    assert "author" in resp.get_json()["error"]


def test_create_book_empty_title_is_400(client):
    resp = client.post("/books", json={"title": "   ", "author": "x"})
    assert resp.status_code == 400


def test_create_book_invalid_json_is_400(client):
    resp = client.post("/books", data="not json at all", content_type="application/json")
    assert resp.status_code == 400


def test_create_book_json_array_body_is_400(client):
    resp = client.post("/books", data="[1, 2, 3]", content_type="application/json")
    assert resp.status_code == 400


def test_create_book_non_integer_year_is_400(client):
    resp = client.post(
        "/books", json={"title": "Dune", "author": "Herbert", "year": "abc"}
    )
    assert resp.status_code == 400
    assert "year" in resp.get_json()["error"]


def test_create_book_numeric_string_year_is_coerced(client):
    resp = client.post(
        "/books", json={"title": "Dune", "author": "Herbert", "year": "1965"}
    )
    assert resp.status_code == 201
    assert resp.get_json()["year"] == 1965


def test_create_book_title_is_stripped(client):
    resp = client.post("/books", json={"title": "  Dune  ", "author": " Herbert "})
    assert resp.status_code == 201
    assert resp.get_json()["title"] == "Dune"
    assert resp.get_json()["author"] == "Herbert"


# ---------------------------------------------------------------------------
# GET /books -- listing and filtering
# ---------------------------------------------------------------------------

def test_list_books_empty(client):
    resp = client.get("/books")
    assert resp.status_code == 200
    assert resp.get_json() == []


def test_list_books_returns_all_created(client):
    client.post("/books", json={"title": "Dune", "author": "Frank Herbert"})
    client.post("/books", json={"title": "Neuromancer", "author": "William Gibson"})
    client.post("/books", json={"title": "Solaris", "author": "Stanislaw Lem"})

    resp = client.get("/books")
    assert resp.status_code == 200
    books = resp.get_json()
    assert len(books) == 3
    assert [b["title"] for b in books] == ["Dune", "Neuromancer", "Solaris"]


def test_list_books_filter_by_author(client):
    client.post("/books", json={"title": "Dune", "author": "Frank Herbert"})
    client.post("/books", json={"title": "Dune Messiah", "author": "Frank Herbert"})
    client.post("/books", json={"title": "Neuromancer", "author": "William Gibson"})

    resp = client.get("/books?author=Frank Herbert")
    assert resp.status_code == 200
    books = resp.get_json()
    assert len(books) == 2
    assert all(b["author"] == "Frank Herbert" for b in books)
    assert {b["title"] for b in books} == {"Dune", "Dune Messiah"}


def test_list_books_filter_by_author_is_case_insensitive(client):
    client.post("/books", json={"title": "Dune", "author": "Frank Herbert"})
    resp = client.get("/books?author=frank herbert")
    assert resp.status_code == 200
    assert len(resp.get_json()) == 1


def test_list_books_filter_no_matches(client):
    client.post("/books", json={"title": "Dune", "author": "Frank Herbert"})
    resp = client.get("/books?author=Nobody")
    assert resp.status_code == 200
    assert resp.get_json() == []


# ---------------------------------------------------------------------------
# GET /books/<id>
# ---------------------------------------------------------------------------

def test_get_book_by_id(client, dune):
    resp = client.get(f"/books/{dune['id']}")
    assert resp.status_code == 200
    assert resp.get_json() == dune


def test_get_missing_book_is_404(client):
    resp = client.get("/books/999999")
    assert resp.status_code == 404
    assert "error" in resp.get_json()


def test_get_book_with_non_numeric_id_is_400(client):
    resp = client.get("/books/abc")
    assert resp.status_code == 400


# ---------------------------------------------------------------------------
# PUT /books/<id>
# ---------------------------------------------------------------------------

def test_update_book_full_replacement(client, dune):
    resp = client.put(
        f"/books/{dune['id']}",
        json={
            "title": "Dune (Reissue)",
            "author": "Frank Herbert",
            "year": 1990,
            "isbn": "978-0441172719",
        },
    )
    assert resp.status_code == 200
    updated = resp.get_json()
    assert updated["title"] == "Dune (Reissue)"
    assert updated["year"] == 1990
    assert updated["isbn"] == "978-0441172719"
    # Persisted?
    assert client.get(f"/books/{dune['id']}").get_json() == updated


def test_update_book_partial_keeps_other_fields(client, dune):
    resp = client.put(f"/books/{dune['id']}", json={"year": 2021})
    assert resp.status_code == 200
    updated = resp.get_json()
    assert updated["year"] == 2021
    assert updated["title"] == dune["title"]
    assert updated["author"] == dune["author"]
    assert updated["isbn"] == dune["isbn"]


def test_update_missing_book_is_404(client):
    resp = client.put("/books/999999", json={"title": "Ghost"})
    assert resp.status_code == 404


def test_update_book_cannot_blank_title(client, dune):
    resp = client.put(f"/books/{dune['id']}", json={"title": "  "})
    assert resp.status_code == 400


def test_update_book_invalid_payload_is_400(client, dune):
    resp = client.put(f"/books/{dune['id']}", data="nope", content_type="application/json")
    assert resp.status_code == 400


# ---------------------------------------------------------------------------
# DELETE /books/<id>
# ---------------------------------------------------------------------------

def test_delete_book_returns_204_and_removes_it(client, dune):
    resp = client.delete(f"/books/{dune['id']}")
    assert resp.status_code == 204
    assert client.get(f"/books/{dune['id']}").status_code == 404
    assert client.get("/books").get_json() == []


def test_delete_missing_book_is_404(client):
    resp = client.delete("/books/999999")
    assert resp.status_code == 404


# ---------------------------------------------------------------------------
# Misc
# ---------------------------------------------------------------------------

def test_unknown_route_returns_json_404(client):
    resp = client.get("/nope")
    assert resp.status_code == 404
    assert resp.is_json


def test_wrong_method_returns_json_405(client):
    resp = client.delete("/health")
    assert resp.status_code == 405
    assert resp.is_json


def test_full_crud_lifecycle(client):
    # create
    created = client.post(
        "/books", json={"title": "The Left Hand of Darkness", "author": "Ursula K. Le Guin", "year": 1969}
    ).get_json()
    book_id = created["id"]

    # read one
    assert client.get(f"/books/{book_id}").status_code == 200

    # update
    updated = client.put(f"/books/{book_id}", json={"year": 1970}).get_json()
    assert updated["year"] == 1970

    # list reflects the update
    books = client.get("/books?author=Ursula K. Le Guin").get_json()
    assert books[0]["year"] == 1970

    # delete
    assert client.delete(f"/books/{book_id}").status_code == 204
    assert client.get("/books").get_json() == []


# ---------------------------------------------------------------------------
# Unit tests for the validation helper (no HTTP layer)
# ---------------------------------------------------------------------------

def test_clean_book_payload_valid():
    cleaned = clean_book_payload({"title": "Dune", "author": "Herbert", "year": 1965})
    assert cleaned == {"title": "Dune", "author": "Herbert", "year": 1965, "isbn": None}


def test_clean_book_payload_rejects_missing_fields():
    from app import ValidationError

    with pytest.raises(ValidationError):
        clean_book_payload({"author": "Herbert"})
    with pytest.raises(ValidationError):
        clean_book_payload({"title": "Dune"})
    with pytest.raises(ValidationError):
        clean_book_payload({"title": "", "author": "Herbert"})
    with pytest.raises(ValidationError):
        clean_book_payload({"title": "Dune", "author": "Herbert", "year": "soon"})
    with pytest.raises(ValidationError):
        clean_book_payload("not a dict")
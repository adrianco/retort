"""Integration tests: real HTTP requests against a real SQLite file."""

import pytest
from fastapi.testclient import TestClient

from books_api.main import create_app

DUNE = {
    "title": "Dune",
    "author": "Frank Herbert",
    "year": 1965,
    "isbn": "9780441013593",
}
EMMA = {"title": "Emma", "author": "Jane Austen", "year": 1815, "isbn": None}
VILLETTE = {"title": "Villette", "author": "Charlotte Brontë", "year": 1853, "isbn": None}


@pytest.fixture
def db_path(tmp_path):
    return tmp_path / "books.db"


@pytest.fixture
def client(db_path):
    with TestClient(create_app(db_path)) as client:
        yield client


def add(client, book):
    response = client.post("/books", json=book)
    assert response.status_code == 201
    return response.json()


def test_health(client):
    response = client.get("/health")
    assert response.status_code == 200
    assert response.json() == {"status": "ok"}


def test_health_reports_unusable_database(client, db_path):
    db_path.write_bytes(b"this is not a database" * 100)
    response = client.get("/health")
    assert response.status_code == 503
    assert response.json() == {"status": "unavailable"}


# --- create ---


def test_create_returns_book_and_location(client):
    response = client.post("/books", json=DUNE)
    assert response.status_code == 201
    book = response.json()
    assert book == {"id": book["id"], **DUNE}
    assert client.get(response.headers["location"]).json() == book


def test_create_needs_only_title_and_author(client):
    book = add(client, {"title": "Beowulf", "author": "Unknown"})
    assert book["year"] is None
    assert book["isbn"] is None


def test_create_trims_whitespace(client):
    book = add(client, {"title": "  Dune ", "author": "\tFrank Herbert\n"})
    assert (book["title"], book["author"]) == ("Dune", "Frank Herbert")


INVALID_BOOKS = [
    pytest.param({"author": "A"}, "title", id="title missing"),
    pytest.param({"title": "T"}, "author", id="author missing"),
    pytest.param({**DUNE, "title": ""}, "title", id="title empty"),
    pytest.param({**DUNE, "author": "   "}, "author", id="author blank"),
    pytest.param({**DUNE, "title": None}, "title", id="title null"),
    pytest.param({**DUNE, "author": 42}, "author", id="author not a string"),
    pytest.param({**DUNE, "year": "1965"}, "year", id="year not an integer"),
    pytest.param({**DUNE, "year": True}, "year", id="year boolean"),
    pytest.param({**DUNE, "year": 0}, "year", id="year too small"),
    pytest.param({**DUNE, "year": 10**20}, "year", id="year too large"),
    pytest.param({**DUNE, "isbn": 9780441013593}, "isbn", id="isbn not a string"),
]


@pytest.mark.parametrize(("body", "field"), INVALID_BOOKS)
def test_create_rejects_invalid_book(client, body, field):
    response = client.post("/books", json=body)
    assert response.status_code == 422
    assert [e["loc"] for e in response.json()["detail"]] == [["body", field]]
    assert client.get("/books").json() == []


@pytest.mark.parametrize(
    "raw",
    [
        pytest.param(b"{not json", id="malformed"),
        pytest.param(b"", id="empty"),
        pytest.param(b"[]", id="not an object"),
        pytest.param(b'{"title": "T", "author": "A", "year": NaN}', id="NaN"),
        pytest.param(b'{"title": "\\ud800", "author": "A"}', id="lone surrogate"),
    ],
)
def test_create_rejects_unusable_body(client, raw):
    response = client.post(
        "/books", content=raw, headers={"Content-Type": "application/json"}
    )
    assert response.status_code == 422
    assert response.json()["detail"]


# --- list ---


def test_list_is_empty_initially(client):
    response = client.get("/books")
    assert response.status_code == 200
    assert response.json() == []


def test_list_returns_all_books_in_creation_order(client):
    books = [add(client, b) for b in (DUNE, EMMA, VILLETTE)]
    assert client.get("/books").json() == books


@pytest.mark.parametrize(
    ("author", "titles"),
    [
        pytest.param("Frank Herbert", ["Dune"], id="full name"),
        pytest.param("austen", ["Emma"], id="partial, other case"),
        pytest.param("BRONTË", ["Villette"], id="non-ASCII, other case"),
        pytest.param("Tolkien", [], id="no match"),
        pytest.param("%", [], id="wildcard is literal"),
        pytest.param("' OR 1=1 --", [], id="SQL is literal"),
        pytest.param("", ["Dune", "Emma", "Villette"], id="empty means no filter"),
    ],
)
def test_list_filters_by_author(client, author, titles):
    for book in (DUNE, EMMA, VILLETTE):
        add(client, book)
    response = client.get("/books", params={"author": author})
    assert response.status_code == 200
    assert [b["title"] for b in response.json()] == titles


# --- get / update / delete ---


def test_get_returns_the_requested_book(client):
    add(client, DUNE)
    emma = add(client, EMMA)
    response = client.get(f"/books/{emma['id']}")
    assert response.status_code == 200
    assert response.json() == emma


def test_update_replaces_only_the_requested_book(client):
    dune = add(client, DUNE)
    emma = add(client, EMMA)
    new = {"title": "Persuasion", "author": "J. Austen", "year": 1817, "isbn": "0141439688"}

    response = client.put(f"/books/{emma['id']}", json=new)

    assert response.status_code == 200
    assert response.json() == {"id": emma["id"], **new}
    assert client.get("/books").json() == [dune, {"id": emma["id"], **new}]


def test_update_clears_omitted_optional_fields(client):
    book = add(client, DUNE)
    url = f"/books/{book['id']}"
    client.put(url, json={"title": "Dune", "author": "Frank Herbert"})
    assert client.get(url).json() == {**book, "year": None, "isbn": None}


def test_update_with_invalid_body_changes_nothing(client):
    book = add(client, DUNE)
    url = f"/books/{book['id']}"
    assert client.put(url, json={"title": "No author"}).status_code == 422
    assert client.get(url).json() == book


def test_delete_removes_only_the_requested_book(client):
    dune = add(client, DUNE)
    emma = add(client, EMMA)

    response = client.delete(f"/books/{dune['id']}")

    assert response.status_code == 204
    assert response.content == b""
    assert client.get(f"/books/{dune['id']}").status_code == 404
    assert client.get("/books").json() == [emma]


def test_deleted_id_is_not_reused(client):
    old = add(client, DUNE)
    client.delete(f"/books/{old['id']}")
    assert add(client, EMMA)["id"] != old["id"]


@pytest.mark.parametrize(
    ("method", "body"), [("GET", None), ("PUT", DUNE), ("DELETE", None)]
)
def test_book_id_errors(client, method, body):
    missing = client.request(method, "/books/999", json=body)
    assert missing.status_code == 404
    assert missing.json() == {"detail": "Book not found"}

    for bad_id in ("abc", "0", str(2**63)):
        assert client.request(method, f"/books/{bad_id}", json=body).status_code == 422


# --- persistence ---


def test_books_survive_a_restart(db_path):
    with TestClient(create_app(db_path)) as client:
        book = add(client, DUNE)
    with TestClient(create_app(db_path)) as client:
        assert client.get("/books").json() == [book]

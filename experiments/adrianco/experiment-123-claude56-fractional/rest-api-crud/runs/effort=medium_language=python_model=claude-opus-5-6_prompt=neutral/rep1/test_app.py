import sqlite3

import pytest

from app import create_app

DUNE = {"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441013593"}


@pytest.fixture
def db_path(tmp_path):
    return str(tmp_path / "test.db")


@pytest.fixture
def client(db_path):
    return create_app(db_path).test_client()


def add(client, **overrides):
    response = client.post("/books", json={**DUNE, **overrides})
    assert response.status_code == 201
    return response.get_json()


def test_health(client):
    response = client.get("/health")
    assert response.status_code == 200
    assert response.get_json() == {"status": "ok"}


def test_health_reports_broken_database(client, db_path):
    conn = sqlite3.connect(db_path)
    conn.execute("DROP TABLE books")
    conn.close()
    assert client.get("/health").status_code == 503


def test_create_and_get(client):
    response = client.post("/books", json=DUNE)
    assert response.status_code == 201
    book = response.get_json()
    assert book == {"id": book["id"], **DUNE}

    fetched = client.get(response.headers["Location"])
    assert fetched.status_code == 200
    assert fetched.get_json() == book


def test_create_with_required_fields_only(client):
    response = client.post("/books", json={"title": " Emma ", "author": "Jane Austen"})
    assert response.status_code == 201
    book = response.get_json()
    assert (book["title"], book["year"], book["isbn"]) == ("Emma", None, None)


@pytest.mark.parametrize(
    "overrides, field",
    [
        ({"title": None}, "title"),
        ({"title": "   "}, "title"),
        ({"title": 42}, "title"),
        ({"title": "\ud800"}, "title"),
        ({"author": None}, "author"),
        ({"author": ""}, "author"),
        ({"year": "1965"}, "year"),
        ({"year": True}, "year"),
        ({"year": -1}, "year"),
        ({"year": 10**30}, "year"),
        ({"isbn": 9780441013593}, "isbn"),
    ],
)
def test_invalid_fields_rejected_on_create_and_update(client, overrides, field):
    book = add(client)
    payload = {**DUNE, **overrides}
    for response in (
        client.post("/books", json=payload),
        client.put(f"/books/{book['id']}", json=payload),
    ):
        assert response.status_code == 400
        assert list(response.get_json()["details"]) == [field]
    assert client.get("/books").get_json() == [book]


def test_all_missing_fields_reported_together(client):
    response = client.post("/books", json={})
    assert response.status_code == 400
    assert set(response.get_json()["details"]) == {"title", "author"}


@pytest.mark.parametrize(
    "kwargs, status",
    [
        ({"data": "{oops", "content_type": "application/json"}, 400),
        ({"json": ["not", "an", "object"]}, 400),
        ({"data": "title=Dune", "content_type": "text/plain"}, 415),
    ],
)
def test_bad_request_bodies(client, kwargs, status):
    response = client.post("/books", **kwargs)
    assert response.status_code == status
    assert response.get_json()["error"]


def test_list_and_author_filter(client):
    assert client.get("/books").get_json() == []
    dune = add(client)
    germinal = add(client, title="Germinal", author="Émile Zola")

    def listed(**query):
        response = client.get("/books", query_string=query)
        assert response.status_code == 200
        return response.get_json()

    assert listed() == [dune, germinal]
    assert listed(author="Frank Herbert") == [dune]
    assert listed(author="herbert") == [dune]
    assert listed(author="ÉMILE") == [germinal]
    assert listed(author="%") == []
    assert listed(author="' OR 1=1 --") == []
    assert listed(author="") == [dune, germinal]


def test_update_replaces_book(client):
    book = add(client)
    other = add(client, title="Other")
    url = f"/books/{book['id']}"
    response = client.put(url, json={"title": "Dune Messiah", "author": "F. Herbert"})
    expected = {
        "id": book["id"], "title": "Dune Messiah", "author": "F. Herbert",
        "year": None, "isbn": None,
    }
    assert response.status_code == 200
    assert response.get_json() == expected
    assert client.get("/books").get_json() == [expected, other]


def test_delete(client):
    book = add(client)
    other = add(client, title="Other")
    url = f"/books/{book['id']}"
    response = client.delete(url)
    assert response.status_code == 204
    assert response.data == b""
    assert client.get(url).status_code == 404
    assert client.get("/books").get_json() == [other]


@pytest.mark.parametrize("book_id", ["999", str(10**30), "abc"])
def test_unknown_book_is_404(client, book_id):
    url = f"/books/{book_id}"
    for response in (client.get(url), client.put(url, json=DUNE), client.delete(url)):
        assert response.status_code == 404
        assert response.get_json()["error"]


def test_method_not_allowed_is_json(client):
    response = client.patch("/books")
    assert response.status_code == 405
    assert response.get_json()["error"]
    assert "POST" in response.headers["Allow"]


def test_data_persists_across_restarts(client, db_path):
    book = add(client)
    assert create_app(db_path).test_client().get("/books").get_json() == [book]

import pytest
from app import create_app


@pytest.fixture
def client(tmp_path):
    return create_app(str(tmp_path / "test.db")).test_client()


def make(client, **kw):
    body = {"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "123"}
    body.update(kw)
    return client.post("/books", json=body)


def test_health(client):
    r = client.get("/health")
    assert r.status_code == 200 and r.json == {"status": "ok"}


def test_create_and_get(client):
    r = make(client)
    assert r.status_code == 201
    book = r.json
    assert book["id"] and book["title"] == "Dune"
    assert client.get(f"/books/{book['id']}").json == book


def test_validation(client):
    assert client.post("/books", json={"author": "x"}).status_code == 400
    assert client.post("/books", json={"title": "x", "author": "  "}).status_code == 400
    assert client.post("/books", json={"title": "x", "author": "y", "year": "abc"}).status_code == 400
    assert client.post("/books", data="notjson").status_code == 400


def test_list_and_author_filter(client):
    make(client)
    make(client, title="Emma", author="Jane Austen")
    assert len(client.get("/books").json) == 2
    r = client.get("/books?author=Jane Austen").json
    assert [b["title"] for b in r] == ["Emma"]


def test_update(client):
    bid = make(client).json["id"]
    r = client.put(f"/books/{bid}", json={"year": 1966})
    assert r.status_code == 200 and r.json["year"] == 1966 and r.json["title"] == "Dune"
    assert client.put(f"/books/{bid}", json={"title": ""}).status_code == 400
    assert client.put("/books/999", json={"title": "x"}).status_code == 404


def test_delete(client):
    bid = make(client).json["id"]
    assert client.delete(f"/books/{bid}").status_code == 204
    assert client.get(f"/books/{bid}").status_code == 404
    assert client.delete(f"/books/{bid}").status_code == 404

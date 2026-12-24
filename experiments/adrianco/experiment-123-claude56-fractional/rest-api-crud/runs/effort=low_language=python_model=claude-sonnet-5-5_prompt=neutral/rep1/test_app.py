import pytest
from app import create_app


@pytest.fixture
def client(tmp_path):
    return create_app(str(tmp_path / "t.db")).test_client()


def mk(c, **kw):
    d = {"title": "T", "author": "A", "year": 2000, "isbn": "1"}
    d.update(kw)
    return c.post("/books", json=d)


def test_health(client):
    assert client.get("/health").json == {"status": "ok"}


def test_create_and_get(client):
    r = mk(client)
    assert r.status_code == 201
    got = client.get(f"/books/{r.json['id']}")
    assert got.status_code == 200 and got.json["title"] == "T"


def test_validation(client):
    assert mk(client, title="").status_code == 400
    assert client.post("/books", json={"title": "x"}).status_code == 400
    assert mk(client, year="abc").status_code == 400


def test_list_filter(client):
    mk(client, author="A")
    mk(client, author="B")
    assert len(client.get("/books").json) == 2
    assert len(client.get("/books?author=B").json) == 1


def test_update_delete(client):
    i = mk(client).json["id"]
    assert client.put(f"/books/{i}", json={"title": "N", "author": "A"}).json["title"] == "N"
    assert client.put(f"/books/{i}", json={"title": ""}).status_code == 400
    assert client.delete(f"/books/{i}").status_code == 204
    assert client.get(f"/books/{i}").status_code == 404
    assert client.delete(f"/books/{i}").status_code == 404

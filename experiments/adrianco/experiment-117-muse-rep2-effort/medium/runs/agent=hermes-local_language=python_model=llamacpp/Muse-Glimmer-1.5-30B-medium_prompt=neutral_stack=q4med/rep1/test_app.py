import pytest

from app import create_app


@pytest.fixture()
def client(tmp_path):
    app = create_app(str(tmp_path / "test.db"))
    app.config["TESTING"] = True
    return app.test_client()


def make_book(client, **overrides):
    payload = {"title": "The Hobbit", "author": "J.R.R. Tolkien",
               "year": 1937, "isbn": "978-0-345-33401-8"}
    payload.update(overrides)
    resp = client.post("/books", json=payload)
    assert resp.status_code == 201, resp.get_json()
    return resp.get_json()


def test_health(client):
    resp = client.get("/health")
    assert resp.status_code == 200
    assert resp.get_json() == {"status": "ok"}


def test_create_and_get_book(client):
    book = make_book(client)
    assert book["id"] == 1
    assert book["title"] == "The Hobbit" and book["author"] == "J.R.R. Tolkien"
    resp = client.get(f"/books/{book['id']}")
    assert resp.status_code == 200
    assert resp.get_json() == book


def test_create_validation_requires_title_and_author(client):
    assert client.post("/books", json={"author": "X"}).status_code == 400
    assert client.post("/books", json={"title": "X"}).status_code == 400
    assert client.post("/books", json={"title": "  ", "author": "X"}).status_code == 400
    assert client.post("/books", json={"title": "X", "author": "Y", "year": "1937"}).status_code == 400
    assert client.post("/books", data="not json", content_type="application/json").status_code == 400
    # Optional fields may be omitted.
    assert client.post("/books", json={"title": "X", "author": "Y"}).status_code == 201


def test_list_and_author_filter(client):
    make_book(client, title="The Hobbit", author="J.R.R. Tolkien")
    make_book(client, title="Dune", author="Frank Herbert")
    make_book(client, title="The Fellowship of the Ring", author="J.R.R. Tolkien")
    all_books = client.get("/books").get_json()
    assert len(all_books) == 3
    filtered = client.get("/books?author=Tolkien").get_json()
    assert len(filtered) == 2
    assert all("Tolkien" in b["author"] for b in filtered)
    assert client.get("/books?author=Nobody").get_json() == []


def test_get_missing_book_returns_404(client):
    assert client.get("/books/999").status_code == 404


def test_update_book(client):
    book = make_book(client)
    resp = client.put(f"/books/{book['id']}",
                      json={"title": "The Hobbit (Revised)", "author": "J.R.R. Tolkien",
                            "year": 1951, "isbn": "978-0-345-33401-8"})
    assert resp.status_code == 200
    assert resp.get_json()["year"] == 1951
    assert client.get(f"/books/{book['id']}").get_json()["title"] == "The Hobbit (Revised)"
    # Partial update preserves other fields; invalid merged value rejected.
    assert client.put(f"/books/{book['id']}", json={"title": "H"}).get_json()["author"] == "J.R.R. Tolkien"
    assert client.put(f"/books/{book['id']}", json={"author": ""}).status_code == 400
    assert client.put("/books/999", json={"title": "X", "author": "Y"}).status_code == 404


def test_delete_book(client):
    book = make_book(client)
    assert client.delete(f"/books/{book['id']}").status_code == 204
    assert client.get(f"/books/{book['id']}").status_code == 404
    assert client.delete(f"/books/{book['id']}").status_code == 404
    assert client.get("/books").get_json() == []


def test_data_persists_across_app_instances(tmp_path):
    db = str(tmp_path / "persist.db")
    make_book(create_app(db).test_client())
    client2 = create_app(db).test_client()
    assert len(client2.get("/books").get_json()) == 1

import http.client
import threading

from bookstore.server import MAX_BODY_BYTES


# ------------------------------------------------------------------ health
def test_health(client):
    status, body, headers = client.get("/health")
    assert status == 200
    assert body == {"status": "ok", "database": "ok"}
    assert headers["Content-Type"].startswith("application/json")


# ------------------------------------------------------------------ create
def test_create_book(client):
    status, body, headers = client.post(
        "/books", {"title": "Dune", "author": "Frank Herbert", "year": 1965,
                   "isbn": "978-0441013593"})
    assert status == 201
    assert body["id"] == 1
    assert body["title"] == "Dune" and body["author"] == "Frank Herbert"
    assert body["year"] == 1965 and body["isbn"] == "978-0441013593"
    assert headers["Location"] == "/books/1"
    assert "created_at" in body and "updated_at" in body


def test_create_requires_title_and_author(client):
    status, body, _ = client.post("/books", {"year": 2000})
    assert status == 400
    assert body["error"] == "Validation failed"
    assert set(body["details"]) == {"title", "author"}
    # nothing was stored
    assert client.get("/books")[1] == []


def test_create_rejects_bad_types(client):
    status, body, _ = client.post("/books", {"title": "T", "author": "A", "year": "old"})
    assert status == 400 and "year" in body["details"]


def test_create_malformed_json(client):
    status, body, _ = client.post("/books", raw=b"{not json",
                                  headers={"Content-Type": "application/json"})
    assert status == 400 and "Malformed JSON" in body["error"]


def test_create_empty_body(client):
    status, body, _ = client.post("/books", raw=b"")
    assert status == 400


def test_create_non_object_body(client):
    status, body, _ = client.post("/books", ["title", "author"])
    assert status == 400 and "body" in body["details"]


def test_create_body_too_large(client):
    status, body, _ = client.post("/books", raw=b"x" * (MAX_BODY_BYTES + 1))
    assert status == 413


# -------------------------------------------------------------------- read
def test_list_books(client, make_book):
    assert client.get("/books") == (200, [], client.get("/books")[2])
    make_book(title="Dune")
    make_book(title="Emma", author="Jane Austen", year=1815, isbn=None)
    status, body, _ = client.get("/books")
    assert status == 200
    assert [b["title"] for b in body] == ["Dune", "Emma"]


def test_list_filter_by_author(client, make_book):
    make_book(title="Dune", author="Frank Herbert")
    make_book(title="Children of Dune", author="Frank Herbert")
    make_book(title="Emma", author="Jane Austen")

    status, body, _ = client.get("/books?author=Frank%20Herbert")
    assert status == 200
    assert [b["title"] for b in body] == ["Dune", "Children of Dune"]

    _, body, _ = client.get("/books?author=jane+austen")  # case-insensitive
    assert [b["title"] for b in body] == ["Emma"]

    _, body, _ = client.get("/books?author=Nobody")
    assert body == []

    _, body, _ = client.get("/books?author=")  # empty filter = no filter
    assert len(body) == 3


def test_get_book(client, make_book):
    created = make_book()
    status, body, _ = client.get(f"/books/{created['id']}")
    assert status == 200 and body == created


def test_get_missing_book(client):
    status, body, _ = client.get("/books/999")
    assert status == 404 and "not found" in body["error"]


def test_get_non_numeric_id(client):
    assert client.get("/books/abc")[0] == 404


# ------------------------------------------------------------------ update
def test_update_book_full(client, make_book):
    created = make_book()
    status, body, _ = client.put(f"/books/{created['id']}", {
        "title": "Dune Messiah", "author": "Frank Herbert", "year": 1969,
        "isbn": "978-0593098233"})
    assert status == 200
    assert body["title"] == "Dune Messiah" and body["year"] == 1969
    assert body["isbn"] == "978-0593098233"
    assert body["created_at"] == created["created_at"]
    assert client.get(f"/books/{created['id']}")[1] == body


def test_update_book_partial_keeps_other_fields(client, make_book):
    created = make_book()
    status, body, _ = client.put(f"/books/{created['id']}", {"year": 1966})
    assert status == 200
    assert body["year"] == 1966
    assert body["title"] == created["title"] and body["author"] == created["author"]


def test_update_validation(client, make_book):
    created = make_book()
    status, body, _ = client.put(f"/books/{created['id']}", {"title": "", "author": "  "})
    assert status == 400 and set(body["details"]) == {"title", "author"}
    assert client.get(f"/books/{created['id']}")[1] == created  # unchanged


def test_update_missing_book(client):
    status, _, _ = client.put("/books/42", {"title": "T", "author": "A"})
    assert status == 404


# ------------------------------------------------------------------ delete
def test_delete_book(client, make_book):
    created = make_book()
    status, body, _ = client.delete(f"/books/{created['id']}")
    assert status == 204 and body is None
    assert client.get(f"/books/{created['id']}")[0] == 404
    assert client.delete(f"/books/{created['id']}")[0] == 404


# ------------------------------------------------------------------ routing
def test_unknown_route(client):
    status, body, _ = client.get("/nope")
    assert status == 404 and "error" in body


def test_method_not_allowed(client, make_book):
    status, _, headers = client.request("DELETE", "/books")
    assert status == 405 and headers["Allow"] == "GET, POST"
    created = make_book()
    status, _, headers = client.request("PATCH", f"/books/{created['id']}", body={})
    assert status == 405 and headers["Allow"] == "DELETE, GET, PUT"


def test_trailing_slash_accepted(client, make_book):
    created = make_book()
    assert client.get("/books/")[0] == 200
    assert client.get(f"/books/{created['id']}/")[0] == 200


def test_ids_are_not_reused(client, make_book):
    first = make_book()
    client.delete(f"/books/{first['id']}")
    assert make_book()["id"] == first["id"] + 1


def test_keep_alive_connection_survives_errors(server):
    """Several requests, including error responses, over one HTTP/1.1 connection."""
    host, port = server.server_address[:2]
    conn = http.client.HTTPConnection(host, port, timeout=5)
    try:
        for method, path, body, expected in [
            ("POST", "/books", b'{"title": "T", "author": "A"}', 201),
            ("POST", "/books", b'{"title": ""}', 400),
            ("GET", "/books/999", None, 404),
            ("GET", "/books/1", None, 200),
        ]:
            conn.request(method, path, body=body)
            resp = conn.getresponse()
            resp.read()
            assert resp.status == expected
    finally:
        conn.close()


def test_concurrent_creates(client):
    errors = []

    def worker(n):
        status, _, _ = client.post("/books", {"title": f"Book {n}", "author": "Many"})
        if status != 201:
            errors.append(status)

    threads = [threading.Thread(target=worker, args=(i,)) for i in range(20)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert errors == []
    _, body, _ = client.get("/books?author=Many")
    assert len(body) == 20 and len({b["id"] for b in body}) == 20

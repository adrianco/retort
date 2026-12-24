import json
import threading
import urllib.error
import urllib.request

import pytest

from books_api import BooksApp, serve


@pytest.fixture
def server(tmp_path):
    srv = serve(port=0, db_path=str(tmp_path / "t.db"), quiet=True)
    t = threading.Thread(target=srv.serve_forever, daemon=True)
    t.start()
    yield f"http://127.0.0.1:{srv.server_port}"
    srv.shutdown()
    srv.server_close()


def call(base, method, path, body=None, raw=None):
    data = raw if raw is not None else (json.dumps(body).encode() if body is not None else None)
    req = urllib.request.Request(base + path, data=data, method=method)
    try:
        with urllib.request.urlopen(req) as r:
            txt = r.read()
            return r.status, (json.loads(txt) if txt else None)
    except urllib.error.HTTPError as e:
        txt = e.read()
        return e.code, (json.loads(txt) if txt else None)


BOOK = {"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441013593"}


def test_health(server):
    assert call(server, "GET", "/health") == (200, {"status": "ok"})


def test_create_and_get(server):
    s, b = call(server, "POST", "/books", BOOK)
    assert s == 201 and b["id"] == 1 and b["title"] == "Dune" and b["year"] == 1965
    assert call(server, "GET", "/books/1") == (200, b)


def test_create_minimal_book(server):
    s, b = call(server, "POST", "/books", {"title": "T", "author": "A"})
    assert s == 201 and b["year"] is None and b["isbn"] is None


@pytest.mark.parametrize("payload", [
    {"author": "A"}, {"title": "T"}, {"title": "  ", "author": "A"},
    {"title": 5, "author": "A"}, {"title": "T", "author": "A", "year": "1999"},
    {"title": "T", "author": "A", "year": True}, {"title": "T", "author": "A", "isbn": 12},
])
def test_create_validation(server, payload):
    s, b = call(server, "POST", "/books", payload)
    assert s == 422 and "error" in b
    assert call(server, "GET", "/books") == (200, [])


def test_malformed_and_non_object_body(server):
    assert call(server, "POST", "/books", raw=b"{nope")[0] == 400
    assert call(server, "POST", "/books", raw=b"[1]")[0] == 400
    assert call(server, "POST", "/books")[0] == 400


def test_list_and_author_filter(server):
    call(server, "POST", "/books", BOOK)
    call(server, "POST", "/books", {"title": "Emma", "author": "Jane Austen"})
    call(server, "POST", "/books", {"title": "Persuasion", "author": "Jane Austen"})
    s, all_ = call(server, "GET", "/books")
    assert s == 200 and len(all_) == 3
    s, austen = call(server, "GET", "/books?author=Jane%20Austen")
    assert [b["title"] for b in austen] == ["Emma", "Persuasion"]
    assert call(server, "GET", "/books?author=Nobody") == (200, [])


def test_update(server):
    call(server, "POST", "/books", BOOK)
    s, b = call(server, "PUT", "/books/1", {"title": "Dune Messiah", "author": "Frank Herbert", "year": 1969})
    assert s == 200 and b["title"] == "Dune Messiah" and b["year"] == 1969 and b["isbn"] is None
    assert call(server, "GET", "/books/1")[1]["title"] == "Dune Messiah"
    assert call(server, "PUT", "/books/1", {"title": "x"})[0] == 422
    assert call(server, "PUT", "/books/99", {"title": "x", "author": "y"})[0] == 404


def test_delete(server):
    call(server, "POST", "/books", BOOK)
    assert call(server, "DELETE", "/books/1") == (204, None)
    assert call(server, "GET", "/books/1")[0] == 404
    assert call(server, "DELETE", "/books/1")[0] == 404


def test_not_found_and_method_not_allowed(server):
    assert call(server, "GET", "/books/42")[0] == 404
    assert call(server, "GET", "/books/abc")[0] == 404
    assert call(server, "GET", "/nope")[0] == 404
    assert call(server, "DELETE", "/books")[0] == 405
    assert call(server, "POST", "/health", {})[0] == 405


def test_persistence_across_app_instances(tmp_path):
    db = str(tmp_path / "p.db")
    s = serve(port=0, db_path=db, quiet=True)
    threading.Thread(target=s.serve_forever, daemon=True).start()
    call(f"http://127.0.0.1:{s.server_port}", "POST", "/books", BOOK)
    s.shutdown(); s.server_close()
    with BooksApp(db)._conn() as c:
        assert c.execute("SELECT COUNT(*) FROM books").fetchone()[0] == 1

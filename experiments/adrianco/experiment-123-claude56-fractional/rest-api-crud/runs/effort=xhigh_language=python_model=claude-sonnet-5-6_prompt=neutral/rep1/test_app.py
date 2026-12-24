"""Tests for the book API.

Most tests call the WSGI app in-process (wrapped in ``wsgiref.validate`` to
check protocol compliance); the last one goes through a real HTTP server.
"""

import io
import json
import threading
import urllib.error
import urllib.request
from urllib.parse import urlencode
from wsgiref.util import setup_testing_defaults
from wsgiref.validate import validator

import pytest

from app import MAX_BODY_BYTES, create_app
from server import build_server

DUNE = {"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441013593"}
EMMA = {"title": "Emma", "author": "Jane Austen", "year": 1815, "isbn": "9780141439587"}


class Client:
    def __init__(self, app):
        self.app = validator(app)

    def request(self, method, path, body=None, query="", environ_extra=None):
        """Return ``(status_code, headers, decoded_json_or_None)``."""
        if body is None:
            raw = b""
        elif isinstance(body, bytes):
            raw = body
        else:
            raw = json.dumps(body).encode()

        environ = {
            "REQUEST_METHOD": method,
            "SCRIPT_NAME": "",
            "PATH_INFO": path,
            "QUERY_STRING": query,
            "CONTENT_LENGTH": str(len(raw)),
            "wsgi.input": io.BytesIO(raw),
        }
        environ.update(environ_extra or {})
        setup_testing_defaults(environ)

        response = {}

        def start_response(status, headers, exc_info=None):
            response["status"] = int(status.split()[0])
            response["headers"] = dict(headers)

        result = self.app(environ, start_response)
        try:
            payload = b"".join(result)
        finally:
            result.close()
        data = json.loads(payload) if payload else None
        return response["status"], response["headers"], data


@pytest.fixture
def db_path(tmp_path):
    return tmp_path / "books.db"


@pytest.fixture
def client(db_path):
    return Client(create_app(db_path))


def create(client, book):
    status, _, data = client.request("POST", "/books", book)
    assert status == 201
    return data


def test_health(client):
    status, headers, data = client.request("GET", "/health")
    assert status == 200
    assert headers["Content-Type"] == "application/json"
    assert data == {"status": "ok"}


def test_health_reports_unavailable_database(client, db_path):
    db_path.write_bytes(b"this is not a sqlite database" * 100)
    status, _, data = client.request("GET", "/health")
    assert status == 503
    assert data == {"status": "unavailable"}


def test_create_then_get(client):
    status, headers, created = client.request("POST", "/books", DUNE)
    assert status == 201
    assert created == {"id": created["id"], **DUNE}
    assert headers["Location"] == f"/books/{created['id']}"

    status, _, fetched = client.request("GET", headers["Location"])
    assert status == 200
    assert fetched == created


def test_optional_fields_default_to_null_and_text_is_trimmed(client):
    book = create(client, {"title": "  Beowulf ", "author": " Unknown ", "extra": 1, "id": 99})
    assert book == {"id": 1, "title": "Beowulf", "author": "Unknown", "year": None, "isbn": None}


def test_list_and_filter_by_author(client):
    assert client.request("GET", "/books")[2] == []
    dune = create(client, DUNE)
    emma = create(client, EMMA)

    status, _, data = client.request("GET", "/books")
    assert status == 200
    assert data == [dune, emma]

    query = urlencode({"author": "jane austen"})
    assert client.request("GET", "/books", query=query)[2] == [emma]
    assert client.request("GET", "/books", query="author=Jane")[2] == []
    assert client.request("GET", "/books", query="author=")[2] == []


def test_author_filter_handles_non_ascii_case(client):
    book = create(client, {"title": "Germinal", "author": "Émile Zola"})
    query = urlencode({"author": "ÉMILE ZOLA"})
    assert client.request("GET", "/books", query=query)[2] == [book]


def test_author_filter_is_not_injectable(client):
    create(client, DUNE)
    query = urlencode({"author": "' OR '1'='1"})
    assert client.request("GET", "/books", query=query)[2] == []


def test_update_replaces_book(client):
    book = create(client, DUNE)
    path = f"/books/{book['id']}"

    status, _, updated = client.request("PUT", path, {"title": "Dune Messiah", "author": "Frank Herbert"})
    assert status == 200
    assert updated == {
        "id": book["id"],
        "title": "Dune Messiah",
        "author": "Frank Herbert",
        "year": None,
        "isbn": None,
    }
    assert client.request("GET", path)[2] == updated


def test_invalid_update_leaves_book_unchanged(client):
    book = create(client, DUNE)
    path = f"/books/{book['id']}"

    status, _, data = client.request("PUT", path, {"title": "No author"})
    assert status == 400
    assert data["details"] == {"author": "is required"}
    assert client.request("GET", path)[2] == book


def test_delete(client):
    book = create(client, DUNE)
    path = f"/books/{book['id']}"

    status, headers, data = client.request("DELETE", path)
    assert (status, data) == (204, None)
    assert "Content-Type" not in headers
    assert client.request("GET", path)[0] == 404
    assert client.request("DELETE", path)[0] == 404
    # IDs of deleted books are not handed out again.
    assert create(client, EMMA)["id"] > book["id"]


@pytest.mark.parametrize("method", ["GET", "PUT", "DELETE"])
@pytest.mark.parametrize("book_id", ["42", "99999999999999999999999"])
def test_missing_book_is_404(client, method, book_id):
    status, _, data = client.request(method, f"/books/{book_id}", DUNE)
    assert status == 404
    assert data == {"error": "Book not found"}


@pytest.mark.parametrize("path", ["/", "/nope", "/books/abc", "/books/-1", "/books/1/extra"])
def test_unknown_path_is_404(client, path):
    status, _, data = client.request("GET", path)
    assert status == 404
    assert "error" in data


@pytest.mark.parametrize(
    "method, path, allow",
    [
        ("DELETE", "/books", "GET, POST"),
        ("POST", "/books/1", "GET, PUT, DELETE"),
        ("POST", "/health", "GET"),
    ],
)
def test_method_not_allowed(client, method, path, allow):
    status, headers, _ = client.request(method, path)
    assert status == 405
    assert headers["Allow"] == allow


@pytest.mark.parametrize(
    "payload, bad_fields",
    [
        ({}, {"title", "author"}),
        ({"author": "A"}, {"title"}),
        ({"title": "T"}, {"author"}),
        ({"title": "   ", "author": ""}, {"title", "author"}),
        ({"title": None, "author": 5}, {"title", "author"}),
        ({"title": "\ud800", "author": "A"}, {"title"}),
        ({"title": "T", "author": "A", "year": "1965"}, {"year"}),
        ({"title": "T", "author": "A", "year": 19.5}, {"year"}),
        ({"title": "T", "author": "A", "year": True}, {"year"}),
        ({"title": "T", "author": "A", "year": 10**30}, {"year"}),
        ({"title": "T", "author": "A", "isbn": 9780441013593}, {"isbn"}),
        ([DUNE], {"body"}),
    ],
)
def test_create_rejects_invalid_books(client, payload, bad_fields):
    status, _, data = client.request("POST", "/books", payload)
    assert status == 400
    assert data["error"] == "Validation failed"
    assert set(data["details"]) == bad_fields
    assert client.request("GET", "/books")[2] == []


@pytest.mark.parametrize("body", [None, b"{not json", b"\xff\xfe", b"[" * 100_000])
def test_create_rejects_malformed_body(client, body):
    status, _, data = client.request("POST", "/books", body)
    assert status == 400
    assert data == {"error": "Request body must be valid JSON"}


def test_oversized_body_is_rejected(client):
    status, _, _ = client.request(
        "POST", "/books", environ_extra={"CONTENT_LENGTH": str(MAX_BODY_BYTES + 1)}
    )
    assert status == 413


def test_unexpected_error_returns_json_500(db_path):
    app = create_app(db_path)
    app.books.list = lambda author=None: 1 / 0
    status, _, data = Client(app).request("GET", "/books")
    assert status == 500
    assert data == {"error": "Internal server error"}


def test_data_persists_across_app_instances(db_path):
    book = create(Client(create_app(db_path)), DUNE)
    assert Client(create_app(db_path)).request("GET", "/books")[2] == [book]


def test_full_lifecycle_over_http(db_path):
    server = build_server("127.0.0.1", 0, db_path)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    base = f"http://127.0.0.1:{server.server_port}"
    # Ignore any proxy configured in the environment.
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))

    def call(method, path, body=None):
        data = None if body is None else json.dumps(body).encode()
        request = urllib.request.Request(base + path, data=data, method=method)
        try:
            response = opener.open(request, timeout=5)
        except urllib.error.HTTPError as error:
            response = error
        with response:
            payload = response.read()
            return response.status, json.loads(payload) if payload else None

    try:
        status, book = call("POST", "/books", DUNE)
        assert status == 201
        path = f"/books/{book['id']}"
        assert call("GET", "/books?author=Frank%20Herbert") == (200, [book])
        assert call("PUT", path, {**DUNE, "year": 1966}) == (200, {**book, "year": 1966})
        assert call("DELETE", path) == (204, None)
        assert call("GET", path) == (404, {"error": "Book not found"})
    finally:
        server.shutdown()
        server.server_close()
        thread.join(timeout=5)

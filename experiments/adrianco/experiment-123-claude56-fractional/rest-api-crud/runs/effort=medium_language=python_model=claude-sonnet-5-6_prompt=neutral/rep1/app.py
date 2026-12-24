"""Book collection REST API, using only the Python standard library."""

import json
import logging
import os
import re
import sqlite3
from contextlib import closing
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlsplit

MAX_BODY_BYTES = 1_000_000
FIELDS = ("title", "author", "year", "isbn")
BOOK_PATH = re.compile(r"/books/([0-9]+)")


class ApiError(Exception):
    def __init__(self, status, message, headers=None):
        super().__init__(message)
        self.status = status
        self.message = message
        self.headers = headers or {}


class BookStore:
    """SQLite persistence. Opens one connection per operation, so it is thread safe."""

    def __init__(self, path):
        self.path = path
        self._execute(
            """CREATE TABLE IF NOT EXISTS books (
                   id INTEGER PRIMARY KEY AUTOINCREMENT,
                   title TEXT NOT NULL,
                   author TEXT NOT NULL,
                   year INTEGER,
                   isbn TEXT
               )"""
        )

    def _execute(self, sql, params=()):
        """Run one statement in a transaction; return (rows, rowcount, lastrowid)."""
        with closing(sqlite3.connect(self.path)) as conn:
            conn.row_factory = sqlite3.Row
            with conn:
                cursor = conn.execute(sql, params)
                rows = [dict(row) for row in cursor.fetchall()]
                return rows, cursor.rowcount, cursor.lastrowid

    def ping(self):
        self._execute("SELECT 1 FROM books LIMIT 1")

    def create(self, book):
        _, _, book_id = self._execute(
            "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
            [book[f] for f in FIELDS],
        )
        return {"id": book_id, **book}

    def list(self, author=None):
        if author is None:
            return self._execute("SELECT * FROM books ORDER BY id")[0]
        return self._execute(
            "SELECT * FROM books WHERE author = ? COLLATE NOCASE ORDER BY id", (author,)
        )[0]

    def get(self, book_id):
        rows = self._execute("SELECT * FROM books WHERE id = ?", (book_id,))[0]
        return rows[0] if rows else None

    def update(self, book_id, book):
        _, count, _ = self._execute(
            "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?",
            [*(book[f] for f in FIELDS), book_id],
        )
        return {"id": book_id, **book} if count else None

    def delete(self, book_id):
        return self._execute("DELETE FROM books WHERE id = ?", (book_id,))[1] > 0


def _is_valid_text(value):
    """True for a string that can be stored (no unpaired surrogates)."""
    if not isinstance(value, str):
        return False
    try:
        value.encode("utf-8")
    except UnicodeEncodeError:
        return False
    return True


def validate_book(data):
    """Return a cleaned book dict, or raise ApiError(400) listing every problem."""
    if not isinstance(data, dict):
        raise ApiError(HTTPStatus.BAD_REQUEST, "request body must be a JSON object")

    errors = []
    book = {}

    for field in ("title", "author"):
        value = data.get(field)
        if _is_valid_text(value) and value.strip():
            book[field] = value.strip()
        else:
            errors.append(f"{field} is required and must be a non-empty string")

    year = data.get("year")
    # bool is a subclass of int, so compare the exact type.
    if year is None or (type(year) is int and -9999 <= year <= 9999):
        book["year"] = year
    else:
        errors.append("year must be an integer between -9999 and 9999")

    isbn = data.get("isbn")
    if isbn is None or _is_valid_text(isbn):
        book["isbn"] = isbn
    else:
        errors.append("isbn must be a string")

    if errors:
        raise ApiError(HTTPStatus.BAD_REQUEST, "; ".join(errors))
    return book


class BookHandler(BaseHTTPRequestHandler):
    timeout = 30  # seconds; stops a stalled client from holding a thread forever

    @property
    def store(self):
        return self.server.store

    def do_GET(self):
        self._dispatch()

    do_POST = do_PUT = do_DELETE = do_PATCH = do_GET

    def _dispatch(self):
        try:
            status, payload = self._route()
            headers = {}
        except ApiError as exc:
            status, payload, headers = exc.status, {"error": exc.message}, exc.headers
        except Exception:
            logging.exception("unhandled error")
            status, headers = HTTPStatus.INTERNAL_SERVER_ERROR, {}
            payload = {"error": "internal server error"}
        self._send_json(status, payload, headers)

    def _route(self):
        url = urlsplit(self.path)

        if url.path == "/health":
            self._allow("GET")
            try:
                self.store.ping()
            except sqlite3.Error:
                logging.exception("health check failed")
                return HTTPStatus.SERVICE_UNAVAILABLE, {"status": "unavailable"}
            return HTTPStatus.OK, {"status": "ok"}

        if url.path == "/books":
            self._allow("GET", "POST")
            if self.command == "POST":
                book = validate_book(self._read_json())
                return HTTPStatus.CREATED, self.store.create(book)
            author = parse_qs(url.query, keep_blank_values=True).get("author", [None])[0]
            return HTTPStatus.OK, self.store.list(author)

        match = BOOK_PATH.fullmatch(url.path)
        if match:
            self._allow("GET", "PUT", "DELETE")
            book_id = self._parse_id(match.group(1))
            if self.command == "PUT":
                book = self.store.update(book_id, validate_book(self._read_json()))
            elif self.command == "DELETE":
                if self.store.delete(book_id):
                    return HTTPStatus.NO_CONTENT, None
                book = None
            else:
                book = self.store.get(book_id)
            if book is None:
                raise ApiError(HTTPStatus.NOT_FOUND, "book not found")
            return HTTPStatus.OK, book

        raise ApiError(HTTPStatus.NOT_FOUND, "resource not found")

    def _allow(self, *methods):
        if self.command not in methods:
            raise ApiError(
                HTTPStatus.METHOD_NOT_ALLOWED,
                "method not allowed",
                {"Allow": ", ".join(methods)},
            )

    @staticmethod
    def _parse_id(text):
        # Ids beyond SQLite's 64-bit range cannot exist. The length check also
        # avoids int()'s limit on very long digit strings.
        if len(text) > 19 or int(text) >= 2**63:
            raise ApiError(HTTPStatus.NOT_FOUND, "book not found")
        return int(text)

    def _read_json(self):
        try:
            length = int(self.headers.get("Content-Length", "0"))
        except ValueError:
            raise ApiError(HTTPStatus.BAD_REQUEST, "invalid Content-Length") from None
        if length < 0:
            raise ApiError(HTTPStatus.BAD_REQUEST, "invalid Content-Length")
        if length > MAX_BODY_BYTES:
            raise ApiError(HTTPStatus.REQUEST_ENTITY_TOO_LARGE, "request body too large")
        try:
            return json.loads(self.rfile.read(length).decode("utf-8"))
        except (ValueError, RecursionError):
            raise ApiError(HTTPStatus.BAD_REQUEST, "request body must be valid JSON") from None

    def _send_json(self, status, payload, headers=None):
        body = b"" if payload is None else json.dumps(payload).encode("utf-8")
        self.send_response(status)
        for name, value in (headers or {}).items():
            self.send_header(name, value)
        if status != HTTPStatus.NO_CONTENT:
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def send_error(self, code, message=None, explain=None):
        """Make the base class's own errors (e.g. unknown method) JSON too."""
        self._send_json(code, {"error": message or HTTPStatus(code).phrase})


def create_server(host="127.0.0.1", port=8000, db_path="books.db"):
    store = BookStore(db_path)
    server = ThreadingHTTPServer((host, port), BookHandler)
    server.store = store
    return server


def main():
    logging.basicConfig(level=logging.INFO)
    server = create_server(
        os.environ.get("HOST", "127.0.0.1"),
        int(os.environ.get("PORT", "8000")),
        os.environ.get("BOOKS_DB", "books.db"),
    )
    host, port = server.server_address[:2]
    logging.info("listening on http://%s:%s", host, port)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()


if __name__ == "__main__":
    main()

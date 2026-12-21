"""REST API for managing a book collection.

Standard library only: http.server + sqlite3. No third-party dependencies.

Usage:
    python app.py            # listens on http://127.0.0.1:5000 (PORT env var)

Endpoints:
    GET    /health          health check
    POST   /books           create a book (title, author required; year, isbn optional)
    GET    /books           list books (?author=<substring> filter, case-insensitive)
    GET    /books/{id}      get one book
    PUT    /books/{id}      replace a book (title, author required)
    DELETE /books/{id}      delete a book (204 on success)

The database file defaults to ``books.db`` in the current directory;
override with the BOOKS_DB (or DATABASE_PATH) environment variable.
"""

import json
import os
import sqlite3
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

SCHEMA = """
CREATE TABLE IF NOT EXISTS books (
    id    INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    year  INTEGER,
    isbn  TEXT
);
"""

FIELDS = ("title", "author", "year", "isbn")


def validate_book(data):
    """Return (cleaned_dict, error_message). Error is None on success."""
    if not isinstance(data, dict):
        return None, "request body must be a JSON object"
    cleaned = {}
    for field in ("title", "author"):
        value = data.get(field)
        if not isinstance(value, str) or not value.strip():
            return None, f"{field} is required and must be a non-empty string"
        cleaned[field] = value.strip()
    year = data.get("year")
    if year is not None:
        if isinstance(year, bool) or not isinstance(year, int):
            return None, "year must be an integer"
        if not 0 <= year <= 9999:
            return None, "year must be between 0 and 9999"
        cleaned["year"] = year
    else:
        cleaned["year"] = None
    isbn = data.get("isbn")
    if isbn is not None:
        if not isinstance(isbn, str) or not isbn.strip():
            return None, "isbn must be a non-empty string when provided"
        cleaned["isbn"] = isbn.strip()
    else:
        cleaned["isbn"] = None
    return cleaned, None


def row_to_book(row):
    return {
        "id": row["id"],
        "title": row["title"],
        "author": row["author"],
        "year": row["year"],
        "isbn": row["isbn"],
    }


class BookStore:
    """Thread-safe SQLite store for books."""

    def __init__(self, db_path="books.db"):
        self.db_path = db_path
        self._lock = threading.RLock()
        self._conn = sqlite3.connect(db_path, check_same_thread=False)
        self._conn.row_factory = sqlite3.Row
        with self._lock:
            self._conn.execute(SCHEMA)
            self._conn.commit()

    def close(self):
        with self._lock:
            self._conn.close()

    def create(self, book):
        with self._lock:
            cur = self._conn.execute(
                "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
                (book["title"], book["author"], book["year"], book["isbn"]),
            )
            self._conn.commit()
            return self.get(cur.lastrowid)

    def list(self, author=None):
        with self._lock:
            if author:
                rows = self._conn.execute(
                    "SELECT * FROM books WHERE author LIKE ? COLLATE NOCASE ORDER BY id",
                    (f"%{author}%",),
                ).fetchall()
            else:
                rows = self._conn.execute(
                    "SELECT * FROM books ORDER BY id"
                ).fetchall()
            return [row_to_book(r) for r in rows]

    def get(self, book_id):
        with self._lock:
            row = self._conn.execute(
                "SELECT * FROM books WHERE id = ?", (book_id,)
            ).fetchone()
            return row_to_book(row) if row else None

    def update(self, book_id, book):
        with self._lock:
            cur = self._conn.execute(
                "UPDATE books SET title=?, author=?, year=?, isbn=? WHERE id=?",
                (book["title"], book["author"], book["year"], book["isbn"], book_id),
            )
            self._conn.commit()
            if cur.rowcount == 0:
                return None
            return self.get(book_id)

    def delete(self, book_id):
        with self._lock:
            cur = self._conn.execute(
                "DELETE FROM books WHERE id = ?", (book_id,)
            )
            self._conn.commit()
            return cur.rowcount > 0


def make_handler(store):
    class BookHandler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        # -- helpers -----------------------------------------------------
        def _send_json(self, status, payload):
            body = json.dumps(payload).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def _send_no_content(self):
            self.send_response(204)
            self.send_header("Content-Length", "0")
            self.end_headers()

        def _read_json(self):
            """Return (parsed, error_message)."""
            try:
                length = int(self.headers.get("Content-Length") or 0)
            except ValueError:
                return None, "invalid Content-Length header"
            raw = self.rfile.read(length) if length > 0 else b""
            if not raw:
                return None, "request body is required"
            try:
                return json.loads(raw.decode("utf-8")), None
            except (ValueError, UnicodeDecodeError):
                return None, "request body must be valid JSON"

        def _parse_id(self, segment):
            try:
                return int(segment)
            except (ValueError, TypeError):
                return None

        def log_message(self, format, *args):  # keep test output clean
            pass

        # -- routes ------------------------------------------------------
        def do_GET(self):
            parsed = urlparse(self.path)
            if parsed.path == "/health":
                return self._send_json(200, {"status": "ok"})
            if parsed.path == "/books":
                author = parse_qs(parsed.query).get("author", [None])[0]
                return self._send_json(200, store.list(author=author))
            parts = parsed.path.strip("/").split("/")
            if len(parts) == 2 and parts[0] == "books":
                book_id = self._parse_id(parts[1])
                book = store.get(book_id) if book_id is not None else None
                if book is None:
                    return self._send_json(404, {"error": "book not found"})
                return self._send_json(200, book)
            return self._send_json(404, {"error": "not found"})

        def do_POST(self):
            if urlparse(self.path).path != "/books":
                return self._send_json(404, {"error": "not found"})
            data, err = self._read_json()
            if err:
                return self._send_json(400, {"error": err})
            cleaned, err = validate_book(data)
            if err:
                return self._send_json(400, {"error": err})
            return self._send_json(201, store.create(cleaned))

        def do_PUT(self):
            parts = urlparse(self.path).path.strip("/").split("/")
            if len(parts) != 2 or parts[0] != "books":
                return self._send_json(404, {"error": "not found"})
            book_id = self._parse_id(parts[1])
            if book_id is None or store.get(book_id) is None:
                return self._send_json(404, {"error": "book not found"})
            data, err = self._read_json()
            if err:
                return self._send_json(400, {"error": err})
            cleaned, err = validate_book(data)
            if err:
                return self._send_json(400, {"error": err})
            return self._send_json(200, store.update(book_id, cleaned))

        def do_DELETE(self):
            parts = urlparse(self.path).path.strip("/").split("/")
            if len(parts) != 2 or parts[0] != "books":
                return self._send_json(404, {"error": "not found"})
            book_id = self._parse_id(parts[1])
            if book_id is None or not store.delete(book_id):
                return self._send_json(404, {"error": "book not found"})
            return self._send_no_content()

        def do_PATCH(self):
            self._send_json(405, {"error": "method not allowed"})

    return BookHandler


def create_server(db_path="books.db", host="127.0.0.1", port=5000):
    """Build (but do not start) a server backed by a fresh BookStore."""
    store = BookStore(db_path)
    server = ThreadingHTTPServer((host, port), make_handler(store))
    server.daemon_threads = True
    server.store = store  # convenience for tests / callers
    return server


def main():
    port = int(os.environ.get("PORT", "5000"))
    db_path = os.environ.get("BOOKS_DB") or os.environ.get("DATABASE_PATH", "books.db")
    server = create_server(db_path=db_path, host="127.0.0.1", port=port)
    print(f"Book API listening on http://127.0.0.1:{port} (db: {db_path})")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.store.close()
        server.server_close()


if __name__ == "__main__":
    main()

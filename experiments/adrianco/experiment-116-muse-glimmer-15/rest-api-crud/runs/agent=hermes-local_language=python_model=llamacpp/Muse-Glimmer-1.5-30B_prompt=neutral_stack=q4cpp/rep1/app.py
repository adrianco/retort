"""Book collection REST API.

Standard-library only: http.server + sqlite3. No third-party dependencies.

Run:
    python3 app.py            # listens on $PORT (default 8000), DB $BOOKS_DB (default books.db)
"""

import json
import os
import re
import sqlite3
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

CREATE_TABLE = """
CREATE TABLE IF NOT EXISTS books (
    id    INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    year  INTEGER,
    isbn  TEXT
);
"""


class BookStore:
    """Thread-safe SQLite store for books."""

    def __init__(self, db_path):
        self.db_path = db_path
        self._lock = threading.RLock()  # RLock: create()/update() call get() while holding it
        conn = sqlite3.connect(self.db_path, check_same_thread=False)
        conn.row_factory = sqlite3.Row
        with self._lock:
            conn.execute(CREATE_TABLE)
            conn.commit()
        self._conn = conn

    @staticmethod
    def _row_to_dict(row):
        return {
            "id": row["id"],
            "title": row["title"],
            "author": row["author"],
            "year": row["year"],
            "isbn": row["isbn"],
        }

    def create(self, title, author, year=None, isbn=None):
        with self._lock:
            cur = self._conn.execute(
                "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
                (title, author, year, isbn),
            )
            self._conn.commit()
            return self.get(cur.lastrowid)

    def list_all(self, author=None):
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
            return [self._row_to_dict(r) for r in rows]

    def get(self, book_id):
        with self._lock:
            row = self._conn.execute(
                "SELECT * FROM books WHERE id = ?", (book_id,)
            ).fetchone()
            return self._row_to_dict(row) if row else None

    def update(self, book_id, title, author, year=None, isbn=None):
        with self._lock:
            cur = self._conn.execute(
                "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?",
                (title, author, year, isbn, book_id),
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

    def close(self):
        with self._lock:
            self._conn.close()


def validate_book(data):
    """Validate a create/update payload. Returns (clean_dict, error_str)."""
    if not isinstance(data, dict):
        return None, "Request body must be a JSON object"
    title = data.get("title")
    author = data.get("author")
    if not isinstance(title, str) or not title.strip():
        return None, "title is required and must be a non-empty string"
    if not isinstance(author, str) or not author.strip():
        return None, "author is required and must be a non-empty string"

    year = data.get("year")
    if year is not None:
        # bool is a subclass of int in Python; reject it explicitly.
        if isinstance(year, bool) or not isinstance(year, int):
            return None, "year must be an integer"
        if year < 0 or year > 2100:
            return None, "year must be between 0 and 2100"

    isbn = data.get("isbn")
    if isbn is not None:
        if not isinstance(isbn, str) or not isbn.strip():
            return None, "isbn must be a non-empty string"

    return {"title": title.strip(), "author": author.strip(), "year": year, "isbn": isbn}, None


BOOK_ID_RE = re.compile(r"^/books/(\d+)$")


class BookRequestHandler(BaseHTTPRequestHandler):
    store = None  # set by make_handler()

    # -- helpers ---------------------------------------------------------
    def _send_json(self, status, payload):
        body = json.dumps(payload).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _send_error(self, status, message):
        self._send_json(status, {"error": message})

    def _read_json_body(self):
        length = int(self.headers.get("Content-Length") or 0)
        if length <= 0:
            return None, "Request body must be valid JSON"
        try:
            data = json.loads(self.rfile.read(length).decode("utf-8"))
        except (ValueError, UnicodeDecodeError):
            return None, "Request body must be valid JSON"
        return data, None

    def log_message(self, fmt, *args):  # keep test / console output quiet
        pass

    # -- routing ---------------------------------------------------------
    def do_GET(self):
        parsed = urlparse(self.path)
        path = parsed.path.rstrip("/") or "/"
        if path == "/health":
            self._send_json(200, {"status": "ok"})
            return
        if path == "/books":
            author = parse_qs(parsed.query).get("author", [None])[0]
            self._send_json(200, self.store.list_all(author=author))
            return
        match = BOOK_ID_RE.match(path)
        if match:
            book = self.store.get(int(match.group(1)))
            if book is None:
                self._send_error(404, "Book not found")
            else:
                self._send_json(200, book)
            return
        self._send_error(404, "Not found")

    def do_POST(self):
        path = urlparse(self.path).path.rstrip("/") or "/"
        if path != "/books":
            self._send_error(404, "Not found")
            return
        data, error = self._read_json_body()
        if error:
            self._send_error(400, error)
            return
        clean, error = validate_book(data)
        if error:
            self._send_error(400, error)
            return
        self._send_json(201, self.store.create(**clean))

    def do_PUT(self):
        match = BOOK_ID_RE.match(urlparse(self.path).path.rstrip("/") or "/")
        if not match:
            self._send_error(404, "Not found")
            return
        book_id = int(match.group(1))
        if self.store.get(book_id) is None:
            self._send_error(404, "Book not found")
            return
        data, error = self._read_json_body()
        if error:
            self._send_error(400, error)
            return
        clean, error = validate_book(data)
        if error:
            self._send_error(400, error)
            return
        self._send_json(200, self.store.update(book_id, **clean))

    def do_DELETE(self):
        match = BOOK_ID_RE.match(urlparse(self.path).path.rstrip("/") or "/")
        if not match:
            self._send_error(404, "Not found")
            return
        if self.store.delete(int(match.group(1))):
            self.send_response(204)
            self.send_header("Content-Length", "0")
            self.end_headers()
        else:
            self._send_error(404, "Book not found")

    # Unsupported methods on known paths -> 405, else 404.
    def _method_not_allowed_or_not_found(self):
        path = urlparse(self.path).path.rstrip("/") or "/"
        if path in ("/health", "/books") or BOOK_ID_RE.match(path):
            self._send_error(405, "Method not allowed")
        else:
            self._send_error(404, "Not found")

    do_PATCH = _method_not_allowed_or_not_found
    do_HEAD = _method_not_allowed_or_not_found
    do_OPTIONS = _method_not_allowed_or_not_found


def make_handler(store):
    class Handler(BookRequestHandler):
        pass

    Handler.store = store
    return Handler


def create_server(db_path="books.db", host="127.0.0.1", port=8000):
    store = BookStore(db_path)
    server = ThreadingHTTPServer((host, port), make_handler(store))
    server.store = store
    return server


def main():
    port = int(os.environ.get("PORT", "8000"))
    db_path = os.environ.get("BOOKS_DB", "books.db")
    server = create_server(db_path=db_path, port=port)
    print(f"Book API listening on http://127.0.0.1:{port} (db: {db_path})", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.store.close()
        server.server_close()


if __name__ == "__main__":
    main()

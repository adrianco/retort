"""REST API for managing a book collection.

Flask + SQLite. Run with:  python app.py
The server listens on http://127.0.0.1:5000 by default
(override with the PORT environment variable).
"""

import os
import sqlite3
import threading

from flask import Flask, jsonify, request

SCHEMA = """
CREATE TABLE IF NOT EXISTS books (
    id    INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    year  INTEGER,
    isbn  TEXT
);
"""

COLUMNS = ("id", "title", "author", "year", "isbn")


def row_to_book(row):
    return dict(zip(COLUMNS, row))


def validate_book_payload(data, *, require_all=True):
    """Validate a JSON payload for create/update.

    Returns (cleaned_dict, error_message). Exactly one is meaningful:
    error_message is None on success.
    title and author are required (when require_all) and must be
    non-empty strings. year, if present and not null, must be an int
    (booleans rejected). isbn, if present and not null, must be a string.
    """
    if not isinstance(data, dict):
        return None, "Request body must be a JSON object"

    cleaned = {}
    for field in ("title", "author"):
        value = data.get(field)
        if value is None:
            if require_all:
                return None, f"'{field}' is required"
            continue
        if not isinstance(value, str) or not value.strip():
            return None, f"'{field}' must be a non-empty string"
        cleaned[field] = value.strip()

    if "year" in data and data["year"] is not None:
        year = data["year"]
        # bool is a subclass of int in Python; reject it explicitly.
        if isinstance(year, bool) or not isinstance(year, int):
            return None, "'year' must be an integer"
        cleaned["year"] = year
    elif require_all:
        cleaned["year"] = data.get("year")  # None

    if "isbn" in data and data["isbn"] is not None:
        if not isinstance(data["isbn"], str) or not data["isbn"].strip():
            return None, "'isbn' must be a non-empty string"
        cleaned["isbn"] = data["isbn"].strip()
    elif require_all:
        cleaned["isbn"] = data.get("isbn")  # None

    return cleaned, None


class BookStore:
    """Thin SQLite-backed store. A lock serialises access so the
    Flask dev server can run threaded against one connection."""

    def __init__(self, db_path):
        self.db_path = db_path
        # RLock: create()/update() call get() while holding the lock.
        self._lock = threading.RLock()
        self._conn = sqlite3.connect(db_path, check_same_thread=False)
        with self._lock:
            self._conn.execute(SCHEMA)
            self._conn.commit()

    def close(self):
        with self._lock:
            self._conn.close()

    def create(self, fields):
        with self._lock:
            cur = self._conn.execute(
                "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
                (fields["title"], fields["author"], fields.get("year"), fields.get("isbn")),
            )
            self._conn.commit()
            return self.get(cur.lastrowid)

    def list(self, author=None):
        with self._lock:
            if author is None:
                rows = self._conn.execute(
                    "SELECT id, title, author, year, isbn FROM books ORDER BY id"
                ).fetchall()
            else:
                rows = self._conn.execute(
                    "SELECT id, title, author, year, isbn FROM books "
                    "WHERE LOWER(author) = LOWER(?) ORDER BY id",
                    (author,),
                ).fetchall()
        return [row_to_book(r) for r in rows]

    def get(self, book_id):
        with self._lock:
            row = self._conn.execute(
                "SELECT id, title, author, year, isbn FROM books WHERE id = ?",
                (book_id,),
            ).fetchone()
        return row_to_book(row) if row else None

    def update(self, book_id, fields):
        with self._lock:
            cur = self._conn.execute(
                "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?",
                (fields["title"], fields["author"], fields.get("year"), fields.get("isbn"), book_id),
            )
            self._conn.commit()
            changed = cur.rowcount
        return changed > 0

    def delete(self, book_id):
        with self._lock:
            cur = self._conn.execute("DELETE FROM books WHERE id = ?", (book_id,))
            self._conn.commit()
            return cur.rowcount > 0


def create_app(db_path="books.db"):
    app = Flask(__name__)
    store = BookStore(db_path)
    app.extensions["book_store"] = store

    def error(message, status):
        return jsonify({"error": message}), status

    def parse_json_body():
        # silent=True -> None on missing/invalid JSON instead of an HTML error.
        data = request.get_json(silent=True)
        if data is None:
            return None, error("Request body must be valid JSON", 400)
        return data, None

    def parse_book_id(raw):
        try:
            return int(raw)
        except (TypeError, ValueError):
            return None

    @app.get("/health")
    def health():
        return jsonify({"status": "ok"})

    @app.post("/books")
    def create_book():
        data, err = parse_json_body()
        if err:
            return err
        cleaned, message = validate_book_payload(data)
        if message:
            return error(message, 400)
        return jsonify(store.create(cleaned)), 201

    @app.get("/books")
    def list_books():
        return jsonify(store.list(author=request.args.get("author")))

    @app.get("/books/<book_id>")
    def get_book(book_id):
        book_id = parse_book_id(book_id)
        book = store.get(book_id) if book_id is not None else None
        if book is None:
            return error("Book not found", 404)
        return jsonify(book)

    @app.put("/books/<book_id>")
    def update_book(book_id):
        book_id = parse_book_id(book_id)
        if book_id is None or store.get(book_id) is None:
            return error("Book not found", 404)
        data, err = parse_json_body()
        if err:
            return err
        cleaned, message = validate_book_payload(data)
        if message:
            return error(message, 400)
        store.update(book_id, cleaned)
        return jsonify(store.get(book_id))

    @app.delete("/books/<book_id>")
    def delete_book(book_id):
        book_id = parse_book_id(book_id)
        if book_id is None or not store.delete(book_id):
            return error("Book not found", 404)
        return "", 204

    @app.errorhandler(404)
    def not_found(_e):
        return error("Not found", 404)

    @app.errorhandler(405)
    def method_not_allowed(_e):
        return error("Method not allowed", 405)

    return app


app = create_app(os.environ.get("BOOKS_DB", "books.db"))


if __name__ == "__main__":
    app.run(host="127.0.0.1", port=int(os.environ.get("PORT", "5000")), debug=False)

"""Book Collection REST API.

A small Flask service for managing a book collection, backed by SQLite.

Endpoints
---------
GET    /health         Health check
POST   /books          Create a book (title, author, year, isbn)
GET    /books          List all books (optional ``?author=`` filter)
GET    /books/<id>     Fetch a single book
PUT    /books/<id>     Update a book (partial or full payload)
DELETE /books/<id>     Delete a book

Run the development server::

    python app.py

The database location and port can be overridden with the ``BOOK_API_DB``
and ``PORT`` environment variables (``HOST`` too, if needed).
"""

from __future__ import annotations

import os
import sqlite3
from typing import Any, Optional

from flask import Flask, current_app, g, jsonify, request
from werkzeug.exceptions import HTTPException

DEFAULT_DB_PATH = os.environ.get(
    "BOOK_API_DB",
    os.path.join(os.path.dirname(os.path.abspath(__file__)), "books.db"),
)

SCHEMA = """
CREATE TABLE IF NOT EXISTS books (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    title  TEXT NOT NULL,
    author TEXT NOT NULL,
    year   INTEGER,
    isbn   TEXT
);
"""


# ---------------------------------------------------------------------------
# Errors
# ---------------------------------------------------------------------------

class ValidationError(ValueError):
    """Raised when a request payload fails validation."""


class BookNotFound(Exception):
    """Raised when a book id does not match any stored book."""


# ---------------------------------------------------------------------------
# Database helpers
# ---------------------------------------------------------------------------

def connect(db_path: str) -> sqlite3.Connection:
    conn = sqlite3.connect(db_path)
    conn.row_factory = sqlite3.Row
    return conn


def init_db(db_path: str) -> None:
    """Create the schema if it does not exist yet."""
    conn = connect(db_path)
    try:
        conn.executescript(SCHEMA)
        conn.commit()
    finally:
        conn.close()


def get_db() -> sqlite3.Connection:
    """Return the per-request SQLite connection (opened lazily)."""
    if "db" not in g:
        g.db = connect(current_app.config["DATABASE"])
    return g.db


def close_db(_exc: Optional[BaseException] = None) -> None:
    db = g.pop("db", None)
    if db is not None:
        db.close()


def row_to_book(row: sqlite3.Row) -> dict:
    return {
        "id": row["id"],
        "title": row["title"],
        "author": row["author"],
        "year": row["year"],
        "isbn": row["isbn"],
    }


# ---------------------------------------------------------------------------
# Validation
# ---------------------------------------------------------------------------

def _clean_required_text(data: dict, name: str) -> str:
    value = data.get(name)
    if value is None:
        raise ValidationError(f"'{name}' is required")
    if not isinstance(value, str):
        raise ValidationError(f"'{name}' must be a string")
    value = value.strip()
    if not value:
        raise ValidationError(f"'{name}' must not be empty")
    return value


def _clean_year(data: dict) -> Optional[int]:
    value = data.get("year")
    if value is None:
        return None
    if isinstance(value, bool):
        raise ValidationError("'year' must be an integer")
    if isinstance(value, int):
        return value
    if isinstance(value, float) and value.is_integer():
        return int(value)
    if isinstance(value, str):
        try:
            return int(value.strip())
        except ValueError:
            raise ValidationError("'year' must be an integer") from None
    raise ValidationError("'year' must be an integer")


def _clean_isbn(data: dict) -> Optional[str]:
    value = data.get("isbn")
    if value is None:
        return None
    if isinstance(value, str):
        return value.strip() or None
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return str(value)
    raise ValidationError("'isbn' must be a string")


def clean_book_payload(data: Any) -> dict:
    """Validate and normalise a book payload.

    Rules:
      * ``title``  -- required, non-empty string
      * ``author`` -- required, non-empty string
      * ``year``   -- optional; integer (numeric strings are coerced)
      * ``isbn``   -- optional; string (numbers are coerced) or null
      * unknown keys are ignored

    Raises :class:`ValidationError` with a human-readable message on failure.
    """
    if not isinstance(data, dict):
        raise ValidationError("Request body must be a JSON object")

    return {
        "title": _clean_required_text(data, "title"),
        "author": _clean_required_text(data, "author"),
        "year": _clean_year(data),
        "isbn": _clean_isbn(data),
    }


def parse_book_id(raw: str) -> int:
    try:
        return int(raw)
    except (TypeError, ValueError):
        raise ValidationError("Book id must be an integer") from None


def get_json_body() -> dict:
    """Parse the request body as a JSON object or raise ValidationError."""
    data = request.get_json(silent=True, force=True)
    if data is None:
        raise ValidationError("Request body must be valid JSON")
    if not isinstance(data, dict):
        raise ValidationError("Request body must be a JSON object")
    return data


# ---------------------------------------------------------------------------
# Application factory
# ---------------------------------------------------------------------------

def create_app(db_path: Optional[str] = None) -> Flask:
    """Build the Flask app. ``db_path`` defaults to ``books.db`` next to this
    file (or ``$BOOK_API_DB``)."""
    app = Flask(__name__)
    app.config["DATABASE"] = db_path or DEFAULT_DB_PATH
    init_db(app.config["DATABASE"])
    app.teardown_appcontext(close_db)

    # -- error handlers ------------------------------------------------------

    @app.errorhandler(ValidationError)
    def _handle_validation(exc: ValidationError):
        return jsonify(error=str(exc)), 400

    @app.errorhandler(BookNotFound)
    def _handle_book_not_found(exc: BookNotFound):
        return jsonify(error=str(exc)), 404

    @app.errorhandler(HTTPException)
    def _handle_http_exception(exc: HTTPException):
        return jsonify(error=exc.name, message=exc.description), exc.code or 500

    @app.errorhandler(Exception)
    def _handle_unexpected(exc: Exception):
        return jsonify(error="Internal server error"), 500

    # -- routes --------------------------------------------------------------

    @app.get("/health")
    def health():
        return jsonify(status="ok"), 200

    @app.post("/books")
    def create_book():
        data = get_json_body()
        cleaned = clean_book_payload(data)
        db = get_db()
        cur = db.execute(
            "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
            (cleaned["title"], cleaned["author"], cleaned["year"], cleaned["isbn"]),
        )
        db.commit()
        book = row_to_book(
            db.execute(
                "SELECT * FROM books WHERE id = ?", (cur.lastrowid,)
            ).fetchone()
        )
        resp = jsonify(book)
        resp.status_code = 201
        resp.headers["Location"] = f"/books/{book['id']}"
        return resp

    @app.get("/books")
    def list_books():
        db = get_db()
        author = request.args.get("author")
        if author is not None:
            rows = db.execute(
                "SELECT * FROM books WHERE LOWER(author) = LOWER(?) ORDER BY id",
                (author,),
            ).fetchall()
        else:
            rows = db.execute("SELECT * FROM books ORDER BY id").fetchall()
        return jsonify([row_to_book(row) for row in rows]), 200

    @app.get("/books/<book_id>")
    def get_book(book_id: str):
        pk = parse_book_id(book_id)
        row = get_db().execute(
            "SELECT * FROM books WHERE id = ?", (pk,)
        ).fetchone()
        if row is None:
            raise BookNotFound(f"Book {pk} not found")
        return jsonify(row_to_book(row)), 200

    @app.put("/books/<book_id>")
    def update_book(book_id: str):
        pk = parse_book_id(book_id)
        db = get_db()
        row = db.execute("SELECT * FROM books WHERE id = ?", (pk,)).fetchone()
        if row is None:
            raise BookNotFound(f"Book {pk} not found")

        data = get_json_body()
        merged = row_to_book(row)
        for key in ("title", "author", "year", "isbn"):
            if key in data:
                merged[key] = data[key]
        cleaned = clean_book_payload(merged)

        db.execute(
            "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?",
            (cleaned["title"], cleaned["author"], cleaned["year"], cleaned["isbn"], pk),
        )
        db.commit()
        row = db.execute("SELECT * FROM books WHERE id = ?", (pk,)).fetchone()
        return jsonify(row_to_book(row)), 200

    @app.delete("/books/<book_id>")
    def delete_book(book_id: str):
        pk = parse_book_id(book_id)
        db = get_db()
        cur = db.execute("DELETE FROM books WHERE id = ?", (pk,))
        db.commit()
        if cur.rowcount == 0:
            raise BookNotFound(f"Book {pk} not found")
        return "", 204

    return app


if __name__ == "__main__":
    create_app().run(
        host=os.environ.get("HOST", "127.0.0.1"),
        port=int(os.environ.get("PORT", "5000")),
    )
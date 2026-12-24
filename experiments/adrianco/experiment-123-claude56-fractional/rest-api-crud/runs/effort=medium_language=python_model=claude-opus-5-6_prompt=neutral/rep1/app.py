"""REST API for managing a book collection, backed by SQLite."""

import os
import sqlite3

from flask import Flask, abort, current_app, g, jsonify, request, url_for
from werkzeug.exceptions import HTTPException

SCHEMA = """
CREATE TABLE IF NOT EXISTS books (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    title  TEXT NOT NULL,
    author TEXT NOT NULL,
    year   INTEGER,
    isbn   TEXT
)
"""

MAX_YEAR = 9999
MAX_ID = 2**63 - 1  # largest integer SQLite can store
BOOK_URL = "/books/<int:book_id>"


class ValidationError(Exception):
    def __init__(self, details):
        super().__init__("Validation failed")
        self.details = details


def connect(path):
    conn = sqlite3.connect(path)
    conn.row_factory = sqlite3.Row
    # SQLite's own lower()/LIKE only fold ASCII; this handles e.g. "Émile" too.
    conn.create_function("casefold", 1, str.casefold, deterministic=True)
    return conn


def get_db():
    if "db" not in g:
        g.db = connect(current_app.config["DATABASE"])
    return g.db


def close_db(_exc=None):
    db = g.pop("db", None)
    if db is not None:
        db.close()


def _check_text(value, required):
    """Return (cleaned value, error message or None)."""
    if value is None:
        return None, "is required" if required else None
    if not isinstance(value, str):
        return None, "must be a string"
    value = value.strip()
    if not value:
        return None, "must not be blank" if required else None
    try:
        value.encode("utf-8")
    except UnicodeEncodeError:  # lone surrogates such as "\ud800"
        return None, "must be valid Unicode text"
    return value, None


def _check_year(value):
    if value is None:
        return None, None
    # bool is a subclass of int, so exclude it explicitly.
    if not isinstance(value, int) or isinstance(value, bool):
        return None, "must be an integer"
    if not 0 <= value <= MAX_YEAR:
        return None, f"must be between 0 and {MAX_YEAR}"
    return value, None


def parse_book():
    """Validate the JSON request body and return the book's fields."""
    data = request.get_json()
    if not isinstance(data, dict):
        raise ValidationError({"body": "must be a JSON object"})

    checked = {
        "title": _check_text(data.get("title"), required=True),
        "author": _check_text(data.get("author"), required=True),
        "year": _check_year(data.get("year")),
        "isbn": _check_text(data.get("isbn"), required=False),
    }
    errors = {field: error for field, (_, error) in checked.items() if error}
    if errors:
        raise ValidationError(errors)
    return {field: value for field, (value, _) in checked.items()}


def not_found(book_id):
    return jsonify(error=f"Book {book_id} not found"), 404


def create_app(database=None):
    app = Flask(__name__)
    app.config["DATABASE"] = database or os.environ.get("BOOKS_DB", "books.db")
    app.json.sort_keys = False
    app.teardown_appcontext(close_db)

    conn = connect(app.config["DATABASE"])
    try:
        conn.execute(SCHEMA)
        conn.commit()
    finally:
        conn.close()

    @app.errorhandler(ValidationError)
    def handle_validation_error(exc):
        return jsonify(error=str(exc), details=exc.details), 400

    @app.errorhandler(HTTPException)
    def handle_http_error(exc):
        # Keep the original headers (e.g. Allow on 405) but send a JSON body.
        response = exc.get_response()
        response.data = app.json.dumps({"error": exc.description})
        response.content_type = "application/json"
        return response

    @app.url_value_preprocessor
    def reject_oversized_id(_endpoint, values):
        # Such an id can't exist, and binding it in a query would overflow.
        if values and values.get("book_id", 0) > MAX_ID:
            abort(404)

    @app.get("/health")
    def health():
        try:
            get_db().execute("SELECT 1 FROM books LIMIT 1")
        except sqlite3.Error:
            app.logger.exception("Health check failed")
            return jsonify(status="unavailable"), 503
        return jsonify(status="ok")

    @app.post("/books")
    def create_book():
        book = parse_book()
        db = get_db()
        cursor = db.execute(
            "INSERT INTO books (title, author, year, isbn)"
            " VALUES (:title, :author, :year, :isbn)",
            book,
        )
        db.commit()
        book_id = cursor.lastrowid
        location = url_for("get_book", book_id=book_id)
        return jsonify(id=book_id, **book), 201, {"Location": location}

    @app.get("/books")
    def list_books():
        author = request.args.get("author", "").strip()
        rows = get_db().execute(
            "SELECT * FROM books WHERE instr(casefold(author), ?) > 0 ORDER BY id",
            (author.casefold(),),
        )
        return jsonify([dict(row) for row in rows])

    @app.get(BOOK_URL)
    def get_book(book_id):
        row = get_db().execute(
            "SELECT * FROM books WHERE id = ?", (book_id,)
        ).fetchone()
        return jsonify(dict(row)) if row else not_found(book_id)

    @app.put(BOOK_URL)
    def update_book(book_id):
        book = parse_book()
        db = get_db()
        cursor = db.execute(
            "UPDATE books SET title = :title, author = :author,"
            " year = :year, isbn = :isbn WHERE id = :id",
            {**book, "id": book_id},
        )
        db.commit()
        if cursor.rowcount == 0:
            return not_found(book_id)
        return jsonify(id=book_id, **book)

    @app.delete(BOOK_URL)
    def delete_book(book_id):
        db = get_db()
        cursor = db.execute("DELETE FROM books WHERE id = ?", (book_id,))
        db.commit()
        if cursor.rowcount == 0:
            return not_found(book_id)
        return "", 204

    return app


if __name__ == "__main__":
    create_app().run(
        host=os.environ.get("HOST", "127.0.0.1"),
        port=int(os.environ.get("PORT", "8000")),
    )

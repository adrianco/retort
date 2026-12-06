"""Book Collection REST API.

A Flask + SQLite service for managing a book collection.

Endpoints:
    GET    /health      Health check
    POST   /books       Create a book (title, author, year, isbn)
    GET    /books       List books (optional ?author= filter)
    GET    /books/<id>  Fetch a single book
    PUT    /books/<id>  Update a book
    DELETE /books/<id>  Delete a book
"""

import os
import sqlite3

from flask import Flask, g, jsonify, request

DEFAULT_DB_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "books.db")

SCHEMA = """
CREATE TABLE IF NOT EXISTS books (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    title  TEXT    NOT NULL,
    author TEXT    NOT NULL,
    year   INTEGER,
    isbn   TEXT
);
"""


# --------------------------------------------------------------------------
# Database helpers
# --------------------------------------------------------------------------

def connect_db(database):
    """Open a SQLite connection with dict-like row access."""
    conn = sqlite3.connect(database)
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA foreign_keys = ON")
    return conn


def get_db():
    """Per-request database connection stored on Flask's `g` object."""
    if "db" not in g:
        g.db = connect_db(g.db_path)
    return g.db


def close_db(_exc=None):
    db = g.pop("db", None)
    if db is not None:
        db.close()


def init_db(app):
    """Create the schema if it does not exist yet."""
    conn = connect_db(app.config["DATABASE"])
    try:
        conn.executescript(SCHEMA)
        conn.commit()
    finally:
        conn.close()


def row_to_dict(row):
    return {
        "id": row["id"],
        "title": row["title"],
        "author": row["author"],
        "year": row["year"],
        "isbn": row["isbn"],
    }


# --------------------------------------------------------------------------
# Validation
# --------------------------------------------------------------------------

class ValidationError(ValueError):
    """Raised when a request payload fails validation."""


def validate_book_payload(data):
    """Validate a book payload and return cleaned fields.

    `title` and `author` are required, non-empty strings. `year` and `isbn`
    are optional; `year` must be an integer when supplied. Raises
    ValidationError with a human-readable message otherwise.
    """
    if not isinstance(data, dict):
        raise ValidationError("Request body must be a JSON object")

    errors = []
    cleaned: dict = {"title": None, "author": None, "year": None, "isbn": None}

    for field in ("title", "author"):
        value = data.get(field)
        if not isinstance(value, str) or not value.strip():
            errors.append(f"'{field}' is required and must be a non-empty string")
        else:
            cleaned[field] = value.strip()

    if "year" in data and data["year"] is not None:
        year = data["year"]
        if isinstance(year, bool) or not isinstance(year, int):
            errors.append("'year' must be an integer")
        else:
            cleaned["year"] = year

    if "isbn" in data and data["isbn"] is not None:
        isbn = data["isbn"]
        if not isinstance(isbn, str):
            errors.append("'isbn' must be a string")
        else:
            cleaned["isbn"] = isbn.strip()

    if errors:
        raise ValidationError("; ".join(errors))
    return cleaned


# --------------------------------------------------------------------------
# Application factory
# --------------------------------------------------------------------------

def create_app(config=None):
    app = Flask(__name__)
    app.config["DATABASE"] = os.environ.get("BOOK_API_DB", DEFAULT_DB_PATH)
    if config:
        app.config.update(config)

    init_db(app)

    app.teardown_appcontext(close_db)

    # ---- Error handlers: always answer in JSON --------------------------

    @app.errorhandler(400)
    def bad_request(_e):
        return jsonify({"error": "Bad request"}), 400

    @app.errorhandler(404)
    def not_found(_e):
        return jsonify({"error": "Resource not found"}), 404

    @app.errorhandler(405)
    def method_not_allowed(_e):
        return jsonify({"error": "Method not allowed"}), 405

    # ---- Routes ----------------------------------------------------------

    @app.get("/health")
    def health():
        return jsonify({"status": "ok"}), 200

    @app.post("/books")
    def create_book():
        try:
            cleaned = validate_book_payload(request.get_json(silent=True))
        except ValidationError as exc:
            return jsonify({"error": str(exc)}), 400

        db = get_db()
        cur = db.execute(
            "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
            (cleaned["title"], cleaned["author"], cleaned["year"], cleaned["isbn"]),
        )
        db.commit()
        book = row_to_dict(db.execute(
            "SELECT * FROM books WHERE id = ?", (cur.lastrowid,)
        ).fetchone())
        return jsonify(book), 201

    @app.get("/books")
    def list_books():
        db = get_db()
        author = request.args.get("author")
        if author is not None and author.strip():
            rows = db.execute(
                "SELECT * FROM books WHERE LOWER(author) = LOWER(?) ORDER BY id",
                (author.strip(),),
            ).fetchall()
        else:
            rows = db.execute("SELECT * FROM books ORDER BY id").fetchall()
        return jsonify([row_to_dict(row) for row in rows]), 200

    @app.get("/books/<int:book_id>")
    def get_book(book_id):
        db = get_db()
        row = db.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
        if row is None:
            return jsonify({"error": "Book not found"}), 404
        return jsonify(row_to_dict(row)), 200

    @app.put("/books/<int:book_id>")
    def update_book(book_id):
        db = get_db()
        existing = db.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
        if existing is None:
            return jsonify({"error": "Book not found"}), 404

        try:
            cleaned = validate_book_payload(request.get_json(silent=True))
        except ValidationError as exc:
            return jsonify({"error": str(exc)}), 400

        db.execute(
            "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?",
            (cleaned["title"], cleaned["author"], cleaned["year"], cleaned["isbn"], book_id),
        )
        db.commit()
        book = row_to_dict(db.execute(
            "SELECT * FROM books WHERE id = ?", (book_id,)
        ).fetchone())
        return jsonify(book), 200

    @app.delete("/books/<int:book_id>")
    def delete_book(book_id):
        db = get_db()
        cur = db.execute("DELETE FROM books WHERE id = ?", (book_id,))
        db.commit()
        if cur.rowcount == 0:
            return jsonify({"error": "Book not found"}), 404
        return "", 204

    # Make the configured DB path available to get_db()
    @app.before_request
    def _set_db_path():
        g.db_path = app.config["DATABASE"]

    return app


if __name__ == "__main__":
    port = int(os.environ.get("PORT", 5000))
    create_app().run(host="127.0.0.1", port=port)
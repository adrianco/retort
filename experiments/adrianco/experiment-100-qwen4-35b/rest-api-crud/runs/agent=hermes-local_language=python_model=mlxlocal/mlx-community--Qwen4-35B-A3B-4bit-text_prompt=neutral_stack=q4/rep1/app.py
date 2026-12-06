"""REST API for managing a book collection.

A small, self-contained Flask service backed by SQLite.

Run it directly:

    python app.py

or with any WSGI server, e.g.:

    flask --app app run
"""

from __future__ import annotations

import os
import sqlite3
from typing import Any

from flask import Flask, g, jsonify, request

__all__ = ["create_app", "app"]

SCHEMA = """
CREATE TABLE IF NOT EXISTS books (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    title   TEXT    NOT NULL,
    author  TEXT    NOT NULL,
    year    INTEGER,
    isbn    TEXT
);
"""

DEFAULT_DB_PATH = os.environ.get("BOOKS_DB", "books.db")

_BOOK_FIELDS = ("title", "author", "year", "isbn")


def _connect(db_path: str) -> sqlite3.Connection:
    """Open a SQLite connection with a sane row factory."""
    conn = sqlite3.connect(db_path)
    conn.row_factory = sqlite3.Row
    return conn


def _book_dict(row: sqlite3.Row) -> dict[str, Any]:
    """Convert a SQLite row into a plain book dict."""
    return {
        "id": row["id"],
        "title": row["title"],
        "author": row["author"],
        "year": row["year"],
        "isbn": row["isbn"],
    }


def _parse_book_payload(data: Any, *, require_title_and_author: bool):
    """Validate a request payload and return ``(fields, error_message)``.

    ``fields`` is a dict of the recognised book fields present in the payload.
    ``error_message`` is ``None`` on success, otherwise a human-readable reason.
    """
    if not isinstance(data, dict):
        return {}, "request body must be a JSON object"

    fields: dict[str, Any] = {}
    for name in _BOOK_FIELDS:
        if name not in data:
            if require_title_and_author and name in ("title", "author"):
                return {}, f"'{name}' is required"
            continue

        value = data[name]

        if name in ("title", "author"):
            if not isinstance(value, str) or not value.strip():
                return {}, f"'{name}' must be a non-empty string"
            fields[name] = value.strip()
        elif name == "year":
            # Accept an int, or a string of digits (e.g. "1999").
            if isinstance(value, bool):
                return {}, "'year' must be an integer"
            if isinstance(value, int):
                fields[name] = value
            elif isinstance(value, str) and value.strip().isdigit():
                fields[name] = int(value.strip())
            else:
                return {}, "'year' must be an integer"
        else:  # isbn
            if isinstance(value, bool) or not isinstance(value, (str, int)):
                return {}, "'isbn' must be a string"
            fields[name] = str(value)

    return fields, None


def create_app(db_path: str | None = None) -> Flask:
    """Application factory. ``db_path`` overrides the SQLite file location."""
    app = Flask(__name__)
    app.config["DATABASE"] = db_path or DEFAULT_DB_PATH

    # --- database helpers -------------------------------------------------
    def get_db() -> sqlite3.Connection:
        """Return the request-scoped connection, ensuring the schema exists."""
        if "db" not in g:
            conn = _connect(app.config["DATABASE"])
            # Idempotent: CREATE TABLE IF NOT EXISTS, so this is safe on every
            # request and guarantees the table exists before first use.
            conn.executescript(SCHEMA)
            g.db = conn
        return g.db

    @app.teardown_appcontext
    def _close_db(_exc):
        db = g.pop("db", None)
        if db is not None:
            db.close()

    # --- error handlers (always return JSON) -------------------------------
    @app.errorhandler(400)
    def _bad_request(_e):
        return jsonify(error="bad request"), 400

    @app.errorhandler(404)
    def _not_found(_e):
        return jsonify(error="not found"), 404

    @app.errorhandler(405)
    def _method_not_allowed(_e):
        return jsonify(error="method not allowed"), 405

    # --- routes -----------------------------------------------------------
    @app.get("/health")
    def health():
        return jsonify(status="ok"), 200

    @app.get("/books")
    def list_books():
        db = get_db()
        author = request.args.get("author")
        if author:
            rows = db.execute(
                "SELECT * FROM books WHERE LOWER(author) = LOWER(?) ORDER BY id",
                (author,),
            ).fetchall()
        else:
            rows = db.execute("SELECT * FROM books ORDER BY id").fetchall()
        return jsonify(books=[_book_dict(r) for r in rows]), 200

    @app.get("/books/<book_id>")
    def get_book(book_id):
        try:
            bid = int(book_id)
        except (TypeError, ValueError):
            return jsonify(error="book id must be an integer"), 404
        db = get_db()
        row = db.execute("SELECT * FROM books WHERE id = ?", (bid,)).fetchone()
        if row is None:
            return jsonify(error="book not found"), 404
        return jsonify(_book_dict(row)), 200

    @app.post("/books")
    def create_book():
        data, error = _parse_book_payload(
            request.get_json(silent=True), require_title_and_author=True
        )
        if error:
            return jsonify(error=error), 400
        db = get_db()
        cur = db.execute(
            "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
            (data["title"], data["author"], data.get("year"), data.get("isbn")),
        )
        db.commit()
        row = db.execute(
            "SELECT * FROM books WHERE id = ?", (cur.lastrowid,)
        ).fetchone()
        return jsonify(_book_dict(row)), 201

    @app.put("/books/<book_id>")
    def update_book(book_id):
        try:
            bid = int(book_id)
        except (TypeError, ValueError):
            return jsonify(error="book id must be an integer"), 404
        db = get_db()
        existing = db.execute("SELECT * FROM books WHERE id = ?", (bid,)).fetchone()
        if existing is None:
            return jsonify(error="book not found"), 404

        data, error = _parse_book_payload(
            request.get_json(silent=True), require_title_and_author=False
        )
        if error:
            return jsonify(error=error), 400

        # Only update the fields that were actually provided.
        updates = {name: data[name] for name in _BOOK_FIELDS if name in data}
        if not updates:
            return jsonify(error="provide at least one of title, author, year, isbn"), 400

        assignments = ", ".join(f"{name} = ?" for name in updates)
        values = [*updates.values(), bid]
        db.execute(f"UPDATE books SET {assignments} WHERE id = ?", values)
        db.commit()
        row = db.execute("SELECT * FROM books WHERE id = ?", (bid,)).fetchone()
        return jsonify(_book_dict(row)), 200

    @app.delete("/books/<book_id>")
    def delete_book(book_id):
        try:
            bid = int(book_id)
        except (TypeError, ValueError):
            return jsonify(error="book id must be an integer"), 404
        db = get_db()
        cur = db.execute("DELETE FROM books WHERE id = ?", (bid,))
        db.commit()
        if cur.rowcount == 0:
            return jsonify(error="book not found"), 404
        return "", 204

    return app


# Module-level app for `flask --app app run` / `python app.py`.
app = create_app()


if __name__ == "__main__":
    app.run(host=os.environ.get("HOST", "127.0.0.1"), port=int(os.environ.get("PORT", "5000")))
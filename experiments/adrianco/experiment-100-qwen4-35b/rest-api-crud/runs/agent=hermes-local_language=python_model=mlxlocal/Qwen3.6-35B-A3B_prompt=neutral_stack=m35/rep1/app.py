"""Book Collection REST API — Flask + SQLite."""

import sqlite3
import os
from flask import Flask, request, jsonify, g

DATABASE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "books.db")


def get_db():
    """Return a per-request database connection."""
    if "db" not in g:
        g.db = sqlite3.connect(DATABASE)
        g.db.row_factory = sqlite3.Row
        g.db.execute("PRAGMA journal_mode=WAL")
    return g.db


def init_db():
    """Create the books table if it does not exist."""
    db = sqlite3.connect(DATABASE)
    try:
        db.execute(
            """
            CREATE TABLE IF NOT EXISTS books (
                id    INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT    NOT NULL,
                author TEXT   NOT NULL,
                year  INTEGER,
                isbn  TEXT
            )
            """
        )
        db.commit()
    finally:
        db.close()


app = Flask(__name__)
init_db()


@app.teardown_appcontext
def close_db(exception):
    db = g.pop("db", None)
    if db is not None:
        db.close()


# ── helpers ──────────────────────────────────────────────────────────

def _row_to_dict(row):
    return dict(row) if row else None


def _validate_book(payload):
    """Return (errors_dict, clean_data)."""
    errors = {}
    clean = {}

    if not payload:
        return {"detail": "Request body must be JSON"}, None

    title = payload.get("title")
    if not title or not str(title).strip():
        errors["title"] = "Title is required"

    author = payload.get("author")
    if not author or not str(author).strip():
        errors["author"] = "Author is required"

    if errors:
        return errors, None

    clean["title"] = str(title).strip()
    clean["author"] = str(author).strip()
    clean["year"] = payload.get("year")
    clean["isbn"] = payload.get("isbn")
    return None, clean


# ── routes ───────────────────────────────────────────────────────────

@app.route("/health", methods=["GET"])
def health():
    return jsonify({"status": "ok"}), 200


@app.route("/books", methods=["POST"])
def create_book():
    payload = request.get_json(silent=True)
    errors, data = _validate_book(payload)
    if errors:
        return jsonify(errors), 400

    db = get_db()
    cursor = db.execute(
        "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
        (data["title"], data["author"], data["year"], data["isbn"]),
    )
    db.commit()
    book = db.execute("SELECT * FROM books WHERE id = ?", (cursor.lastrowid,)).fetchone()
    return jsonify(_row_to_dict(book)), 201


@app.route("/books", methods=["GET"])
def list_books():
    db = get_db()
    author = request.args.get("author")

    if author:
        rows = db.execute(
            "SELECT * FROM books WHERE author LIKE ?", (f"%{author}%",)
        ).fetchall()
    else:
        rows = db.execute("SELECT * FROM books").fetchall()

    return jsonify([_row_to_dict(r) for r in rows]), 200


@app.route("/books/<int:book_id>", methods=["GET"])
def get_book(book_id):
    db = get_db()
    book = db.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
    if book is None:
        return jsonify({"detail": "Book not found"}), 404
    return jsonify(_row_to_dict(book)), 200


@app.route("/books/<int:book_id>", methods=["PUT"])
def update_book(book_id):
    db = get_db()
    book = db.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
    if book is None:
        return jsonify({"detail": "Book not found"}), 404

    payload = request.get_json(silent=True)
    errors, data = _validate_book(payload)
    if errors:
        return jsonify(errors), 400

    db.execute(
        """
        UPDATE books
        SET title = ?, author = ?, year = ?, isbn = ?
        WHERE id = ?
        """,
        (
            data["title"],
            data["author"],
            data["year"],
            data["isbn"],
            book_id,
        ),
    )
    db.commit()
    book = db.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
    return jsonify(_row_to_dict(book)), 200


@app.route("/books/<int:book_id>", methods=["DELETE"])
def delete_book(book_id):
    db = get_db()
    book = db.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
    if book is None:
        return jsonify({"detail": "Book not found"}), 404

    db.execute("DELETE FROM books WHERE id = ?", (book_id,))
    db.commit()
    return "", 204


if __name__ == "__main__":
    app.run(debug=True)

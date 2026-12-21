"""Book collection REST API (Flask + SQLite).

Run:  python app.py            (listens on http://127.0.0.1:5000)
Tests: venv/bin/pytest -q
"""
import os
import sqlite3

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


def get_db(db_path):
    conn = sqlite3.connect(db_path)
    conn.row_factory = sqlite3.Row
    return conn


def init_db(db_path):
    conn = get_db(db_path)
    try:
        conn.execute(SCHEMA)
        conn.commit()
    finally:
        conn.close()


def row_to_book(row):
    return {
        "id": row["id"],
        "title": row["title"],
        "author": row["author"],
        "year": row["year"],
        "isbn": row["isbn"],
    }


def validate_book(data, partial=False, existing=None):
    """Return (cleaned_dict, error_message). Title/author required & non-empty strings;
    year (if present and not None) must be an int; isbn (if present) a non-empty string."""
    if not isinstance(data, dict):
        return None, "Request body must be a JSON object"
    merged = dict(existing) if existing else {}
    merged.update(data)
    # Keys explicitly set to None mean "clear" for optional fields; title/author None is invalid.
    for field in ("title", "author"):
        if partial and field not in data:
            continue
        value = merged.get(field)
        if not isinstance(value, str) or not value.strip():
            return None, f"'{field}' is required and must be a non-empty string"
    if "year" in data and data["year"] is not None:
        year = data["year"]
        if isinstance(year, bool) or not isinstance(year, int):
            return None, "'year' must be an integer"
    if "isbn" in data and data["isbn"] is not None:
        if not isinstance(data["isbn"], str) or not data["isbn"].strip():
            return None, "'isbn' must be a non-empty string"
    cleaned = {}
    for field in ("title", "author", "year", "isbn"):
        if partial:
            if field in data:
                cleaned[field] = data[field]
        elif field in ("title", "author"):
            cleaned[field] = data[field]
        else:
            cleaned[field] = data.get(field)
    return cleaned, None


def create_app(db_path=None):
    app = Flask(__name__)
    db_path = db_path or os.environ.get("BOOKS_DB", "books.db")
    app.config["BOOKS_DB"] = db_path
    init_db(db_path)

    @app.get("/health")
    def health():
        return jsonify({"status": "ok"})

    @app.post("/books")
    def create_book():
        data = request.get_json(silent=True)
        if data is None:
            return jsonify({"error": "Request body must be valid JSON"}), 400
        cleaned, error = validate_book(data)
        if error:
            return jsonify({"error": error}), 400
        conn = get_db(db_path)
        try:
            cur = conn.execute(
                "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
                (cleaned["title"], cleaned["author"], cleaned["year"], cleaned["isbn"]),
            )
            conn.commit()
            book_id = cur.lastrowid
            row = conn.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
        finally:
            conn.close()
        return jsonify(row_to_book(row)), 201

    @app.get("/books")
    def list_books():
        author = request.args.get("author")
        conn = get_db(db_path)
        try:
            if author is not None:
                rows = conn.execute(
                    "SELECT * FROM books WHERE lower(author) LIKE lower(?) ORDER BY id",
                    (f"%{author}%",),
                ).fetchall()
            else:
                rows = conn.execute("SELECT * FROM books ORDER BY id").fetchall()
        finally:
            conn.close()
        return jsonify([row_to_book(r) for r in rows])

    @app.get("/books/<int:book_id>")
    def get_book(book_id):
        conn = get_db(db_path)
        try:
            row = conn.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
        finally:
            conn.close()
        if row is None:
            return jsonify({"error": "Book not found"}), 404
        return jsonify(row_to_book(row))

    @app.put("/books/<int:book_id>")
    def update_book(book_id):
        data = request.get_json(silent=True)
        if data is None:
            return jsonify({"error": "Request body must be valid JSON"}), 400
        conn = get_db(db_path)
        try:
            row = conn.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
            if row is None:
                return jsonify({"error": "Book not found"}), 404
            existing = row_to_book(row)
            # Validate against the merged record so partial updates keep
            # title/author valid while full updates behave the same.
            cleaned, error = validate_book(data, partial=True, existing=existing)
            if error:
                return jsonify({"error": error}), 400
            merged = {**existing, **cleaned}
            conn.execute(
                "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?",
                (merged["title"], merged["author"], merged["year"], merged["isbn"], book_id),
            )
            conn.commit()
            updated = conn.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
        finally:
            conn.close()
        return jsonify(row_to_book(updated))

    @app.delete("/books/<int:book_id>")
    def delete_book(book_id):
        conn = get_db(db_path)
        try:
            cur = conn.execute("DELETE FROM books WHERE id = ?", (book_id,))
            conn.commit()
        finally:
            conn.close()
        if cur.rowcount == 0:
            return jsonify({"error": "Book not found"}), 404
        return "", 204

    @app.errorhandler(404)
    def not_found(_e):
        return jsonify({"error": "Not found"}), 404

    @app.errorhandler(405)
    def method_not_allowed(_e):
        return jsonify({"error": "Method not allowed"}), 405

    @app.errorhandler(400)
    def bad_request(_e):
        return jsonify({"error": "Bad request"}), 400

    return app


app = create_app()

if __name__ == "__main__":
    app.run(host="127.0.0.1", port=int(os.environ.get("PORT", "5000")))

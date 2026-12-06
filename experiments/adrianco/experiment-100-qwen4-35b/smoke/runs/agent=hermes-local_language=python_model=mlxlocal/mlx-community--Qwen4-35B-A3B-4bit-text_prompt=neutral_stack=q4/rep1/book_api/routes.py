"""HTTP routes for the book collection API.

All endpoints live on a single Blueprint so the application factory can
register them on any Flask app. Request payloads are validated before they
touch the database, and every response is JSON with an explicit status code.
"""

from __future__ import annotations

from typing import Any

from flask import Blueprint, jsonify, request

from .db import get_db, row_to_book

api = Blueprint("api", __name__)

# Fields a client may send when creating or updating a book.
BOOK_FIELDS = ("title", "author", "year", "isbn")
# Fields that must be present (and non-empty) when creating a book.
REQUIRED_FIELDS = ("title", "author")


class ValidationError(Exception):
    """Raised when a request payload fails validation."""


def _clean_payload(data: Any, partial: bool) -> dict[str, Any]:
    """Validate a request payload and return the normalised field dict.

    Raises :class:`ValidationError` with a human-readable message when the
    payload is invalid. ``partial`` indicates an update (PUT) where only the
    supplied fields are changed; a create (POST) requires title and author.
    """
    if not isinstance(data, dict):
        raise ValidationError("Request body must be a JSON object")

    unknown = sorted(set(data) - set(BOOK_FIELDS))
    if unknown:
        raise ValidationError("Unknown field(s): " + ", ".join(unknown))

    clean: dict[str, Any] = {}
    for field in BOOK_FIELDS:
        if field not in data:
            continue
        value = data[field]
        if field in ("title", "author"):
            if not isinstance(value, str) or not value.strip():
                raise ValidationError(f"'{field}' must be a non-empty string")
            clean[field] = value.strip()
        elif field == "year":
            if value is not None and (isinstance(value, bool) or not isinstance(value, int)):
                raise ValidationError("'year' must be an integer")
            clean[field] = value
        else:  # isbn
            if value is not None and not isinstance(value, str):
                raise ValidationError("'isbn' must be a string")
            clean[field] = value.strip() if isinstance(value, str) else value

    if not partial:
        for field in REQUIRED_FIELDS:
            if field not in clean:
                raise ValidationError(f"'{field}' is required")
    elif not clean:
        raise ValidationError("Provide at least one field to update")

    return clean


def _payload_or_400(partial: bool):
    """Read the JSON body, validate it, and return ``(payload, None)``.

    On invalid input returns ``(None, (response, 400))`` so callers can
    short-circuit with the error response.
    """
    try:
        return _clean_payload(request.get_json(silent=True), partial), None
    except ValidationError as exc:
        return None, (jsonify(error=str(exc)), 400)


@api.get("/health")
def health() -> Any:
    """Liveness probe."""
    return jsonify(status="ok")


@api.get("/books")
def list_books() -> Any:
    """List all books, optionally filtered by an exact ``?author=`` match."""
    author = request.args.get("author")
    db = get_db()
    if author is not None:
        rows = db.execute(
            "SELECT * FROM books WHERE author = ? ORDER BY id", (author,)
        ).fetchall()
    else:
        rows = db.execute("SELECT * FROM books ORDER BY id").fetchall()
    return jsonify([row_to_book(row) for row in rows])


@api.get("/books/<int:book_id>")
def get_book(book_id: int) -> Any:
    """Return a single book by id, or 404 if it does not exist."""
    row = get_db().execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
    if row is None:
        return jsonify(error=f"Book {book_id} not found"), 404
    return jsonify(row_to_book(row))


@api.post("/books")
def create_book() -> Any:
    """Create a new book and return it with a 201 status."""
    payload, error = _payload_or_400(partial=False)
    if error is not None:
        return error

    db = get_db()
    cursor = db.execute(
        "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
        (payload["title"], payload["author"], payload.get("year"), payload.get("isbn")),
    )
    db.commit()
    row = db.execute("SELECT * FROM books WHERE id = ?", (cursor.lastrowid,)).fetchone()
    return jsonify(row_to_book(row)), 201


@api.put("/books/<int:book_id>")
def update_book(book_id: int) -> Any:
    """Update the given fields of a book (partial update)."""
    payload, error = _payload_or_400(partial=True)
    if error is not None:
        return error

    db = get_db()
    row = db.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
    if row is None:
        return jsonify(error=f"Book {book_id} not found"), 404

    assignments = ", ".join(f"{field} = ?" for field in payload)
    db.execute(
        f"UPDATE books SET {assignments} WHERE id = ?",
        [*payload.values(), book_id],
    )
    db.commit()
    row = db.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
    return jsonify(row_to_book(row))


@api.delete("/books/<int:book_id>")
def delete_book(book_id: int) -> Any:
    """Delete a book and return the removed record."""
    db = get_db()
    row = db.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
    if row is None:
        return jsonify(error=f"Book {book_id} not found"), 404

    db.execute("DELETE FROM books WHERE id = ?", (book_id,))
    db.commit()
    return jsonify(row_to_book(row))

"""SQLite storage for the book collection."""

import sqlite3
from contextlib import contextmanager

SCHEMA = """
CREATE TABLE IF NOT EXISTS books (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    title  TEXT NOT NULL,
    author TEXT NOT NULL,
    year   INTEGER,
    isbn   TEXT
)
"""


class BookRepository:
    """CRUD operations on books.

    Every operation opens its own connection, so one instance can safely be
    shared between server threads. For the same reason ``path`` must be a file:
    ``":memory:"`` would give each operation a separate, empty database.
    """

    def __init__(self, path):
        self.path = str(path)
        with self._connect() as conn:
            conn.execute(SCHEMA)

    @contextmanager
    def _connect(self):
        """Yield a connection; commit on success, roll back on error, close."""
        conn = sqlite3.connect(self.path, timeout=10)
        try:
            conn.row_factory = sqlite3.Row
            # SQLite's own NOCASE/lower() only handle ASCII.
            conn.create_function("casefold", 1, str.casefold, deterministic=True)
            with conn:
                yield conn
        finally:
            conn.close()

    def ping(self):
        """Raise ``sqlite3.Error`` if the books table cannot be queried."""
        with self._connect() as conn:
            conn.execute("SELECT 1 FROM books LIMIT 1").fetchone()

    def create(self, book):
        with self._connect() as conn:
            cursor = conn.execute(
                "INSERT INTO books (title, author, year, isbn) "
                "VALUES (:title, :author, :year, :isbn)",
                book,
            )
            return {"id": cursor.lastrowid, **book}

    def list(self, author=None):
        query = "SELECT id, title, author, year, isbn FROM books"
        params = ()
        if author is not None:
            query += " WHERE casefold(author) = ?"
            params = (author.casefold(),)
        with self._connect() as conn:
            rows = conn.execute(query + " ORDER BY id", params).fetchall()
        return [dict(row) for row in rows]

    def get(self, book_id):
        """Return the book, or ``None`` if there is no book with that ID."""
        with self._connect() as conn:
            row = conn.execute(
                "SELECT id, title, author, year, isbn FROM books WHERE id = ?",
                (book_id,),
            ).fetchone()
        return dict(row) if row else None

    def update(self, book_id, book):
        """Replace a book's fields. Return ``None`` if it does not exist."""
        with self._connect() as conn:
            cursor = conn.execute(
                "UPDATE books SET title = :title, author = :author, "
                "year = :year, isbn = :isbn WHERE id = :id",
                {**book, "id": book_id},
            )
        return {"id": book_id, **book} if cursor.rowcount else None

    def delete(self, book_id):
        """Delete a book. Return ``False`` if it does not exist."""
        with self._connect() as conn:
            cursor = conn.execute("DELETE FROM books WHERE id = ?", (book_id,))
        return cursor.rowcount > 0

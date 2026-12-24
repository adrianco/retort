"""SQLite storage for books."""

import sqlite3
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path

from .schemas import Book, BookIn

# AUTOINCREMENT keeps the id of a deleted book from being handed to a new one.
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
    """Opens one connection per operation, so it is safe to share across threads.

    For the same reason ``db_path`` must be a file: each connection to
    ``:memory:`` would see its own empty database.
    """

    def __init__(self, db_path: str | Path) -> None:
        self._db_path = db_path

    @contextmanager
    def _connect(self) -> Iterator[sqlite3.Connection]:
        conn = sqlite3.connect(self._db_path)
        try:
            conn.row_factory = sqlite3.Row
            # SQLite's own LOWER() and LIKE only fold ASCII letters.
            conn.create_function("casefold", 1, str.casefold, deterministic=True)
            with conn:  # commit on success, roll back on error
                yield conn
        finally:
            conn.close()

    def init_schema(self) -> None:
        with self._connect() as conn:
            conn.execute(SCHEMA)

    def ping(self) -> None:
        """Raise ``sqlite3.Error`` if the books table cannot be read."""
        with self._connect() as conn:
            conn.execute("SELECT 1 FROM books LIMIT 1").fetchone()

    def create(self, data: BookIn) -> Book:
        with self._connect() as conn:
            cursor = conn.execute(
                "INSERT INTO books (title, author, year, isbn) "
                "VALUES (:title, :author, :year, :isbn)",
                data.model_dump(),
            )
            return Book(id=cursor.lastrowid, **data.model_dump())

    def find(self, author: str | None = None) -> list[Book]:
        query = "SELECT * FROM books"
        params: tuple[str, ...] = ()
        if author:
            query += " WHERE instr(casefold(author), casefold(?)) > 0"
            params = (author,)
        with self._connect() as conn:
            rows = conn.execute(query + " ORDER BY id", params).fetchall()
        return [Book(**row) for row in rows]

    def get(self, book_id: int) -> Book | None:
        with self._connect() as conn:
            row = conn.execute(
                "SELECT * FROM books WHERE id = ?", (book_id,)
            ).fetchone()
        return Book(**row) if row else None

    def update(self, book_id: int, data: BookIn) -> Book | None:
        with self._connect() as conn:
            cursor = conn.execute(
                "UPDATE books SET title = :title, author = :author, "
                "year = :year, isbn = :isbn WHERE id = :id",
                {**data.model_dump(), "id": book_id},
            )
        if cursor.rowcount == 0:
            return None
        return Book(id=book_id, **data.model_dump())

    def delete(self, book_id: int) -> bool:
        with self._connect() as conn:
            cursor = conn.execute("DELETE FROM books WHERE id = ?", (book_id,))
        return cursor.rowcount > 0

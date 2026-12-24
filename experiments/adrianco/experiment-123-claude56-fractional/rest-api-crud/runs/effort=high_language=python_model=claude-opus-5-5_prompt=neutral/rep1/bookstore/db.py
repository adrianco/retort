"""SQLite persistence layer for books."""

from __future__ import annotations

import sqlite3
import threading
from datetime import datetime, timezone
from typing import Any

SCHEMA = """
CREATE TABLE IF NOT EXISTS books (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    title      TEXT    NOT NULL,
    author     TEXT    NOT NULL,
    year       INTEGER,
    isbn       TEXT,
    created_at TEXT    NOT NULL,
    updated_at TEXT    NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_books_author ON books (author);
"""

COLUMNS = ("id", "title", "author", "year", "isbn", "created_at", "updated_at")


def _now() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds").replace("+00:00", "Z")


def _casefold(value: Any) -> Any:
    return value.casefold() if isinstance(value, str) else value


class BookRepository:
    """Thread-safe CRUD access to the ``books`` table.

    A single connection is shared and guarded by a lock, which keeps the
    implementation simple and also works for ``:memory:`` databases.
    """

    def __init__(self, path: str = "books.db") -> None:
        self._lock = threading.Lock()
        self._conn = sqlite3.connect(path, check_same_thread=False)
        self._conn.row_factory = sqlite3.Row
        # Unicode-aware case-insensitive comparison (SQLite's lower() is ASCII-only).
        self._conn.create_function("casefold", 1, _casefold, deterministic=True)
        with self._lock, self._conn:
            self._conn.executescript(SCHEMA)

    def close(self) -> None:
        with self._lock:
            self._conn.close()

    def ping(self) -> bool:
        try:
            with self._lock:
                self._conn.execute("SELECT 1").fetchone()
            return True
        except sqlite3.Error:
            return False

    @staticmethod
    def _to_dict(row: sqlite3.Row | None) -> dict[str, Any] | None:
        return None if row is None else {col: row[col] for col in COLUMNS}

    def create(self, data: dict[str, Any]) -> dict[str, Any]:
        now = _now()
        with self._lock, self._conn:
            cur = self._conn.execute(
                "INSERT INTO books (title, author, year, isbn, created_at, updated_at) "
                "VALUES (?, ?, ?, ?, ?, ?)",
                (data["title"], data["author"], data.get("year"), data.get("isbn"), now, now),
            )
            row = self._conn.execute("SELECT * FROM books WHERE id = ?", (cur.lastrowid,)).fetchone()
        return self._to_dict(row)  # type: ignore[return-value]

    def get(self, book_id: int) -> dict[str, Any] | None:
        with self._lock:
            row = self._conn.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
        return self._to_dict(row)

    def list(self, author: str | None = None) -> list[dict[str, Any]]:
        sql = "SELECT * FROM books"
        params: tuple[Any, ...] = ()
        if author is not None:
            sql += " WHERE casefold(author) = ?"
            params = (author.strip().casefold(),)
        sql += " ORDER BY id"
        with self._lock:
            rows = self._conn.execute(sql, params).fetchall()
        return [self._to_dict(r) for r in rows]  # type: ignore[misc]

    def update(self, book_id: int, data: dict[str, Any]) -> dict[str, Any] | None:
        with self._lock, self._conn:
            cur = self._conn.execute(
                "UPDATE books SET title = ?, author = ?, year = ?, isbn = ?, updated_at = ? "
                "WHERE id = ?",
                (data["title"], data["author"], data.get("year"), data.get("isbn"), _now(), book_id),
            )
            if cur.rowcount == 0:
                return None
            row = self._conn.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
        return self._to_dict(row)

    def delete(self, book_id: int) -> bool:
        with self._lock, self._conn:
            cur = self._conn.execute("DELETE FROM books WHERE id = ?", (book_id,))
        return cur.rowcount > 0

"""SQLite data-access helpers for the book collection API.

The module owns the ``books`` table schema and exposes a small set of
functions used by the request handlers. Connections are opened per request
and stashed on Flask's ``g`` so a single request reuses one connection.
"""

from __future__ import annotations

import sqlite3
from typing import Any, Optional

from flask import current_app, g

SCHEMA = """
CREATE TABLE IF NOT EXISTS books (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    title  TEXT NOT NULL,
    author TEXT NOT NULL,
    year   INTEGER,
    isbn   TEXT
);
CREATE INDEX IF NOT EXISTS idx_books_author ON books (author);
"""


def connect(database: str) -> sqlite3.Connection:
    """Open a SQLite connection with dict-like row access."""
    conn = sqlite3.connect(database)
    conn.row_factory = sqlite3.Row
    return conn


def init_db(database: str) -> None:
    """Create the schema if it does not already exist."""
    conn = connect(database)
    try:
        conn.executescript(SCHEMA)
        conn.commit()
    finally:
        conn.close()


def get_db() -> sqlite3.Connection:
    """Return the per-request database connection, opening it on first use."""
    if "db" not in g:
        g.db = connect(current_app.config["DATABASE"])
    return g.db


def close_db(_exc: Optional[BaseException] = None) -> None:
    """Close the request's database connection (app-context teardown)."""
    db = g.pop("db", None)
    if db is not None:
        db.close()


def row_to_book(row: sqlite3.Row) -> dict[str, Any]:
    """Convert a database row into a plain book dictionary."""
    return {
        "id": row["id"],
        "title": row["title"],
        "author": row["author"],
        "year": row["year"],
        "isbn": row["isbn"],
    }

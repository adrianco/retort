"""Integration tests for the Book Collection REST API."""

import os
import pytest
import sqlite3

from app import app, DATABASE, init_db


@pytest.fixture(autouse=True)
def client_and_db(tmp_path):
    """Provide a Flask test client and an isolated SQLite database."""
    db_path = str(tmp_path / "books.db")
    old_db = DATABASE

    # Override the global DATABASE path used by app module
    import app as app_module
    app_module.DATABASE = db_path
    app_module.init_db()

    app.config["TESTING"] = True
    test_client = app.test_client()

    yield test_client

    # Restore original path
    app_module.DATABASE = old_db


def _json(c, method, url, data=None):
    handler = getattr(c, method.lower())
    return handler(url, json=data, content_type="application/json")


# ── health ───────────────────────────────────────────────────────────

def test_health(client_and_db):
    c = client_and_db
    resp = c.get("/health")
    assert resp.status_code == 200
    assert resp.get_json()["status"] == "ok"


# ── create ───────────────────────────────────────────────────────────

def test_create_book(client_and_db):
    c = client_and_db
    resp = _json(c, "POST", "/books", {
        "title": "The Great Gatsby",
        "author": "F. Scott Fitzgerald",
        "year": 1925,
        "isbn": "978-0743273565",
    })
    assert resp.status_code == 201
    body = resp.get_json()
    assert body["title"] == "The Great Gatsby"
    assert body["author"] == "F. Scott Fitzgerald"
    assert body["year"] == 1925
    assert body["isbn"] == "978-0743273565"
    assert body["id"] is not None


def test_create_book_missing_title(client_and_db):
    c = client_and_db
    resp = _json(c, "POST", "/books", {
        "author": "Someone",
        "year": 2000,
    })
    assert resp.status_code == 400
    assert "title" in resp.get_json()


def test_create_book_missing_author(client_and_db):
    c = client_and_db
    resp = _json(c, "POST", "/books", {
        "title": "Some Book",
        "year": 2000,
    })
    assert resp.status_code == 400
    assert "author" in resp.get_json()


def test_create_book_empty_body(client_and_db):
    c = client_and_db
    resp = c.post("/books", content_type="application/json")
    assert resp.status_code == 400


# ── list ─────────────────────────────────────────────────────────────

def test_list_books_empty(client_and_db):
    c = client_and_db
    resp = c.get("/books")
    assert resp.status_code == 200
    assert resp.get_json() == []


def test_list_books_with_data(client_and_db):
    c = client_and_db
    _json(c, "POST", "/books", {
        "title": "Book A", "author": "Alice", "year": 2001
    })
    _json(c, "POST", "/books", {
        "title": "Book B", "author": "Bob", "year": 2002
    })
    _json(c, "POST", "/books", {
        "title": "Book C", "author": "Alice", "year": 2003
    })

    resp = c.get("/books")
    assert resp.status_code == 200
    assert len(resp.get_json()) == 3


def test_list_books_filter_by_author(client_and_db):
    c = client_and_db
    _json(c, "POST", "/books", {
        "title": "Book A", "author": "Alice", "year": 2001
    })
    _json(c, "POST", "/books", {
        "title": "Book B", "author": "Bob", "year": 2002
    })

    resp = c.get("/books?author=Alice")
    assert resp.status_code == 200
    books = resp.get_json()
    assert len(books) == 1
    assert books[0]["author"] == "Alice"


# ── get by id ────────────────────────────────────────────────────────

def test_get_book(client_and_db):
    c = client_and_db
    created = _json(c, "POST", "/books", {
        "title": "Dune", "author": "Frank Herbert", "year": 1965
    })
    book_id = created.get_json()["id"]

    resp = c.get(f"/books/{book_id}")
    assert resp.status_code == 200
    assert resp.get_json()["title"] == "Dune"


def test_get_book_not_found(client_and_db):
    c = client_and_db
    resp = c.get("/books/9999")
    assert resp.status_code == 404


# ── update ───────────────────────────────────────────────────────────

def test_update_book(client_and_db):
    c = client_and_db
    created = _json(c, "POST", "/books", {
        "title": "Old Title", "author": "Old Author", "year": 2000
    })
    book_id = created.get_json()["id"]

    resp = _json(c, "PUT", f"/books/{book_id}", {
        "title": "New Title", "author": "New Author", "year": 2024
    })
    assert resp.status_code == 200
    assert resp.get_json()["title"] == "New Title"
    assert resp.get_json()["year"] == 2024


def test_update_book_not_found(client_and_db):
    c = client_and_db
    resp = _json(c, "PUT", "/books/9999", {
        "title": "Ghost", "author": "Nobody"
    })
    assert resp.status_code == 404


def test_update_book_invalid(client_and_db):
    c = client_and_db
    created = _json(c, "POST", "/books", {
        "title": "Valid", "author": "Valid", "year": 2000
    })
    book_id = created.get_json()["id"]

    resp = _json(c, "PUT", f"/books/{book_id}", {"title": "No Author"})
    assert resp.status_code == 400


# ── delete ───────────────────────────────────────────────────────────

def test_delete_book(client_and_db):
    c = client_and_db
    created = _json(c, "POST", "/books", {
        "title": "To Delete", "author": "Author", "year": 2000
    })
    book_id = created.get_json()["id"]

    resp = c.delete(f"/books/{book_id}")
    assert resp.status_code == 204

    resp = c.get(f"/books/{book_id}")
    assert resp.status_code == 404


def test_delete_book_not_found(client_and_db):
    c = client_and_db
    resp = c.delete("/books/9999")
    assert resp.status_code == 404

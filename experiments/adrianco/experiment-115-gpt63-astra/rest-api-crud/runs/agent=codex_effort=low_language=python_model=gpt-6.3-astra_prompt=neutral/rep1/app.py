"""Book collection JSON API."""
import json
import os
import re
import sqlite3
from http import HTTPStatus
from urllib.parse import parse_qs
from wsgiref.simple_server import make_server


def read_book(env):
    if env.get("CONTENT_TYPE", "").split(";")[0].strip().lower() != "application/json":
        raise ValueError("Expected application/json")
    try:
        size = int(env.get("CONTENT_LENGTH") or 0)
        if not 0 < size <= 1048576:
            raise ValueError
        data = json.loads(env["wsgi.input"].read(size).decode("utf-8"))
    except (ValueError, RecursionError):
        raise ValueError("Expected valid JSON up to 1 MiB") from None
    if not isinstance(data, dict):
        raise ValueError("Expected a JSON object")
    for field in ("title", "author"):
        value = data.get(field)
        if not isinstance(value, str) or not value.strip():
            raise ValueError(f"{field} must be a non-empty string")
        data[field] = value.strip()
    year, isbn = data.get("year"), data.get("isbn")
    if year is not None and (type(year) is not int or not -2**63 <= year < 2**63):
        raise ValueError("year must be a signed 64-bit integer or null")
    if isbn is not None and not isinstance(isbn, str):
        raise ValueError("isbn must be a string or null")
    return data["title"], data["author"], year, isbn


def dispatch(db, env):
    method, path = env["REQUEST_METHOD"], env["PATH_INFO"]
    if path == "/health":
        if method == "GET":
            return 200, {"status": "ok"}, []
        return 405, {"error": "Method not allowed"}, [("Allow", "GET")]

    match = re.fullmatch(r"/books(?:/([0-9]+))?/?", path)
    missing = (404, {"error": "Not found"}, [])
    if not match:
        return missing
    raw_id = match[1]
    allowed = ("GET", "PUT", "DELETE") if raw_id else ("GET", "POST")
    if method not in allowed:
        return 405, {"error": "Method not allowed"}, [("Allow", ", ".join(allowed))]

    if raw_id is None and method == "GET":
        query = parse_qs(env.get("QUERY_STRING", ""), keep_blank_values=True)
        if "author" in query:
            rows = db.execute("SELECT * FROM books WHERE author = ? ORDER BY id",
                              (query["author"][0],))
        else:
            rows = db.execute("SELECT * FROM books ORDER BY id")
        return 200, [dict(row) for row in rows], []

    if raw_id:
        if len(raw_id) > 19 or int(raw_id) >= 2**63:
            return missing
        book_id = int(raw_id)
    if method == "DELETE":
        if not db.execute("DELETE FROM books WHERE id = ?", (book_id,)).rowcount:
            return missing
        return 200, {"deleted": book_id}, []
    if method == "POST":
        book_id = db.execute(
            "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
            read_book(env)).lastrowid
    elif method == "PUT":
        db.execute("UPDATE books SET title=?, author=?, year=?, isbn=? WHERE id=?",
                   (*read_book(env), book_id))

    row = db.execute("SELECT * FROM books WHERE id = ?", (book_id,)).fetchone()
    if row is None:
        return missing
    if method == "POST":
        return 201, dict(row), [("Location", f"/books/{book_id}")]
    return 200, dict(row), []


def create_app(database="books.db"):
    with sqlite3.connect(database) as db:
        db.execute("""CREATE TABLE IF NOT EXISTS books (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL, author TEXT NOT NULL, year INTEGER, isbn TEXT
        )""")
    db.close()

    def application(env, start_response):
        connection = sqlite3.connect(database)
        connection.row_factory = sqlite3.Row
        try:
            with connection:
                status, result, headers = dispatch(connection, env)
        except ValueError as exc:
            status, result, headers = 400, {"error": str(exc)}, []
        except sqlite3.Error:
            status, result, headers = 500, {"error": "Database error"}, []
        finally:
            connection.close()
        body = json.dumps(result).encode()
        headers.extend([("Content-Type", "application/json"), ("Content-Length", str(len(body)))])
        start_response(f"{status} {HTTPStatus(status).phrase}", headers)
        return [body]

    return application


if __name__ == "__main__":
    app = create_app(os.getenv("BOOKS_DB", "books.db"))
    with make_server("127.0.0.1", int(os.getenv("PORT", "8000")), app) as server:
        print(f"Serving on http://127.0.0.1:{server.server_port}")
        server.serve_forever()

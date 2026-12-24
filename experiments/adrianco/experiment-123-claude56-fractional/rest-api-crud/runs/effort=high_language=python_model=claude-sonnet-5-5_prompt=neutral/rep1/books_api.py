"""Book collection REST API: stdlib-only WSGI app backed by SQLite."""
import json
import os
import re
import sqlite3
from wsgiref.simple_server import WSGIRequestHandler, make_server

DEFAULT_DB = os.environ.get("BOOKS_DB", "books.db")
MAX_BODY = 1_000_000
FIELDS = ("title", "author", "year", "isbn")

SCHEMA = """
CREATE TABLE IF NOT EXISTS books (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    title  TEXT NOT NULL,
    author TEXT NOT NULL,
    year   INTEGER,
    isbn   TEXT
)
"""

STATUS_TEXT = {
    200: "OK", 201: "Created", 204: "No Content", 400: "Bad Request",
    404: "Not Found", 405: "Method Not Allowed", 413: "Payload Too Large",
    415: "Unsupported Media Type", 422: "Unprocessable Entity",
    500: "Internal Server Error",
}


class HTTPError(Exception):
    def __init__(self, status, message, details=None):
        super().__init__(message)
        self.status, self.message, self.details = status, message, details


def validate(data, partial=False):
    """Validate and normalise a book payload. Returns dict of clean fields."""
    if not isinstance(data, dict):
        raise HTTPError(400, "Request body must be a JSON object")
    errors = {}
    clean = {}
    for key in ("title", "author"):
        if key in data or not partial:
            v = data.get(key)
            if not isinstance(v, str) or not v.strip():
                errors[key] = "is required and must be a non-empty string"
            else:
                clean[key] = v.strip()
    if data.get("year") is not None:
        y = data["year"]
        if isinstance(y, bool) or not isinstance(y, int):
            errors["year"] = "must be an integer"
        else:
            clean["year"] = y
    elif "year" in data:
        clean["year"] = None
    if data.get("isbn") is not None:
        i = data["isbn"]
        if not isinstance(i, str):
            errors["isbn"] = "must be a string"
        else:
            clean["isbn"] = i.strip() or None
    elif "isbn" in data:
        clean["isbn"] = None
    if errors:
        raise HTTPError(422, "Validation failed", errors)
    return clean


class BooksApp:
    """WSGI application. Each request opens its own SQLite connection."""

    def __init__(self, db_path=None):
        self.db_path = db_path or DEFAULT_DB
        with self._conn() as c:
            c.execute(SCHEMA)

    def _conn(self):
        conn = sqlite3.connect(self.db_path)
        conn.row_factory = sqlite3.Row
        return _Closing(conn)

    # ---- handlers -------------------------------------------------------
    def health(self, env, body):
        with self._conn() as c:
            c.execute("SELECT 1")
        return 200, {"status": "ok"}

    def create(self, env, body):
        data = validate(body)
        with self._conn() as c:
            cur = c.execute(
                "INSERT INTO books (title, author, year, isbn) VALUES (?,?,?,?)",
                (data["title"], data["author"], data.get("year"), data.get("isbn")),
            )
            row = c.execute("SELECT * FROM books WHERE id=?", (cur.lastrowid,)).fetchone()
        return 201, dict(row)

    def list(self, env, body):
        qs = _parse_qs(env.get("QUERY_STRING", ""))
        sql, args = "SELECT * FROM books", []
        if "author" in qs:
            sql += " WHERE author = ? COLLATE NOCASE"
            args.append(qs["author"])
        sql += " ORDER BY id"
        with self._conn() as c:
            rows = c.execute(sql, args).fetchall()
        return 200, [dict(r) for r in rows]

    def get(self, env, body, book_id):
        with self._conn() as c:
            row = c.execute("SELECT * FROM books WHERE id=?", (book_id,)).fetchone()
        if row is None:
            raise HTTPError(404, "Book not found")
        return 200, dict(row)

    def update(self, env, body, book_id):
        # PUT replaces the representation: title and author are required.
        data = validate(body)
        data.setdefault("year", None)
        data.setdefault("isbn", None)
        with self._conn() as c:
            cur = c.execute(
                "UPDATE books SET title=?, author=?, year=?, isbn=? WHERE id=?",
                (data["title"], data["author"], data["year"], data["isbn"], book_id),
            )
            if cur.rowcount == 0:
                raise HTTPError(404, "Book not found")
            row = c.execute("SELECT * FROM books WHERE id=?", (book_id,)).fetchone()
        return 200, dict(row)

    def delete(self, env, body, book_id):
        with self._conn() as c:
            cur = c.execute("DELETE FROM books WHERE id=?", (book_id,))
        if cur.rowcount == 0:
            raise HTTPError(404, "Book not found")
        return 204, None

    # ---- routing --------------------------------------------------------
    def route(self, method, path):
        if path == "/health":
            return {"GET": self.health}, ()
        if path == "/books":
            return {"GET": self.list, "POST": self.create}, ()
        m = re.fullmatch(r"/books/(\d+)", path)
        if m:
            return {"GET": self.get, "PUT": self.update, "DELETE": self.delete}, (int(m.group(1)),)
        raise HTTPError(404, "Not found")

    def __call__(self, env, start_response):
        extra = []
        try:
            method = env["REQUEST_METHOD"].upper()
            handlers, args = self.route(method, env.get("PATH_INFO", "/").rstrip("/") or "/")
            if method not in handlers:
                extra = [("Allow", ", ".join(sorted(handlers)))]
                raise HTTPError(405, "Method not allowed")
            body = _read_json(env) if method in ("POST", "PUT") else None
            status, payload = handlers[method](env, body, *args)
        except HTTPError as e:
            status = e.status
            payload = {"error": e.message}
            if e.details:
                payload["details"] = e.details
        except Exception:  # pragma: no cover - safety net
            status, payload = 500, {"error": "Internal server error"}
        data = b"" if payload is None else json.dumps(payload).encode()
        headers = [("Content-Length", str(len(data)))] + extra
        if data:
            headers.append(("Content-Type", "application/json"))
        start_response(f"{status} {STATUS_TEXT[status]}", headers)
        return [data]


class _Closing:
    """sqlite3 connection context manager that commits/rolls back AND closes."""

    def __init__(self, conn):
        self.conn = conn

    def __enter__(self):
        return self.conn

    def __exit__(self, exc_type, exc, tb):
        try:
            if exc_type is None:
                self.conn.commit()
            else:
                self.conn.rollback()
        finally:
            self.conn.close()
        return False


def _parse_qs(qs):
    from urllib.parse import parse_qsl
    return dict(parse_qsl(qs, keep_blank_values=True))


def _read_json(env):
    try:
        length = int(env.get("CONTENT_LENGTH") or 0)
    except ValueError:
        raise HTTPError(400, "Invalid Content-Length")
    if length > MAX_BODY:
        raise HTTPError(413, "Request body too large")
    raw = env["wsgi.input"].read(length) if length else b""
    if not raw:
        raise HTTPError(400, "Request body is required")
    try:
        return json.loads(raw)
    except (ValueError, UnicodeDecodeError):
        raise HTTPError(400, "Malformed JSON")


class _QuietHandler(WSGIRequestHandler):
    def log_message(self, *a):
        pass


def serve(host="127.0.0.1", port=8000, db_path=None, quiet=False):
    app = BooksApp(db_path)
    kw = {"handler_class": _QuietHandler} if quiet else {}
    return make_server(host, port, app, **kw)


if __name__ == "__main__":
    host = os.environ.get("HOST", "127.0.0.1")
    port = int(os.environ.get("PORT", "8000"))
    srv = serve(host, port)
    print(f"Serving on http://{host}:{port}")
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass

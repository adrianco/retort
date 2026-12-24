"""HTTP layer: routing, JSON (de)serialisation and status codes."""

from __future__ import annotations

import argparse
import json
import logging
import os
import re
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any, Callable
from urllib.parse import parse_qs, urlsplit

from bookstore import __version__
from bookstore.db import BookRepository
from bookstore.validation import ValidationError, validate_book

log = logging.getLogger("bookstore")

MAX_BODY_BYTES = 1024 * 1024
MAX_DISCARD_BYTES = 16 * 1024 * 1024


class BookHTTPServer(ThreadingHTTPServer):
    daemon_threads = True
    request_queue_size = 128  # listen backlog; the default of 5 is easily overrun


class HTTPError(Exception):
    def __init__(self, status: HTTPStatus, message: str, *, details: Any = None,
                 headers: dict[str, str] | None = None) -> None:
        super().__init__(message)
        self.status = status
        self.message = message
        self.details = details
        self.headers = headers or {}


Response = tuple[HTTPStatus, Any, dict[str, str]]
Handler = Callable[["BookRequestHandler", dict[str, str]], Response]


class BookRequestHandler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    server_version = f"BookstoreAPI/{__version__}"
    repo: BookRepository  # injected by make_server()

    # ----------------------------------------------------------------- helpers
    def _read_json(self) -> Any:
        length_header = self.headers.get("Content-Length")
        try:
            length = int(length_header) if length_header is not None else 0
        except ValueError:
            raise HTTPError(HTTPStatus.BAD_REQUEST, "Invalid Content-Length header")
        if length < 0:
            raise HTTPError(HTTPStatus.BAD_REQUEST, "Invalid Content-Length header")
        if length > MAX_BODY_BYTES:
            self._discard_body(length)
            raise HTTPError(HTTPStatus.REQUEST_ENTITY_TOO_LARGE,
                            f"Request body exceeds {MAX_BODY_BYTES} bytes")
        raw = self.rfile.read(length) if length else b""
        self._body_read = True
        if not raw.strip():
            raise HTTPError(HTTPStatus.BAD_REQUEST, "Request body is required")
        try:
            return json.loads(raw)
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            raise HTTPError(HTTPStatus.BAD_REQUEST, f"Malformed JSON: {exc}")

    def _discard_body(self, length: int) -> None:
        """Drain an oversized body so the client can read our error response.

        Bodies beyond MAX_DISCARD_BYTES are not drained; the connection is
        closed instead (the client may then see a reset).
        """
        if length > MAX_DISCARD_BYTES:
            self.close_connection = True
            return
        remaining = length
        while remaining > 0:
            chunk = self.rfile.read(min(remaining, 64 * 1024))
            if not chunk:
                break
            remaining -= len(chunk)
        self._body_read = True

    def _send(self, status: HTTPStatus, payload: Any = None,
              headers: dict[str, str] | None = None) -> None:
        body = b"" if payload is None else json.dumps(payload).encode("utf-8")
        if not getattr(self, "_body_read", False) and self.headers.get("Content-Length", "0") != "0":
            # An unread request body would corrupt the next request on this
            # keep-alive connection, so close it after responding.
            self.close_connection = True
        self.send_response(status)
        if payload is not None:
            self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        for name, value in (headers or {}).items():
            self.send_header(name, value)
        self.end_headers()
        if body and self.command != "HEAD":
            self.wfile.write(body)

    def _book_or_404(self, raw_id: str) -> tuple[int, dict[str, Any]]:
        book_id = int(raw_id)
        book = self.repo.get(book_id)
        if book is None:
            raise HTTPError(HTTPStatus.NOT_FOUND, f"Book {book_id} not found")
        return book_id, book

    # ---------------------------------------------------------------- handlers
    def health(self, _params: dict[str, str]) -> Response:
        if self.repo.ping():
            return HTTPStatus.OK, {"status": "ok", "database": "ok"}, {}
        return HTTPStatus.SERVICE_UNAVAILABLE, {"status": "error", "database": "unavailable"}, {}

    def list_books(self, _params: dict[str, str]) -> Response:
        query = parse_qs(urlsplit(self.path).query)
        author = query.get("author", [None])[0]
        return HTTPStatus.OK, self.repo.list(author=author or None), {}

    def create_book(self, _params: dict[str, str]) -> Response:
        data = validate_book(self._read_json())
        book = self.repo.create(data)
        return HTTPStatus.CREATED, book, {"Location": f"/books/{book['id']}"}

    def get_book(self, params: dict[str, str]) -> Response:
        _, book = self._book_or_404(params["id"])
        return HTTPStatus.OK, book, {}

    def update_book(self, params: dict[str, str]) -> Response:
        payload = self._read_json()
        book_id, existing = self._book_or_404(params["id"])
        data = validate_book(payload, existing=existing)
        updated = self.repo.update(book_id, data)
        if updated is None:  # deleted concurrently
            raise HTTPError(HTTPStatus.NOT_FOUND, f"Book {book_id} not found")
        return HTTPStatus.OK, updated, {}

    def delete_book(self, params: dict[str, str]) -> Response:
        book_id = int(params["id"])
        if not self.repo.delete(book_id):
            raise HTTPError(HTTPStatus.NOT_FOUND, f"Book {book_id} not found")
        return HTTPStatus.NO_CONTENT, None, {}

    ROUTES: list[tuple[re.Pattern[str], dict[str, Handler]]] = [
        (re.compile(r"^/health/?$"), {"GET": health}),
        (re.compile(r"^/books/?$"), {"GET": list_books, "POST": create_book}),
        (re.compile(r"^/books/(?P<id>\d{1,18})/?$"),
         {"GET": get_book, "PUT": update_book, "DELETE": delete_book}),
    ]

    # ---------------------------------------------------------------- dispatch
    def _dispatch(self) -> None:
        self._body_read = False
        try:
            path = urlsplit(self.path).path
            for pattern, methods in self.ROUTES:
                match = pattern.match(path)
                if not match:
                    continue
                method = "GET" if self.command == "HEAD" else self.command
                handler = methods.get(method)
                if handler is None:
                    allowed = ", ".join(sorted(methods))
                    raise HTTPError(HTTPStatus.METHOD_NOT_ALLOWED,
                                    f"Method {self.command} not allowed on {path}",
                                    headers={"Allow": allowed})
                status, payload, headers = handler(self, match.groupdict())
                self._send(status, payload, headers)
                return
            raise HTTPError(HTTPStatus.NOT_FOUND, f"No route for {path}")
        except ValidationError as exc:
            self._send(HTTPStatus.BAD_REQUEST,
                       {"error": "Validation failed", "details": exc.errors})
        except HTTPError as exc:
            body: dict[str, Any] = {"error": exc.message}
            if exc.details is not None:
                body["details"] = exc.details
            self._send(exc.status, body, exc.headers)
        except Exception:  # pragma: no cover - defensive
            log.exception("Unhandled error processing %s %s", self.command, self.path)
            self.close_connection = True
            self._send(HTTPStatus.INTERNAL_SERVER_ERROR, {"error": "Internal server error"})

    do_GET = do_HEAD = do_POST = do_PUT = do_DELETE = do_PATCH = _dispatch

    def log_message(self, format: str, *args: Any) -> None:  # noqa: A002
        log.info("%s - %s", self.address_string(), format % args)


def make_server(host: str = "127.0.0.1", port: int = 8000,
                db_path: str = "books.db") -> ThreadingHTTPServer:
    """Create (but don't start) a server bound to ``host:port``.

    Use port 0 to pick a free port; the chosen one is in ``server.server_address``.
    The repository is available as ``server.repo``.
    """
    repo = BookRepository(db_path)
    handler = type("BoundBookRequestHandler", (BookRequestHandler,), {"repo": repo})
    server = BookHTTPServer((host, port), handler)
    server.repo = repo  # type: ignore[attr-defined]
    return server


def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(description="Book collection REST API")
    parser.add_argument("--host", default=os.environ.get("HOST", "127.0.0.1"))
    parser.add_argument("--port", type=int, default=int(os.environ.get("PORT", "8000")))
    parser.add_argument("--db", default=os.environ.get("BOOKS_DB", "books.db"),
                        help="SQLite database file (default: books.db; ':memory:' for ephemeral)")
    args = parser.parse_args(argv)

    logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(message)s")
    server = make_server(args.host, args.port, args.db)
    host, port = server.server_address[:2]
    log.info("Serving on http://%s:%s (db=%s)", host, port, args.db)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        log.info("Shutting down")
    finally:
        server.server_close()
        server.repo.close()  # type: ignore[attr-defined]


__all__ = ["make_server", "main", "BookRequestHandler"]

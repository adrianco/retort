"""WSGI application exposing the book collection as a JSON REST API."""

import json
import logging
import os
import re
import sqlite3
from http import HTTPStatus
from urllib.parse import parse_qs

from db import BookRepository
from validation import ValidationError, validate_book

MAX_BODY_BYTES = 1024 * 1024
MAX_ID = 2**63 - 1  # largest integer SQLite can hold
BOOK_PATH = re.compile(r"/books/([0-9]+)")

logger = logging.getLogger(__name__)


class HTTPError(Exception):
    def __init__(self, status, message, headers=()):
        super().__init__(message)
        self.status = status
        self.body = {"error": message}
        self.headers = list(headers)


def read_json(environ):
    """Parse the request body as JSON, or raise ``HTTPError``."""
    try:
        length = int(environ.get("CONTENT_LENGTH") or 0)
    except ValueError:
        length = -1
    if length < 0:
        raise HTTPError(HTTPStatus.BAD_REQUEST, "Invalid Content-Length header")
    if length > MAX_BODY_BYTES:
        raise HTTPError(
            HTTPStatus.REQUEST_ENTITY_TOO_LARGE, "Request body is too large"
        )
    raw = environ["wsgi.input"].read(length)
    try:
        return json.loads(raw.decode("utf-8"))
    except (ValueError, RecursionError):
        raise HTTPError(
            HTTPStatus.BAD_REQUEST, "Request body must be valid JSON"
        ) from None


def require_method(method, allowed):
    if method not in allowed:
        raise HTTPError(
            HTTPStatus.METHOD_NOT_ALLOWED,
            "Method not allowed",
            headers=[("Allow", ", ".join(allowed))],
        )


class BookAPI:
    """WSGI callable. Handlers return ``(status, body, extra_headers)``."""

    def __init__(self, repository):
        self.books = repository

    def __call__(self, environ, start_response):
        try:
            status, body, headers = self.route(environ)
        except HTTPError as error:
            status, body, headers = error.status, error.body, error.headers
        except ValidationError as error:
            status = HTTPStatus.BAD_REQUEST
            body = {"error": str(error), "details": error.details}
            headers = []
        except Exception:
            logger.exception("Unhandled error while processing request")
            status = HTTPStatus.INTERNAL_SERVER_ERROR
            body, headers = {"error": "Internal server error"}, []

        payload = b""
        if body is not None:
            payload = json.dumps(body).encode("utf-8")
            headers = [
                *headers,
                ("Content-Type", "application/json"),
                ("Content-Length", str(len(payload))),
            ]
        start_response(f"{status.value} {status.phrase}", headers)
        return [payload]

    def route(self, environ):
        method = environ["REQUEST_METHOD"]
        path = environ.get("PATH_INFO", "")

        if path == "/health":
            require_method(method, ("GET",))
            return self.health()

        if path == "/books":
            require_method(method, ("GET", "POST"))
            if method == "POST":
                return self.create_book(environ)
            return self.list_books(environ)

        match = BOOK_PATH.fullmatch(path)
        if match:
            require_method(method, ("GET", "PUT", "DELETE"))
            book_id = int(match[1])
            if book_id > MAX_ID:
                raise self.book_not_found()
            if method == "PUT":
                return self.update_book(environ, book_id)
            if method == "DELETE":
                return self.delete_book(book_id)
            return self.get_book(book_id)

        raise HTTPError(HTTPStatus.NOT_FOUND, "Resource not found")

    @staticmethod
    def book_not_found():
        return HTTPError(HTTPStatus.NOT_FOUND, "Book not found")

    def health(self):
        try:
            self.books.ping()
        except sqlite3.Error:
            logger.exception("Health check failed")
            return HTTPStatus.SERVICE_UNAVAILABLE, {"status": "unavailable"}, []
        return HTTPStatus.OK, {"status": "ok"}, []

    def create_book(self, environ):
        book = self.books.create(validate_book(read_json(environ)))
        location = f"{environ.get('SCRIPT_NAME', '')}/books/{book['id']}"
        return HTTPStatus.CREATED, book, [("Location", location)]

    def list_books(self, environ):
        query = parse_qs(environ.get("QUERY_STRING", ""), keep_blank_values=True)
        author = query["author"][0].strip() if "author" in query else None
        return HTTPStatus.OK, self.books.list(author), []

    def get_book(self, book_id):
        book = self.books.get(book_id)
        if book is None:
            raise self.book_not_found()
        return HTTPStatus.OK, book, []

    def update_book(self, environ, book_id):
        # A missing book is a 404 even if the request body is also invalid.
        if self.books.get(book_id) is None:
            raise self.book_not_found()
        book = self.books.update(book_id, validate_book(read_json(environ)))
        if book is None:  # deleted by another request in the meantime
            raise self.book_not_found()
        return HTTPStatus.OK, book, []

    def delete_book(self, book_id):
        if not self.books.delete(book_id):
            raise self.book_not_found()
        return HTTPStatus.NO_CONTENT, None, []


def create_app(db_path=None):
    """Build the application, using ``$BOOKS_DB`` or ``books.db`` by default."""
    if db_path is None:
        db_path = os.environ.get("BOOKS_DB", "books.db")
    return BookAPI(BookRepository(db_path))

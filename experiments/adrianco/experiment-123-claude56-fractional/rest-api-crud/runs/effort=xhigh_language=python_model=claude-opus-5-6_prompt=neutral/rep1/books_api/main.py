"""HTTP layer: the FastAPI application and its routes."""

import os
import sqlite3
from collections.abc import AsyncIterator
from contextlib import asynccontextmanager
from pathlib import Path as FilePath
from typing import Annotated

from fastapi import FastAPI, HTTPException, Path, Request, Response, status
from fastapi.exceptions import RequestValidationError
from fastapi.responses import JSONResponse

from .repository import BookRepository
from .schemas import Book, BookIn

# SQLite integers are 64-bit; a larger id would overflow in the driver.
BookId = Annotated[int, Path(ge=1, le=2**63 - 1)]


def create_app(db_path: str | FilePath | None = None) -> FastAPI:
    """Build the app. ``db_path`` defaults to $BOOKS_DB, then ``books.db``."""
    repo = BookRepository(db_path or os.environ.get("BOOKS_DB", "books.db"))

    @asynccontextmanager
    async def lifespan(_: FastAPI) -> AsyncIterator[None]:
        repo.init_schema()
        yield

    app = FastAPI(title="Book Collection API", version="1.0.0", lifespan=lifespan)

    @app.exception_handler(RequestValidationError)
    async def validation_error(_: Request, exc: RequestValidationError) -> JSONResponse:
        # FastAPI's default handler echoes the rejected input, which crashes on
        # values that JSON cannot encode (NaN, lone surrogates).
        errors = [{k: e[k] for k in ("loc", "msg", "type")} for e in exc.errors()]
        return JSONResponse(
            {"detail": errors}, status_code=status.HTTP_422_UNPROCESSABLE_CONTENT
        )

    def found(book: Book | None) -> Book:
        if book is None:
            raise HTTPException(status.HTTP_404_NOT_FOUND, "Book not found")
        return book

    @app.get("/health")
    def health(response: Response) -> dict[str, str]:
        try:
            repo.ping()
        except sqlite3.Error:
            response.status_code = status.HTTP_503_SERVICE_UNAVAILABLE
            return {"status": "unavailable"}
        return {"status": "ok"}

    @app.post("/books", status_code=status.HTTP_201_CREATED)
    def create_book(data: BookIn, response: Response) -> Book:
        book = repo.create(data)
        response.headers["Location"] = f"/books/{book.id}"
        return book

    @app.get("/books")
    def list_books(author: str | None = None) -> list[Book]:
        return repo.find(author)

    @app.get("/books/{book_id}")
    def get_book(book_id: BookId) -> Book:
        return found(repo.get(book_id))

    @app.put("/books/{book_id}")
    def update_book(book_id: BookId, data: BookIn) -> Book:
        return found(repo.update(book_id, data))

    @app.delete("/books/{book_id}", status_code=status.HTTP_204_NO_CONTENT)
    def delete_book(book_id: BookId) -> None:
        if not repo.delete(book_id):
            raise HTTPException(status.HTTP_404_NOT_FOUND, "Book not found")

    return app


app = create_app()

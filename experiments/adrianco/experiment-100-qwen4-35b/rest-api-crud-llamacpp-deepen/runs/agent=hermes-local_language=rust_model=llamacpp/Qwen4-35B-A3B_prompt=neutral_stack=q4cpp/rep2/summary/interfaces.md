# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | 200 `{"status":"ok"}` | `handlers.rs:health` |
| POST | /books | 201 `Book` \| 400 | `handlers.rs:create_book` |
| GET | /books?author= | 200 `[Book]` | `handlers.rs:list_books` |
| GET | /books/{id} | 200 `Book` \| 400 \| 404 | `handlers.rs:get_book` |
| PUT | /books/{id} | 200 `Book` \| 400 \| 404 | `handlers.rs:update_book` |
| DELETE | /books/{id} | 204 \| 400 \| 404 | `handlers.rs:delete_book` |

Errors are `{"error": "<message>"}` (`error.rs:IntoResponse for AppError`).

## CLI commands

(none) — configuration via env vars `BOOKS_DB` (default `books.db`) and `BIND_ADDR` (default `0.0.0.0:8080`).

## Library API

`book_api::app(AppState) -> Router`, `book_api::AppState { db }`, `book_api::store::{init, create, list, get, update, delete}`, `book_api::models::{Book, BookInput, ValidatedBookInput}`, `book_api::error::AppError`.

## Data schema

`books` table: id (INTEGER PK AUTOINCREMENT), title (TEXT NOT NULL), author (TEXT NOT NULL), year (INTEGER, nullable), isbn (TEXT, nullable).

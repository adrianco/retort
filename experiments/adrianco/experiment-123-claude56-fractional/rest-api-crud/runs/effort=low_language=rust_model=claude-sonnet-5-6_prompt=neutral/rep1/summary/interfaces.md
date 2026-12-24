# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | 200 `{"status":"ok"}` (queries DB) | `lib.rs:health` |
| POST | /books | 201 `Book` + `Location` header | `lib.rs:create_book` |
| GET | /books | 200 `[Book]`, `?author=` exact match (NOCASE) | `lib.rs:list_books` |
| GET | /books/{id} | 200 `Book` \| 404 | `lib.rs:get_book` |
| PUT | /books/{id} | 200 `Book` \| 404 (full replace) | `lib.rs:update_book` |
| DELETE | /books/{id} | 204 \| 404 | `lib.rs:delete_book` |

Fallbacks: unknown route → 404 JSON; unsupported method → 405 JSON. Parse rejections (bad JSON, non-integer id, wrong field type, missing content-type) map to 400/415/422 JSON via `ApiError::Rejected`.

## Data schema

`books` table (SQLite): `id` INTEGER PK AUTOINCREMENT, `title` TEXT NOT NULL, `author` TEXT NOT NULL, `year` INTEGER NULL, `isbn` TEXT NULL.

## Library API

`books_api::app(Connection) -> rusqlite::Result<Router>` — builds the schema and router from an open connection (used by both `main.rs` and the test harness with an in-memory DB).

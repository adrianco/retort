# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `lib.rs:health` |
| GET | /books | `200 [Book]` (optional `?author=` filter) | `lib.rs:list_books` |
| POST | /books | `201 Book` + `Location` header \| `400` \| `409` | `lib.rs:create_book` |
| GET | /books/{id} | `200 Book` \| `400` \| `404` | `lib.rs:get_book` |
| PUT | /books/{id} | `200 Book` \| `400` \| `404` | `lib.rs:update_book` |
| DELETE | /books/{id} | `204` \| `404` | `lib.rs:delete_book` |

## Data schema

`books` table (SQLite): `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT UNIQUE, nullable).

## Library API

`book_api::app(store: Store) -> Router` builds the router; `book_api::db::Store` is the persistence handle (`open`, `open_in_memory`, CRUD methods). `book::validate` / `book::normalize_isbn` are reusable validators.

## Error → status mapping

`AppError::BadRequest` → 400, `Validation` → 400 (with `details[]`), `NotFound` → 404, `Conflict` → 409 (duplicate ISBN), `Internal` → 500. All bodies are JSON `{"error": ...}`.

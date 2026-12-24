# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status, database}` \| `503` | `lib.rs:health` |
| GET | /books | `200 [Book]` (optional `?author=` filter) | `lib.rs:list_books` |
| POST | /books | `201 Book` \| `400` \| `422` | `lib.rs:create_book` |
| GET | /books/{id} | `200 Book` \| `400` \| `404` | `lib.rs:get_book` |
| PUT | /books/{id} | `200 Book` \| `400` \| `422` \| `404` | `lib.rs:update_book` |
| DELETE | /books/{id} | `204` \| `400` \| `404` | `lib.rs:delete_book` |
| (fallback) | * | `404 {error}` | inline closure |

## Library API

Exported from `book_api`: `app(db: Db) -> Router`, `Db` (`open`, `in_memory`, `create`, `list`, `get`, `update`, `delete`), `Book`, `BookInput` (+ `validate`), `ValidBook`, `ApiError`, `ListParams`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable). Index `idx_books_author` on `author`.

## CLI commands

(none)

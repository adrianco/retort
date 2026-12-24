# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` or `503` | `lib.rs:health` |
| GET | /books | `200 [Book]` (optional `?author=` filter) | `lib.rs:list_books` |
| POST | /books | `201 Book` + `Location` header, or `400` | `lib.rs:create_book` |
| GET | /books/{id} | `200 Book` or `404` | `lib.rs:get_book` |
| PUT | /books/{id} | `200 Book`, `400`, or `404` | `lib.rs:update_book` |
| DELETE | /books/{id} | `204` or `404` | `lib.rs:delete_book` |

Unmatched paths return `404`, unmatched methods `405`, all as `{"error": "..."}` JSON.

## Library API

- `app(db: Db) -> Router` — builds the axum router.
- `Db::open(path)`, `Db::in_memory()`, plus async `create`/`list`/`get`/`update`/`delete`/`ping`.
- `BookInput::validate() -> Result<NewBook, String>` — trims and requires title + author.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).

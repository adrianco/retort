# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{status}` (200, or 503 if DB unusable) | `main.py:health` |
| POST | /books | `Book` (201, `Location` header) | `main.py:create_book` |
| GET | /books | `[Book]` (200, optional `?author=`) | `main.py:list_books` |
| GET | /books/{book_id} | `Book` \| 404 | `main.py:get_book` |
| PUT | /books/{book_id} | `Book` \| 404 | `main.py:update_book` |
| DELETE | /books/{book_id} | 204 \| 404 | `main.py:delete_book` |

Invalid input returns 422 with a `{detail: [{loc, msg, type}]}` body. `book_id`
is path-constrained to `1 <= id <= 2**63-1` (422 otherwise).

## Library API

- `books_api.main.create_app(db_path=None) -> FastAPI` — app factory; `db_path`
  defaults to `$BOOKS_DB`, then `books.db`.
- `books_api.repository.BookRepository` — `init_schema`, `ping`, `create`,
  `find`, `get`, `update`, `delete`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL),
`author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).

Pydantic `BookIn`: `title`/`author` required (trimmed, 1–500 chars), `year`
optional strict int 1–9999, `isbn` optional 1–32 chars.

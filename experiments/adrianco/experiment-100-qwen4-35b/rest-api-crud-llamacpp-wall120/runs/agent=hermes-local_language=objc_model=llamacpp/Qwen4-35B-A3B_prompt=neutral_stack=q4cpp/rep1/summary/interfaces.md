# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | 200 `{"status":"ok"}` | `BookAPI.m:handleMethod:` |
| GET | /books | 200 `[Book]` (optional `?author=` exact, case-insensitive filter) | `BookAPI.m:listBooksWithQuery:` |
| POST | /books | 201 `Book` + `Location: /books/{id}` (400 on validation failure) | `BookAPI.m:createBookFromBody:` |
| GET | /books/{id} | 200 `Book` \| 404 \| 400 (non-numeric id) | `BookAPI.m:bookWithIdentifier:` |
| PUT | /books/{id} | 200 `Book` \| 404 \| 400 | `BookAPI.m:updateBook:body:` |
| DELETE | /books/{id} | 204 \| 404 | `BookAPI.m:deleteBook:` |
| (other) | known path, wrong method | 405 + `Allow` header | `BookAPI.m:methodNotAllowedFor:` |
| (other) | unknown path | 404 | `BookAPI.m:handleMethod:` |

## CLI commands

`book-api-server [--port PORT] [--host HOST] [--db PATH]` (defaults: 8080, 127.0.0.1, books.db; `--help`/`-h` prints usage).

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).

JSON book object keys: `id`, `title`, `author`, and `year`/`isbn` only when set. Errors are `{"error": "<message>"}`.

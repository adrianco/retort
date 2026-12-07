# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `BookRouter.health` |
| GET | /books | `200 [Book]` (optional `?author=` exact, case-insensitive filter) | `BookRouter.booksCollection` |
| POST | /books | `201 Book` + `Location` header, `400` on invalid input | `BookRouter.booksCollection` |
| GET | /books/{id} | `200 Book` \| `404` | `BookRouter.bookItem` |
| PUT | /books/{id} | `200 Book` \| `404` \| `400` | `BookRouter.bookItem` |
| DELETE | /books/{id} | `204` \| `404` | `BookRouter.bookItem` |

Unknown routes → `404`; unsupported methods on a known route → `405` with an `Allow` header.

## Library API

- `BookStore` — `create`, `list(author:)`, `get(id:)`, `update`, `delete` over SQLite.
- `BookRouter.handle(_:) -> HTTPResponse` — pure request→response mapping (never throws).
- `HTTPServer(router:port:)` — `start()` / `stop()`, exposes `boundPort`.
- `HTTPRequestParser.parse(_:) -> HTTPParseOutcome`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).

## CLI commands

(none — single long-running server executable configured via `PORT` / `DB_PATH` env vars.)

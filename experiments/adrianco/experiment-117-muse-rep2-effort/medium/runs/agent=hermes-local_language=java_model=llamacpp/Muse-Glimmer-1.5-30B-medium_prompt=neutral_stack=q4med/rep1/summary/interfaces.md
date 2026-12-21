# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `BookApiServer:72` |
| POST | /books | `201 Book` / `400 {error}` | `BookApiServer.createBook:115` |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `BookApiServer.listBooks:128` |
| GET | /books/{id} | `200 Book` / `404 {error}` | `BookApiServer.getBook:133` |
| PUT | /books/{id} | `200 Book` / `400 {error}` / `404 {error}` | `BookApiServer.updateBook:142` |
| DELETE | /books/{id} | `204` / `404 {error}` | `BookApiServer.deleteBook:158` |

Wrong method on a known path returns `405`; unknown paths return `404`. A `Location` header is set on create.

## Data schema

`books` table (SQLite, `BookStore:42`): `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).

## Library API

`BookStore`: `create`, `list(authorFilter)`, `findById`, `update`, `delete`, `close` (all `synchronized`). `Book` record: `id, title, author, year, isbn` plus `withId()`.

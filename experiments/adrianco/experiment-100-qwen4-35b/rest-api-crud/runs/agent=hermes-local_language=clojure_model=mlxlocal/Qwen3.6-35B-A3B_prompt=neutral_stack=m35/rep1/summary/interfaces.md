# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:"ok"}` | `core.clj:make-app` (health branch) |
| GET | /books | `200 [Book]` | `core.clj:make-app` → `db/all-books` |
| GET | /books?author= | `200 [Book]` filtered | `core.clj:make-app` → `db/all-books-by-author` |
| POST | /books | `201 Book` / `400 {error}` | `core.clj:make-app` → `db/add-book!` |
| GET | /books/{id} | `200 Book` / `404 {error}` | `core.clj:make-app` → `db/find-book-by-id` |
| PUT | /books/{id} | `200 Book` / `404 {error}` | `core.clj:make-app` → `db/update-book!` |
| DELETE | /books/{id} | `204` / `404 {error}` | `core.clj:make-app` → `db/delete-book!` |

All non-matching routes return `404 {error:"Not found"}`.

## Data schema

`books` table (SQLite): `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL),
`author` (TEXT NOT NULL), `year` (INTEGER), `isbn` (TEXT UNIQUE).

## Library API

`make-app` is a factory taking a `db-spec` and returning a Ring handler (DB injected
for testability). Request bodies are parsed as JSON; routes are dispatched by a `cond`
in a single handler rather than a routing library.

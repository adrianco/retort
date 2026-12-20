# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:ok}` | `api.hpp:route` (health branch) |
| GET | /books | `200 [Book]` (optional `?author=` exact filter) | `api.hpp:route` (list+get branch) |
| POST | /books | `201 Book` / `400` | `api.hpp:route` (create branch) |
| GET | /books/{id} | `200 Book` / `404` / `400` (bad id) | `api.hpp:route` (get-by-id) |
| PUT | /books/{id} | `200 Book` / `404` / `400` | `api.hpp:route` (update branch) |
| DELETE | /books/{id} | `200 {deleted:id}` / `404` | `api.hpp:route` (delete branch) |

Unknown paths → `404`; disallowed method on a known path → `405`; malformed query encoding → `400`; unexpected exceptions → `500`.

## Data schema

`books` table: `id` (INTEGER PRIMARY KEY AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).

## CLI

`books [port] [db-path]` — defaults `8080` and `books.db`. Prints the bound port on startup.
`api_tests <name>` — runs one named handler test.

## Library API

`(none)` — not published as a library; `api.hpp` is shared source between the server and the test binary.

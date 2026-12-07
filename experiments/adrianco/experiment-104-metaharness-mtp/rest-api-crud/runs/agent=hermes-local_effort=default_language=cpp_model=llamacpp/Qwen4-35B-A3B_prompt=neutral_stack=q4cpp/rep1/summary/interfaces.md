# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `api.cpp:Api::health` |
| POST | /books | `201 Book` + `Location: /books/{id}` (400 on validation) | `api.cpp:Api::createBook` |
| GET | /books | `200 [Book]` (optional `?author=` exact, case-insensitive) | `api.cpp:Api::listBooks` |
| GET | /books/:id | `200 Book \| 404 \| 400` | `api.cpp:Api::getBook` |
| PUT | /books/:id | `200 Book` (partial update; 404/400) | `api.cpp:Api::updateBook` |
| DELETE | /books/:id | `204` (empty body) \| `404` | `api.cpp:Api::deleteBook` |
| POST | /books/:id | `405` | `api.cpp:Api::methodNotAllowed` |
| PUT | /books | `405` | `api.cpp:Api::methodNotAllowed` |
| DELETE | /books | `405` | `api.cpp:Api::methodNotAllowed` |

Error bodies are `{"error": "<message>"}` with status 400/404/405/500. A server-level
error handler fills an empty body for any status >= 400 it did not already set.

## CLI

`book_server [--host HOST] [--port PORT] [--db PATH]` — defaults `127.0.0.1`, `8080`,
`books.db`; `--port 0` picks an ephemeral port; `--help`/`-h` prints usage.

## Library API (namespace `bookapi`)

- `Store(path)` — `create`, `get`, `list`, `listByAuthor`, `update`, `remove`, `path`.
  Thread-safe (single `std::mutex` over one `sqlite3` handle).
- `Api(Store&)` — the six handlers plus `methodNotAllowed`; takes httplib
  `Request`/`Response` directly so handlers are unit-testable without sockets.
- `BookServer(dbPath)` — `start(host, port)` returns bound port, `stop()`, `wait()`,
  `port()`, `store()`.
- Structs: `Book{id, title, author, optional<int> year, optional<string> isbn}`,
  `BookUpdate{has_*, ...}` (explicit flags + optionals, no `optional<optional>`),
  `StoreError : std::runtime_error`.

## Data schema

`books` table: `id` INTEGER PRIMARY KEY AUTOINCREMENT, `title` TEXT NOT NULL,
`author` TEXT NOT NULL, `year` INTEGER (nullable), `isbn` TEXT (nullable).
SQLite opened with `PRAGMA journal_mode=WAL` and `busy_timeout=5000`.

## JSON book representation

`{id, title, author, year, isbn}` — `year`/`isbn` serialized as explicit `null` when
unset. `year` accepts a JSON integer or numeric string; `isbn` accepts a string or a
number (numbers stored in printed form).

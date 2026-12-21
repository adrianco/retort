# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:ok}` | `server.cpp` health lambda |
| POST | /books | `201 Book` + `Location` / `400` | `server.cpp` POST /books |
| GET | /books | `200 [Book]` (optional `?author=`) | `server.cpp` GET /books |
| GET | /books/:id | `200 Book` / `404` | `server.cpp` GET /books/:id |
| PUT | /books/:id | `200 Book` / `400` / `404` | `server.cpp` PUT /books/:id |
| DELETE | /books/:id | `204` / `404` | `server.cpp` DELETE /books/:id |

Unregistered method/path combinations return `405` (method-not-allowed) or `404`.

## Library API

`bookapi::Store` — `create`, `list(author_filter)`, `get(id)`, `update(id, has_*, …)`, `remove(id)`; `create_server(Store&)` returns a configured `httplib::Server`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable). WAL journal mode, 5s busy timeout.

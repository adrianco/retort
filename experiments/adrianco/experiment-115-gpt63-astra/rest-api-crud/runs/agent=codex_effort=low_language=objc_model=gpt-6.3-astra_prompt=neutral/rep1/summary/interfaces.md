# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `main.m:route` (line 46) |
| POST | /books | `201 Book` / `400` | `main.m:route` (create branch, line 55/64) |
| GET | /books | `200 [Book]` (optional `?author=` filter) | `main.m:route` (line 68) |
| GET | /books/{id} | `200 Book` / `404` | `main.m:route` (line 74) |
| PUT | /books/{id} | `200 Book` / `400` / `404` | `main.m:route` (update branch, line 56/65) |
| DELETE | /books/{id} | `200 Book` / `404` | `main.m:route` (line 75) |

Unsupported method/path combinations return `405`; malformed or oversized requests return `400`/`413`; DB errors return `500`. All responses carry `Content-Type: application/json`.

## Data schema

`books` table: `id` (INTEGER PRIMARY KEY AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable). Created on startup via `CREATE TABLE IF NOT EXISTS` (`main.m:148`).

## CLI

`./books [port] [dbpath]` — TCP server on `127.0.0.1` (default port 8080, default db `books.sqlite3`). `./books --socket-stdin [dbpath]` — serves a single request on stdin (used by the test harness).

## Library API

(none)

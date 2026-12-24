# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status}` / `503` | `handlers.go:handleHealth` |
| POST | /books | `201 Book` + Location / `400` / `413` | `handlers.go:handleCreateBook` |
| GET | /books | `200 [Book]` (optional `?author=` filter) | `handlers.go:handleListBooks` |
| GET | /books/{id} | `200 Book` / `400` / `404` | `handlers.go:handleGetBook` |
| PUT | /books/{id} | `200 Book` / `400` / `404` | `handlers.go:handleUpdateBook` |
| DELETE | /books/{id} | `204` / `400` / `404` | `handlers.go:handleDeleteBook` |

Unmatched methods on `/books`, `/books/{id}`, `/health` return `405` with an `Allow`
header; all other paths return a JSON `404`.

## Data schema

`books` table (SQLite via `modernc.org/sqlite`, pure-Go driver):
id (INTEGER pk autoincrement), title (TEXT not null), author (TEXT not null),
year (INTEGER default 0), isbn (TEXT default ''), created_at (TEXT), updated_at (TEXT).
Index `idx_books_author` on `author COLLATE NOCASE`.

## Library API

- `OpenStore(path)` / `(*Store)` Create/Get/List/Update/Delete/Ping/Close
- `NewServer(store, logger).Handler()` — fully wired `http.Handler`
- `BookInput.Validate()` / `Normalize()` — validation layer

## CLI commands

(none — single long-running server binary; configured via `ADDR`/`PORT`/`DB_PATH` env vars.)

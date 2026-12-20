# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `main.go:handler` (inline) |
| POST | /books | `201 Book` / `400 {error}` / `500` | `main.go:handler` → `Store.Create` |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) / `500` | `main.go:handler` → `Store.List` |
| GET | /books/{id} | `200 Book` / `400` / `404 {error}` | `main.go:handler` → `Store.Get` |
| PUT | /books/{id} | `200 Book` / `400` / `404` | `main.go:handler` → `Store.Update` |
| DELETE | /books/{id} | `204` / `400` / `404` | `main.go:handler` → `Store.Delete` |

All error and success bodies are JSON; errors use `{"error": "..."}`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER DEFAULT 0), `isbn` (TEXT DEFAULT '').

## Library API (internal)

`Store` type over `*sql.DB`: `NewStore(path)`, `Create`, `List(author)`, `Get(id)`, `Update(id, in)`, `Delete(id)`, `Close`. Validation helpers `decodeBody` (requires non-blank title+author, `DisallowUnknownFields`) and `parseID`.

## CLI commands

(none) — single server binary configured via `PORT` and `DB_PATH` env vars.

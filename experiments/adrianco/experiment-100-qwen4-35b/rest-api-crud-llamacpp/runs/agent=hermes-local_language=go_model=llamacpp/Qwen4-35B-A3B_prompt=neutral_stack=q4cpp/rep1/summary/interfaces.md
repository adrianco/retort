# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `server.go:handleHealth` |
| POST | /books | `201 Book` (+ `Location` header) / `400` | `server.go:handleCreateBook` |
| GET | /books | `200 [Book]` (`?author=` substring filter) | `server.go:handleListBooks` |
| GET | /books/{id} | `200 Book` / `400` / `404` | `server.go:handleGetBook` |
| PUT | /books/{id} | `200 Book` / `400` / `404` | `server.go:handleUpdateBook` |
| DELETE | /books/{id} | `204` / `400` / `404` | `server.go:handleDeleteBook` |

Routes are registered with method-qualified patterns on `http.ServeMux`, so
unsupported methods return `405`. All bodies are JSON; errors have the shape
`{"error": "<message>"}`.

## Library API

- `OpenStore(path string) (*Store, error)` — opens/creates the SQLite DB and schema.
- `(*Store) Create/Get/List/Update/Delete` — CRUD over books.
- `NewServer(store *Store) http.Handler` — builds the routed handler.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL),
`author` (TEXT NOT NULL), `year` (INTEGER NOT NULL DEFAULT 0),
`isbn` (TEXT NOT NULL DEFAULT '').

# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{"status":"ok"}` (200) | `handlers.go:health` |
| GET | /books | `[Book]` (200), optional `?author=` substring filter | `handlers.go:listBooks` |
| POST | /books | `Book` (201) / `{"error"}` (400) | `handlers.go:createBook` |
| GET | /books/{id} | `Book` (200) / 404 / 400 | `handlers.go:getBook` |
| PUT | /books/{id} | `Book` (200) / 404 / 400 | `handlers.go:updateBook` |
| DELETE | /books/{id} | 204 / 404 / 400 | `handlers.go:deleteBook` |

Routing uses Go 1.22+ `net/http.ServeMux` method+path patterns (e.g. `"GET /books/{id}"`) with `r.PathValue("id")`.

## Data schema

`books` table (SQLite via `modernc.org/sqlite`, pure-Go, no CGO):
`id` (INTEGER pk autoincrement), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER nullable), `isbn` (TEXT NOT NULL DEFAULT '').

## Library API

- `NewStore(path) (*Store, error)` — open/create DB, ensure schema.
- `Store.Create/List/Get/Update/Delete` — CRUD; `List(author)` filters by case-insensitive `LIKE` with wildcard escaping.
- `NewHandler(*Store) http.Handler` — build the router.

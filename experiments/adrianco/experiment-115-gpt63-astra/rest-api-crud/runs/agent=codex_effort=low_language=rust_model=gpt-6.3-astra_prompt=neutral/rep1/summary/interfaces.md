# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{"status":"ok"}` (200) | `main.rs:app` (inline async closure) |
| GET | /books | `[Book]` (200), optional `?author=` exact-match filter | `main.rs:list` |
| POST | /books | `Book` (201) / 422 on invalid fields / 400 malformed JSON | `main.rs:create` |
| GET | /books/{id} | `Book` (200) / 404 | `main.rs:fetch` |
| PUT | /books/{id} | `Book` (200) / 404 / 422 | `main.rs:update` |
| DELETE | /books/{id} | `{"deleted":id}` (200) / 404 | `main.rs:delete` |

Fallbacks: unknown route → 404; unsupported method on a known path → 405. All error bodies are JSON `{"error": "..."}`.

## Data schema

`books` table: `id` (INTEGER PRIMARY KEY AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable). Created via `CREATE TABLE IF NOT EXISTS` in `app()`.

## Library API

`app(Connection) -> rusqlite::Result<Router>` — builds the router with migrated schema and shared state; used by both `main` and the tests.

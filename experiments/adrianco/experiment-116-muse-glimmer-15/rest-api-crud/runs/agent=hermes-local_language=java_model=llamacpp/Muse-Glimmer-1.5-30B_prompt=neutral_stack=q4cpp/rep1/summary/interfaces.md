# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"UP"}` | `HealthController:health` |
| POST | /books | `201 Book` / `400` | `BookController:create` |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `BookController:list` |
| GET | /books/{id} | `200 Book` / `404` | `BookController:getById` |
| PUT | /books/{id} | `200 Book` / `400` / `404` | `BookController:update` |
| DELETE | /books/{id} | `204` / `404` | `BookController:delete` |

Error bodies are JSON: `{"error": ...}` for not-found/malformed, `{"error":"Validation failed","fields":{...}}` for Bean Validation failures.

## Data schema

`books` table (SQLite): `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).

## Library API

`BookRepository` — `findAll`, `findByAuthorContaining(author)`, `findById(id)`, `insert(req)`, `update(id, req)`, `deleteById(id)`.

## CLI commands

(none)

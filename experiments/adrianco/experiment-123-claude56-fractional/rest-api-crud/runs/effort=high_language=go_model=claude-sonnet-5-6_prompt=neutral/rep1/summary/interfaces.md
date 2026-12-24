# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `{status} \| 503` | `handlers.go:health` |
| POST | /books | `Book` 201 \| 400/413 | `handlers.go:createBook` |
| GET | /books | `[Book]` 200 (optional `?author=`) | `handlers.go:listBooks` |
| GET | /books/{id} | `Book` 200 \| 400/404 | `handlers.go:getBook` |
| PUT | /books/{id} | `Book` 200 \| 400/404 | `handlers.go:updateBook` |
| DELETE | /books/{id} | 204 \| 400/404 | `handlers.go:deleteBook` |

Method-mismatched requests to known paths return `405` with an `Allow` header; unknown paths return `404`. All error bodies are JSON (`{"error": ..., "fields": ...}`).

## Data schema

`books` table (SQLite): `id` (INTEGER pk autoincrement), `title` (TEXT not null), `author` (TEXT not null), `year` (INTEGER default 0), `isbn` (TEXT default '').

## Library API

`Store` with `Create`, `List(author)`, `Get`, `Update`, `Delete`, `Ping`, `Close`; all context-aware.

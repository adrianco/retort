# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `BookRouter.m:handleHealthCheck` |
| POST | /books | `201 Book` / `400 {error}` | `BookRouter.m:handleCreateBook` |
| GET | /books | `200 [Book]` (optional `?author=` case-insensitive substring filter) | `BookRouter.m:handleListBooks` |
| GET | /books/{id} | `200 Book` / `404 {error}` | `BookRouter.m:handleGetBook` (via `/books/*` wildcard) |
| PUT | /books/{id} | `200 Book` / `400` / `404` | `BookRouter.m:handleUpdateBook` (via `/books/*` wildcard) |
| DELETE | /books/{id} | `204` (empty) / `404` | `BookRouter.m:handleDeleteBook` (via `/books/*` wildcard) |

Unmatched path → `404 {error}`; known path, wrong method → `405 {error}`; handler exception → `500 {error}`.

## CLI

`book-api [--port N] [--db PATH]` (env overrides `BOOK_API_PORT`, `BOOK_API_DB`; defaults port 8080, db `books.db`).

## Data schema

`books` table (SQLite): `id INTEGER PRIMARY KEY AUTOINCREMENT`, `title TEXT NOT NULL`, `author TEXT NOT NULL`, `year INTEGER`, `isbn TEXT`.

## Library API

`BookStore` exposes CRUD + filter methods returning `NSDictionary` book rows; validation errors surface as `NSError` with `BookStoreErrorCode` (`Validation`, `NotFound`, `Storage`).

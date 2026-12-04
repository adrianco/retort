# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:ok}` / `503 {status:unavailable}` | `app.clj:make-app` (GET "/health") |
| POST | /books | `201 Book` / `400 {error,details}` | `app.clj` (POST "/books") → `db/create-book!` |
| GET | /books | `200 [Book]` (optional `?author=` filter) | `app.clj` (GET "/books") → `db/list-books` |
| GET | /books/:id | `200 Book` / `404` / `400 (non-int id)` | `app.clj` (GET "/books/:id") → `db/find-book` |
| PUT | /books/:id | `200 Book` / `404` / `400` | `app.clj` (PUT "/books/:id") → `db/update-book!` |
| DELETE | /books/:id | `204` / `404` / `400 (non-int id)` | `app.clj` (DELETE "/books/:id") → `db/delete-book!` |
| ANY | * | `404 {error:"not found"}` | `app.clj` (ANY "*") |

## Data schema

`books` table (SQLite): `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL),
`author` (TEXT NOT NULL), `year` (INTEGER), `isbn` (TEXT). Defined in `db.clj:schema`.

## Library API

- `db/datasource`, `db/init!`, `db/ping`, `db/create-book!`, `db/find-book`,
  `db/list-books`, `db/update-book!`, `db/delete-book!`
- `app/make-app` (datasource → Ring handler)
- `validation/validate-book` (payload map → `{:ok book}` | `{:errors [..]}`)

## CLI commands

(none — `core/-main` only starts the HTTP server; `test-runner/-main` runs tests)

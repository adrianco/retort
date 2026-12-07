# Architecture Summary — rest-api-crud (Go / Gin / SQLite)

Single-package Go service (`package main`, 2 files, 636 LOC).

## Modules / files

| File | Role |
|------|------|
| `main.go` (335 LOC) | Entire service: data model, DB init, HTTP handlers, router, `main()` |
| `main_test.go` (301 LOC) | 9 integration tests over an in-memory SQLite DB via `httptest` |

## Interfaces (HTTP)

| Method | Path | Handler | Notes |
|--------|------|---------|-------|
| GET | `/health` | `healthHandler` | `{"status":"healthy"}` |
| GET | `/books` | `getAllBooks` | `?author=` → `WHERE author LIKE %?%` |
| POST | `/books` | `createBook` | binding `required,min=1` + `TrimSpace` guards |
| GET | `/books/:id` | `getBook` | 404 on `sql.ErrNoRows` |
| PUT | `/books/:id` | `updateBook` | dynamic partial update (pointer fields) |
| DELETE | `/books/:id` | `deleteBook` | existence check → 404 |

## Data flow

`main()` → `initDB()` (opens `./books.db`, `CREATE TABLE IF NOT EXISTS books`) → `migrateBookTable()` → Gin router with a `/books` group → `r.Run(":8080")`.

Persistence is file-backed SQLite (`github.com/mattn/go-sqlite3`) in production; tests swap the global `db` for an in-memory `:memory:` instance.

## Observations

- Create response is a hand-built `gin.H` (returns `id` as int64 plus echoed fields) rather than a `Book`; GET/PUT return the `Book` struct. Shape is slightly inconsistent but all JSON.
- `migrateBookTable` runs `PRAGMA table_info(books)` and scans only the first column into one string — effectively a no-op existence probe; harmless given `initDB` already created the table.

# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | / | `200` service index JSON | `api.go:handleRoot` |
| GET | /health | `200 {"status":"ok"}` | `api.go:handleHealth` |
| GET | /books | `200 [Book]` (optional `?author=`) | `api.go:handleList` |
| POST | /books | `201 Book` (+ `Location`) \| `400` | `api.go:handleCreate` |
| GET | /books/{id} | `200 Book` \| `400` \| `404` | `api.go:handleGet` |
| PUT | /books/{id} | `200 Book` \| `400` \| `404` | `api.go:handleUpdate` |
| DELETE | /books/{id} | `204` \| `404` | `api.go:handleDelete` |

Unmatched methods return `405` with an `Allow` header; unknown paths return `404` JSON.

## Library API (exported)

`Store`: `NewStore(dbPath) (*Store, error)`, `List(author) ([]Book, error)`, `Get(id) (Book, error)`, `Create(Book) (Book, error)`, `Update(id, Book) (Book, error)`, `Delete(id) (bool, error)`, `Close() error`. `Book{ID, Title, Author, Year, ISBN}`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL), `author` (TEXT NOT NULL), `year` (INTEGER DEFAULT 0), `isbn` (TEXT DEFAULT ''). Index `idx_books_author` on `author`.

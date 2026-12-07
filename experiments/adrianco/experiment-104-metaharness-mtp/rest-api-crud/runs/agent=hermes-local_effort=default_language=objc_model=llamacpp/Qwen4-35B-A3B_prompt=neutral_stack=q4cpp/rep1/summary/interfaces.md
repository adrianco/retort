# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:"ok"}` | `BookAPI.m:handle:` |
| POST | /books | `201 Book` + `Location` header; `400` on validation failure | `BookAPI.m:handleCreateBook:` |
| GET | /books | `200 {books:[...]}`, optional `?author=` filter | `BookAPI.m:handleBooksCollection:` |
| GET | /books/{id} | `200 Book` \| `404` \| `400` (non-integer id) | `BookAPI.m:handleBookItem:` |
| PUT | /books/{id} | `200 Book` \| `404` \| `400` | `BookAPI.m:handleUpdateBook:` |
| DELETE | /books/{id} | `204` \| `404` | `BookAPI.m:handleBookItem:` |

Unmatched routes return `404`; wrong method on a known path returns `405` with an `Allow` header. All non-204 responses are JSON with `Content-Type: application/json`; errors use `{"error": "..."}`.

## Library API (exported)

- `BookStore` — `createBook:error:`, `allBooks`, `booksFilteredByAuthor:`, `bookWithId:`, `updateBook:fields:error:`, `deleteBook:` (all lock-guarded; `:memory:` supported for tests)
- `BookAPI` — `initWithStore:`, `handle:` (`APIHandler` protocol)
- `HTTPServer` — `startListening`, `runAcceptLoop`, `start`, `stop` (ephemeral port via port 0)

## Data schema

`books` table (SQLite): `id` INTEGER PK AUTOINCREMENT, `title` TEXT NOT NULL, `author` TEXT NOT NULL, `year` INTEGER (nullable), `isbn` TEXT (nullable).

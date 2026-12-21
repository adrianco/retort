# Book API

A REST API for managing a book collection, built with **TypeScript**, **Express 5**, and **SQLite** via Node's built-in `node:sqlite` module (no native dependencies).

## Setup

Requires Node.js >= 22.5 (for `node:sqlite`).

```bash
npm install
```

## Run

```bash
npm run build   # compile TypeScript to dist/
npm start       # listen on http://localhost:3000
```

Configuration via environment variables:

- `PORT` — listen port (default `3000`)
- `DB_PATH` — SQLite file path (default `books.db`)

## Test

```bash
npm test        # builds, then runs the node:test integration suite in tests/
```

## API

All responses are JSON. Book shape:

```json
{ "id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441172719" }
```

`title` and `author` are required (non-empty strings) on creation. `year` (integer) and `isbn` (string) are optional and may be `null`.

| Method | Path | Description | Success |
|---|---|---|---|
| GET | `/health` | Health check — `{"status":"ok"}` | 200 |
| POST | `/books` | Create a book (`title`, `author`, optional `year`, `isbn`) | 201 |
| GET | `/books` | List all books; optional `?author=` filter (case-insensitive substring) | 200 |
| GET | `/books/{id}` | Get one book | 200 |
| PUT | `/books/{id}` | Update a book (fields present in the body are replaced) | 200 |
| DELETE | `/books/{id}` | Delete a book | 204 |

Errors: `400` for invalid input / malformed JSON, `404` for unknown book ids or routes.

## Examples

```bash
curl -X POST localhost:3000/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}'

curl 'localhost:3000/books?author=Herbert'
curl localhost:3000/books/1
curl -X PUT localhost:3000/books/1 -H 'Content-Type: application/json' \
  -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}'
curl -X DELETE localhost:3000/books/1
```

## Project layout

- `src/store.ts` — `SqliteBookStore` (SQLite persistence, prepared statements)
- `src/app.ts` — `createApp(store)` Express factory with validation and routing
- `src/server.ts` — entry point (reads `PORT` / `DB_PATH`)
- `tests/books.test.js` — integration tests (node:test + fetch, in-memory DB)

# Book Collection REST API

A REST API service for managing a book collection.

- **Language:** TypeScript (strict mode, ESM)
- **Framework:** Express 5
- **Database:** SQLite via Node's built-in `node:sqlite` module — no native
  compilation step, no extra database driver to install
- **Tests:** `node:test` + `fetch` (unit tests for the store, HTTP
  integration tests against a real server on an ephemeral port)

## Requirements coverage

| Requirement | Where |
| --- | --- |
| `POST /books` create (title, author, year, isbn) | `src/app.ts` |
| `GET /books` list with `?author=` filter | `src/app.ts`, `src/store.ts` |
| `GET /books/{id}` single book | `src/app.ts` |
| `PUT /books/{id}` update | `src/app.ts` |
| `DELETE /books/{id}` delete | `src/app.ts` |
| SQLite storage | `src/store.ts` (`node:sqlite`) |
| JSON responses + proper status codes | `src/app.ts` |
| Input validation (title, author required) | `src/validation.ts` |
| Health check `GET /health` | `src/app.ts` |

## Setup

Requires Node.js >= 22.5 (the built-in `node:sqlite` module; >= 24 recommended,
where it needs no feature flag).

```bash
npm install
npm run build
npm start
```

The server listens on `http://localhost:3000` by default and stores data in
`./books.db`.

### Environment variables

| Variable | Default | Description |
| --- | --- | --- |
| `PORT` | `3000` | HTTP port to listen on |
| `DB_PATH` | `books.db` | SQLite file path (`:memory:` for an ephemeral DB) |

## Tests

```bash
npm test
```

This compiles the TypeScript and runs all unit + integration tests with
Node's built-in test runner (`node --test`). The API tests boot the real
Express app against an isolated in-memory SQLite database, so they never
touch `books.db`.

## API reference

All responses are JSON. A book looks like:

```json
{ "id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441013593" }
```

`year` and `isbn` are optional and may be `null`.

### GET /health

`200` → `{ "status": "ok", "uptimeSeconds": 12 }`

### GET /books

Query parameters:

- `author` (optional) — case-insensitive substring match against the author.

`200` → array of books, ordered by id.

### POST /books

```json
{ "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441013593" }
```

- `title`, `author` — required, non-empty strings (trimmed).
- `year` — optional; integer (or all-digits string), `null` clears it.
- `isbn` — optional; non-empty string, `null` clears it. Must be unique
  across the collection when set.

`201` + `Location: /books/{id}` header and the created book.
`400` on validation failure, `409` when the ISBN already exists.

### GET /books/{id}

`200` with the book; `404` if it does not exist; `400` if the id is not a
positive integer.

### PUT /books/{id}

Merge-patch semantics: only the fields present in the body are changed;
everything else is preserved. `year`/`isbn` may be set to `null` to clear
them. Same validation rules as create (a present `title`/`author` must be a
non-empty string).

`200` with the updated book; `400` on validation failure; `404` if the book
does not exist; `409` on ISBN clash.

### DELETE /books/{id}

`204` on success (no body); `404` if the book does not exist.

### Error format

```json
{ "error": "not_found", "message": "Book 42 not found" }
```

Validation failures use:

```json
{ "error": "validation_failed", "details": ["title is required"] }
```

Unknown routes and unexpected errors also return JSON (never HTML).

## Example session

```bash
curl -s localhost:3000/health
curl -s -X POST localhost:3000/books \
  -H 'content-type: application/json' \
  -d '{"title":"Neuromancer","author":"William Gibson","year":1984,"isbn":"978-0441172719"}'
curl -s 'localhost:3000/books?author=gibson'
curl -s localhost:3000/books/1
curl -s -X PUT localhost:3000/books/1 \
  -H 'content-type: application/json' \
  -d '{"year":1988}'
curl -s -X DELETE localhost:3000/books/1 -i
```

## Project structure

```
src/
  types.ts      shared domain types (Book, BookInput, BookPatch)
  store.ts      BookStore interface + SqliteBookStore (node:sqlite)
  validation.ts request-body validation (required title/author, year, isbn)
  app.ts        createApp(store) — Express app factory with all routes
  server.ts     entry point: wires store + app, graceful shutdown
test/
  store.test.ts unit tests for the SQLite store (incl. persistence)
  api.test.ts   HTTP integration tests over real fetch requests
```

## Design notes

- `createApp(store)` takes the store by dependency injection, so the HTTP
  layer is testable against isolated `:memory:` databases while the server
  uses a file-backed one.
- SQLite is accessed through `node:sqlite` (built into Node), which avoids
  native-module build problems entirely.
- The `isbn` column carries a `UNIQUE` constraint enforced by the database;
  violations surface as `409 duplicate_isbn`.
- All error paths (validation, 404, malformed JSON, unexpected errors)
  return JSON with meaningful status codes.

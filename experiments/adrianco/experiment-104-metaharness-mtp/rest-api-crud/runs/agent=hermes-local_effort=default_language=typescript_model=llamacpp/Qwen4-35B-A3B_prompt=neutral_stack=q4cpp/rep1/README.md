# Book Collection API

A REST API service for managing a book collection.

- **Language:** TypeScript (compiled with `tsc`, strict mode)
- **Framework:** Express 5
- **Storage:** SQLite via Node's built-in [`node:sqlite`](https://nodejs.org/api/sqlite.html)
  (`DatabaseSync`) — zero native dependencies, nothing to compile
- **Tests:** built-in `node:test` runner (unit + HTTP integration tests)

## Requirements

- Node.js >= 22.5 (the `node:sqlite` module became flag-free in 22.5;
  developed and tested on Node 26)

## Setup

```bash
npm install
npm run build        # compiles src/ and tests/ into dist/
```

## Run

```bash
npm start            # listens on http://localhost:3000, data in ./books.db
```

Configuration via environment variables:

| Variable  | Default      | Description                          |
|-----------|--------------|--------------------------------------|
| `PORT`    | `3000`       | HTTP port to listen on               |
| `DB_PATH` | `books.db`   | SQLite database file path            |

Example:

```bash
PORT=8080 DB_PATH=/tmp/my-books.db npm start
```

The server shuts down gracefully on `SIGINT`/`SIGTERM`.

## Test

```bash
npm test             # builds, then runs all unit + integration tests
```

Tests run against isolated in-memory (and one temporary file) SQLite
databases, so they never touch `books.db`. There is also a live smoke
script that starts the real server and exercises every endpoint with
`curl`:

```bash
bash smoke-test.sh
```

## API

All responses are JSON. Errors are always `{"error": "<message>"}` with an
appropriate HTTP status code.

| Method | Path         | Description                              | Success | Errors        |
|--------|--------------|------------------------------------------|---------|---------------|
| GET    | `/health`    | Health check                             | 200     | —             |
| POST   | `/books`     | Create a book                            | 201     | 400           |
| GET    | `/books`     | List all books (`?author=` filter)       | 200     | 400           |
| GET    | `/books/:id` | Get one book                             | 200     | 400, 404      |
| PUT    | `/books/:id` | Update a book (full replacement)         | 200     | 400, 404      |
| DELETE | `/books/:id` | Delete a book                            | 204     | 400, 404      |

### Book object

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441172719"
}
```

`year` and `isbn` are `null` when not provided.

### Validation rules

- `title` — **required**, non-empty string
- `author` — **required**, non-empty string
- `year` — optional; must be an integer when present (`null` clears it)
- `isbn` — optional; must be a string when present (`null` clears it)
- Request body must be a JSON object; malformed JSON returns 400
- `PUT /books/:id` replaces the whole record, so `title`/`author` are
  required there too
- `:id` must be a positive integer (400 otherwise, 404 if unknown)

JSON bodies are accepted regardless of the exact `Content-Type` header, so
simple clients (e.g. `curl -d '...'` without headers) work out of the box.

### `GET /books?author=` filter

Case-insensitive substring match on the author name, with LIKE wildcards
(`%`, `_`) in the filter value escaped so they are treated literally.

### Examples

```bash
# Health check
curl http://localhost:3000/health
# {"status":"ok"}

# Create (201, with Location: /books/1)
curl -X POST http://localhost:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}'

# List all / filter by author
curl http://localhost:3000/books
curl 'http://localhost:3000/books?author=herbert'

# Get one
curl http://localhost:3000/books/1

# Update
curl -X PUT http://localhost:3000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'

# Delete (204, empty body)
curl -X DELETE http://localhost:3000/books/1

# Validation error (400)
curl -X POST http://localhost:3000/books \
  -H 'Content-Type: application/json' -d '{"author":"Nobody"}'
# {"error":"title is required"}
```

## Project structure

```
src/
  types.ts       Book / BookInput interfaces
  store.ts       BookStore — SQLite data access (node:sqlite, DI-friendly)
  validation.ts  Input validation + id parsing
  app.ts         createApp(store) — Express app factory (routes, errors, CORS)
  server.ts      Entry point: wires store + app, listens, graceful shutdown
tests/
  store.test.ts  Unit tests for the SQLite store layer
  api.test.ts    HTTP integration tests (real server, fetch client)
smoke-test.sh    Live end-to-end check with curl
```

The store is injected into the Express app (`createApp(store)`), which is
what lets the integration tests run each suite against a fresh in-memory
database on an ephemeral port.

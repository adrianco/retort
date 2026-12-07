# Book Collection REST API

A REST API service for managing a book collection, built with **TypeScript**,
**Express 5**, and Node's built-in **`node:sqlite`** (synchronous SQLite —
no native modules, no external database server).

## Requirements

- Node.js ≥ 22.13 (built-in `node:sqlite` without a flag; developed and
  tested on Node 26)
- npm

## Setup

```bash
npm install
npm run build   # compiles TypeScript to dist/
```

## Run

```bash
npm start
# Book API listening on http://localhost:3000 (database: books.db)
```

Configuration via environment variables:

| Variable  | Default      | Description                          |
|-----------|--------------|--------------------------------------|
| `PORT`    | `3000`       | Port to listen on                    |
| `DB_PATH` | `books.db`   | SQLite file path (`:memory:` works too) |

Example: `PORT=8080 DB_PATH=./data/books.db npm start`

For development without a build step (Node ≥ 23.6 runs TypeScript directly):

```bash
npm run dev
```

## Test

```bash
npm test
```

This compiles the project and runs the integration test suite
(`node:test` + real HTTP `fetch` requests). Every test spins up the app
against a **fresh in-memory SQLite database** on an ephemeral port, so tests
are fully isolated.

## API

All responses are JSON. Error bodies are either `{ "error": "..." }` or
`{ "errors": ["...", "..."] }` for validation failures.

| Method | Path         | Description                                             | Success |
|--------|--------------|---------------------------------------------------------|---------|
| GET    | `/health`    | Health check — `{ "status": "ok" }`                      | 200     |
| POST   | `/books`     | Create a book                                           | 201     |
| GET    | `/books`     | List all books; optional `?author=` filter               | 200     |
| GET    | `/books/:id` | Get a single book                                       | 200     |
| PUT    | `/books/:id` | Replace a book (full update)                            | 200     |
| DELETE | `/books/:id` | Delete a book                                           | 204     |

Unknown ids return `404`; malformed ids (not a positive integer) return
`400`; unmatched routes return a JSON `404`.

### Book object

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441013593"
}
```

### Validation rules

- `title` — **required**, non-empty string (POST and PUT)
- `author` — **required**, non-empty string (POST and PUT)
- `year` — optional; must be an integer number when present; `null` or
  omission clears it
- `isbn` — optional; non-empty string when present; `null` or omission
  clears it
- `PUT /books/:id` is a full replacement: send the complete representation.
  Omitted optional fields (`year`, `isbn`) are cleared.

### Examples

```bash
# Health check
curl http://localhost:3000/health

# Create
curl -X POST http://localhost:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'

# List all / filter by author (case-insensitive substring match)
curl http://localhost:3000/books
curl 'http://localhost:3000/books?author=herbert'

# Get one
curl http://localhost:3000/books/1

# Update (full replacement)
curl -X PUT http://localhost:3000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'

# Delete
curl -X DELETE http://localhost:3000/books/1
```

## Project structure

```
src/
  store.ts    BookStore — SQLite persistence (node:sqlite, sync API)
  app.ts      createApp(store) — Express app factory + validation + routing
  server.ts   Entry point: wires store + app, listens, graceful shutdown
test/
  books.test.ts  Integration tests (node:test + fetch, in-memory DB per test)
```

## Design notes

- **Dependency injection**: `createApp(store)` takes the store as a parameter,
  so tests use `:memory:` databases while the server uses a file.
- **Zero native dependencies**: `node:sqlite` ships with Node, avoiding
  native-module build problems (e.g. `better-sqlite3` prebuilds).
- **Author filter semantics**: `?author=` matches a case-insensitive
  substring of the author name; `%`/`_`/`\` in the filter value are escaped
  so they are treated literally.
- **Synchronous storage**: `DatabaseSync` keeps the request handlers simple;
  Express 5's error propagation handles unexpected failures as JSON 500s.
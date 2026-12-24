# Book Collection API

A REST API for managing a book collection, written in **TypeScript** with **Express 5** and
**SQLite** (via Node's built-in [`node:sqlite`](https://nodejs.org/api/sqlite.html) module, so
there are no native add-ons to compile).

## Requirements

- Node.js **22.13+** (tested on Node 26). `node:sqlite` is built in.
- npm

## Setup & run

```bash
npm install
npm run build      # compile TypeScript to dist/
npm start          # start the server on http://localhost:3000
```

Configuration via environment variables:

| Variable  | Default    | Description                                             |
|-----------|------------|---------------------------------------------------------|
| `PORT`    | `3000`     | HTTP port                                               |
| `DB_PATH` | `books.db` | SQLite database file (use `:memory:` for an in-memory DB) |

## Tests

```bash
npm test
```

Runs 32 tests with [Vitest](https://vitest.dev) and [Supertest](https://github.com/ladjs/supertest):
unit tests for validation, plus integration tests that hit every endpoint against an in-memory
SQLite database, and one test that checks data persists in a SQLite file.

## API

All responses are JSON (except `204 No Content`). Errors look like
`{ "error": "message" }`, and validation errors also include a `details` object keyed by field.

### Book shape

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "9780441172719",
  "createdAt": "2026-01-01T12:00:00.000Z",
  "updatedAt": "2026-01-01T12:00:00.000Z"
}
```

### Validation rules

| Field    | Rules                                                                              |
|----------|------------------------------------------------------------------------------------|
| `title`  | **required**, non-empty string (trimmed), max 500 chars                            |
| `author` | **required**, non-empty string (trimmed), max 300 chars                            |
| `year`   | optional integer or `null`, no later than next year                                |
| `isbn`   | optional ISBN-10 or ISBN-13 or `null`. Hyphens and spaces are stripped before saving. Must be unique. |

### Endpoints

| Method | Path          | Description                                   | Success | Errors          |
|--------|---------------|-----------------------------------------------|---------|-----------------|
| GET    | `/health`     | Health check (includes a database ping)       | 200     | 503             |
| POST   | `/books`      | Create a book                                 | 201 (+ `Location` header) | 400, 409 |
| GET    | `/books`      | List books; `?author=` filters by author (case-insensitive substring match) | 200 | 400 |
| GET    | `/books/{id}` | Get one book                                  | 200     | 400, 404        |
| PUT    | `/books/{id}` | Replace a book (same body and rules as POST)  | 200     | 400, 404, 409   |
| DELETE | `/books/{id}` | Delete a book                                 | 204     | 400, 404        |

Status codes: `400` means invalid input, malformed JSON or a non-numeric id; `404` means not
found; `409` means the ISBN is already used by another book.

### Examples

```bash
curl -X POST localhost:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0-441-17271-9"}'

curl 'localhost:3000/books?author=herbert'
curl localhost:3000/books/1

curl -X PUT localhost:3000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1966}'

curl -X DELETE localhost:3000/books/1
curl localhost:3000/health
```

## Project layout

```
src/
  app.ts         Express app factory: routes and error handling
  db.ts          BookRepository: SQLite schema and queries
  validation.ts  Request body / id validation
  types.ts       Shared types
  server.ts      Entry point: reads env, opens DB, starts HTTP server
tests/
  api.test.ts         Integration tests for every endpoint
  validation.test.ts  Unit tests for validation
```

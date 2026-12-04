# Book Collection API

A REST API for managing a book collection. Built with TypeScript, Node's built-in
`http` module, and embedded SQLite via `node:sqlite`. It has no runtime dependencies.

## Requirements

- Node.js 22.13 or newer (Node 26 is what this was verified on). `node:sqlite` is built in.
- npm

## Setup

```bash
npm install
```

## Build and run

```bash
npm run build
npm start              # listens on http://localhost:3000
```

Environment variables:

| Variable  | Default           | Purpose                              |
|-----------|-------------------|--------------------------------------|
| `PORT`    | `3000`            | HTTP port                            |
| `DB_PATH` | `data/books.db`   | SQLite file path (`:memory:` for none) |

## Test

```bash
npm test
```

This compiles the sources and tests, then runs the Node test runner. The suite has 10
tests: integration tests against a live HTTP server on an in-memory database, plus
validation unit tests.

## API

All responses are JSON. Errors have the shape `{ "error": "...", "details": [...] }`,
where `details` appears only for validation failures.

| Method | Path          | Description                                  | Success |
|--------|---------------|----------------------------------------------|---------|
| POST   | `/books`      | Create a book                                | 201     |
| GET    | `/books`      | List all books; `?author=` filters (case-insensitive exact match) | 200 |
| GET    | `/books/{id}` | Get one book                                 | 200     |
| PUT    | `/books/{id}` | Replace a book's fields                      | 200     |
| DELETE | `/books/{id}` | Delete a book                                | 204     |
| GET    | `/health`     | Health check (503 if the database is unreachable) | 200 |

### Book fields

| Field    | Type    | Required | Notes                              |
|----------|---------|----------|------------------------------------|
| `title`  | string  | yes      | non-empty after trimming           |
| `author` | string  | yes      | non-empty after trimming           |
| `year`   | integer | no       | 0–9999; `null` or omitted if unknown |
| `isbn`   | string  | no       | `null` or omitted if unknown       |

`PUT` takes the full book representation. Omitted optional fields are set to `null`.
It does not merge with the existing record.

### Status codes

- `400` invalid JSON, invalid id, or failed validation
- `404` book not found, or unknown route
- `405` wrong method for an existing path (the `Allow` header lists valid methods)
- `413` request body over 1 MB
- `500` unexpected server error

## Examples

```bash
curl -i -X POST localhost:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'

curl 'localhost:3000/books?author=Frank%20Herbert'
curl localhost:3000/books/1
curl -X PUT localhost:3000/books/1 -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl -X DELETE localhost:3000/books/1
curl localhost:3000/health
```

## Project layout

```
src/
  index.ts        entry point (reads PORT / DB_PATH, handles shutdown)
  server.ts       creates the HTTP server
  app.ts          routing and request handling
  db.ts           SQLite repository
  validation.ts   input validation and id parsing
tests/
  api.test.ts     integration and unit tests
```

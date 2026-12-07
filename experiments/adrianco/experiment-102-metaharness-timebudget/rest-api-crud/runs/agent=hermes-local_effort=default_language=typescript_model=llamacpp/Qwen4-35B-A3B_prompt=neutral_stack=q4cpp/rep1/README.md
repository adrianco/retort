# Book API

A REST API service for managing a book collection.

- **Language:** TypeScript
- **Framework:** Express 5
- **Database:** SQLite via Node's built-in [`node:sqlite`](https://nodejs.org/api/sqlite.html) module (no native dependencies, no ORM)
- **Tests:** Node's built-in test runner (`node:test`) with real HTTP integration tests

## Requirements

- Node.js **>= 23.6** (uses native TypeScript type stripping and the built-in `node:sqlite` module; developed on Node 26)
- No database server needed — SQLite is embedded

## Setup

```sh
npm install
```

## Run

Run directly from TypeScript (development):

```sh
npm run dev
```

Or compile and run the production build:

```sh
npm run build   # emits dist/
npm start
```

The server listens on `http://localhost:3000` by default. Configuration via environment variables:

| Variable   | Default     | Description                          |
|------------|-------------|--------------------------------------|
| `PORT`     | `3000`      | HTTP port to listen on               |
| `BOOKS_DB` | `books.db`  | SQLite file path (`:memory:` for ephemeral storage) |

Example:

```sh
PORT=8080 BOOKS_DB=./data.db npm start
```

## Test

```sh
npm test
```

Runs 24 tests: HTTP integration tests that boot the full Express app against an
in-memory SQLite database and exercise every endpoint (including validation and
error paths), plus unit tests for the storage layer (persistence across reopen,
author filtering, LIKE-wildcard escaping).

## API

### `GET /health`

Health check. Returns `200`:

```json
{ "status": "ok" }
```

### `GET /books`

List all books, ordered by id. Optional query parameter `author` filters to
books whose author contains the value (case-insensitive substring match;
`%` and `_` in the value are treated literally).

```sh
curl "http://localhost:3000/books?author=tolkien"
```

Returns `200` with a JSON array of book objects.

### `GET /books/:id`

Get a single book. Returns `200` with the book, `400` if the id is not a
positive integer, or `404` if no such book exists.

### `POST /books`

Create a new book.

```sh
curl -X POST http://localhost:3000/books \
  -H 'content-type: application/json' \
  -d '{"title":"The Hobbit","author":"J.R.R. Tolkien","year":1937,"isbn":"978-0261103283"}'
```

Fields:

| Field  | Type    | Required | Notes                              |
|--------|---------|----------|------------------------------------|
| title  | string  | yes      | non-empty                          |
| author | string  | yes      | non-empty                          |
| year   | integer | no       | stored as `null` when omitted      |
| isbn   | string  | no       | stored as `null` when omitted      |

Returns `201` with the created book (including its generated `id`) and a
`Location: /books/:id` header. Returns `400` with per-field validation
details when `title`/`author` are missing or blank, `year` is not an integer,
`isbn` is not a non-empty string, or the body is not a JSON object / not valid
JSON.

### `PUT /books/:id`

Replace a book's mutable fields (full update — `title` and `author` are
required in the payload, same validation as `POST`; omitted optional fields
are reset to `null`).

Returns `200` with the updated book, `400` on validation failure, `404` if the
book does not exist.

### `DELETE /books/:id`

Delete a book. Returns `204` on success, `404` if the book does not exist.

### Book object

```json
{
  "id": 1,
  "title": "The Hobbit",
  "author": "J.R.R. Tolkien",
  "year": 1937,
  "isbn": "978-0261103283"
}
```

Unknown routes return `404` with `{ "error": "not found" }`; malformed JSON
bodies return `400` with `{ "error": "malformed JSON body" }`.

## Project layout

```
src/db.ts       BookStore: data access over node:sqlite (parameterized queries)
src/app.ts      createApp(store): Express app factory (routes + validation + errors)
src/server.ts   entrypoint: wiring, port/db config, graceful shutdown
test/books.test.ts  integration + unit tests
```

The app is built around dependency injection (`createApp(store)`) so tests run
the real HTTP stack against an isolated in-memory database.

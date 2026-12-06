# Book API

A REST API service for managing a book collection, built with **TypeScript**, **Express 5**, and **SQLite**.

Data is stored via Node's built-in [`node:sqlite`](https://nodejs.org/api/sqlite.html) module (`DatabaseSync`), so the project has **zero native dependencies** — no compilation step beyond `tsc`, and it works on any Node.js ≥ 22.5 (tested on Node 26).

## Requirements coverage

| Requirement | Implementation |
| --- | --- |
| `POST /books` — create a book (title, author, year, isbn) | `src/app.ts` → `BookStore.create` (SQLite `INSERT`) |
| `GET /books` — list all books, `?author=` filter | `BookStore.list` (case-insensitive substring match on author) |
| `GET /books/{id}` — get one book | `BookStore.get` |
| `PUT /books/{id}` — update a book | `BookStore.update` (partial updates supported) |
| `DELETE /books/{id}` — delete a book | `BookStore.remove` |
| SQLite storage | `src/db.ts` (`node:sqlite`, file-based DB at `books.db`) |
| JSON responses + proper status codes | 200 / 201 / 204 / 400 / 404 / 500, JSON everywhere (including 404s) |
| Input validation (title & author required) | `src/validation.ts` |
| Health check `GET /health` | returns `{"status":"ok"}` |
| ≥ 3 unit/integration tests | 15 tests in `tests/api.test.ts` (HTTP integration + store unit tests) |

## Setup

Prerequisites: Node.js **≥ 22.5** (for the built-in `node:sqlite` module).

```bash
npm install
npm run build   # compile TypeScript to dist/
npm start       # start the server (prestart hook rebuilds automatically)
```

The server listens on `http://localhost:3000` by default and stores data in `./books.db`.

Configuration via environment variables:

| Variable | Default | Meaning |
| --- | --- | --- |
| `PORT` | `3000` | HTTP port to listen on |
| `DB_PATH` | `books.db` | SQLite database file path |

Example: `PORT=8080 DB_PATH=/tmp/my-books.db npm start`

## Running the tests

```bash
npm test
```

This compiles the project and runs the `node:test` suite. The integration tests start the real Express app on an ephemeral port against a **temporary** SQLite database (your `books.db` is never touched) and exercise every endpoint over HTTP; the unit tests drive the `BookStore` data-access layer directly.

## API reference

All responses are JSON. Book shape:

```json
{ "id": 1, "title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441013593" }
```

`year` and `isbn` are `null` when not set.

### `GET /health`

Health check. `200` → `{"status":"ok"}`

### `POST /books`

Create a book. `title` and `author` are **required** (non-empty strings); `year` (integer) and `isbn` (string) are optional.

```bash
curl -s -X POST http://localhost:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'
```

- `201` → created book (with `Location: /books/{id}` header)
- `400` → `{"error":"title is required and must be a non-empty string; ..."}`

### `GET /books`

List all books (ordered by id). Optional filter: `?author=<text>` matches authors as a **case-insensitive substring**.

```bash
curl -s 'http://localhost:3000/books?author=herbert'
```

- `200` → array of books (empty array `[]` when nothing matches)

### `GET /books/{id}`

- `200` → the book
- `404` → `{"error":"book not found"}`
- `400` → id is not a positive integer

### `PUT /books/{id}`

Update a book. Any subset of `title`, `author`, `year`, `isbn` may be sent; omitted fields keep their current values. `year: null` / `isbn: null` clears the value. At least one field must be provided.

```bash
curl -s -X PUT http://localhost:3000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune (revised)","year":1966}'
```

- `200` → updated book
- `404` → book does not exist
- `400` → validation failure (e.g. empty title, non-integer year, no fields provided)

### `DELETE /books/{id}`

- `204` → deleted (no body)
- `404` → book does not exist (including a second delete of the same id)

### Error responses

All errors are JSON: `{"error":"<message>"}`. Malformed JSON request bodies get `400`; unmatched routes get a JSON `404`; unexpected failures are logged and returned as `500`.

## Validation rules

- `title`, `author`: required on create; must be non-empty strings (whitespace is trimmed and stored).
- `year`: optional; must be an integer (digit strings such as `"1965"` are accepted and coerced).
- `isbn`: optional; must be a non-empty string when provided.
- On update, the same rules apply to whichever fields are present; `year`/`isbn` may be explicitly set to `null` to clear them.

## Project structure

```
├── src/
│   ├── app.ts          # Express app factory: routes, status codes, error handling
│   ├── db.ts           # BookStore: SQLite data-access layer (node:sqlite)
│   ├── server.ts       # entry point: reads PORT/DB_PATH, starts the HTTP server
│   └── validation.ts   # request-body validation/normalisation
├── tests/
│   └── api.test.ts     # 15 integration + unit tests (node:test)
├── package.json
├── tsconfig.json
└── README.md
```

## Design notes

- **App factory + injected store**: `createApp(store)` takes a `BookStore`, so tests run against throwaway temp databases while `server.ts` wires up the real one.
- **Built-in SQLite**: using `node:sqlite` avoids native-addon/ABI problems entirely (e.g. across Node major versions) while still satisfying the "store data in SQLite" requirement.
- **Synchronous DB access**: `DatabaseSync` keeps the data layer simple and transactional-per-statement; Express handles concurrency via its event loop.
- **Parameterised SQL** everywhere (including the `LIKE` filter) — no string interpolation of user input.

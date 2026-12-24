# Book Collection API

REST API built with TypeScript, Express and SQLite (Node's built-in `node:sqlite`).

## Setup

Requires Node.js 24 or newer.

```sh
npm install
npm run build
npm start        # http://localhost:3000
npm test
```

Environment variables: `PORT` (default `3000`) and `DB_PATH` (default `books.db`).

## Endpoints

| Method | Path          | Success | Description                            |
|--------|---------------|---------|----------------------------------------|
| GET    | `/health`     | 200     | Health check                           |
| POST   | `/books`      | 201     | Create a book                          |
| GET    | `/books`      | 200     | List books; `?author=` (exact match)   |
| GET    | `/books/{id}` | 200     | Get one book                           |
| PUT    | `/books/{id}` | 200     | Replace a book                         |
| DELETE | `/books/{id}` | 204     | Delete a book (empty body)             |

A book has `title` and `author` (required, non-empty strings), `year` (optional integer)
and `isbn` (optional string; format and uniqueness are not checked). `PUT` replaces the
whole book, so omitted optional fields become `null`.

Invalid input returns 400, and an unknown ID returns 404.

```sh
curl -X POST http://localhost:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'

curl 'http://localhost:3000/books?author=Frank%20Herbert'
```

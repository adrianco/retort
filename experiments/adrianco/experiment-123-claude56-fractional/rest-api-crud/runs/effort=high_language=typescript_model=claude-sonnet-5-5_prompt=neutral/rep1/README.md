# Book Collection API

REST API for managing a book collection. TypeScript, Express, and SQLite via Node's built-in `node:sqlite` (no native dependencies; requires Node >= 22.5).

## Setup & run

```bash
npm install
npm run build
npm start            # http://localhost:3000
# or, without building:
npm run dev
```

Environment variables: `PORT` (default `3000`), `DB_PATH` (default `books.db`).

## Tests

```bash
npm test
```

## Endpoints

| Method | Path          | Description                                | Success |
|--------|---------------|--------------------------------------------|---------|
| GET    | `/health`     | Health check → `{"status":"ok"}`           | 200     |
| POST   | `/books`      | Create a book                              | 201     |
| GET    | `/books`      | List books; optional `?author=` filter (case-insensitive exact match) | 200 |
| GET    | `/books/{id}` | Get one book                               | 200     |
| PUT    | `/books/{id}` | Update a book (omitted fields keep their current value) | 200 |
| DELETE | `/books/{id}` | Delete a book                              | 204     |

Book fields: `title` (required string), `author` (required string), `year` (optional integer), `isbn` (optional string, 10–17 digits/hyphens/spaces).

Errors are JSON `{"error": "...", "details": [...]}`: `400` for validation failures, malformed JSON or non-numeric ids; `404` for unknown books.

## Example

```bash
curl -X POST localhost:3000/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}'
curl 'localhost:3000/books?author=Frank%20Herbert'
curl -X PUT localhost:3000/books/1 -H 'Content-Type: application/json' -d '{"year":1966}'
curl -X DELETE localhost:3000/books/1
```

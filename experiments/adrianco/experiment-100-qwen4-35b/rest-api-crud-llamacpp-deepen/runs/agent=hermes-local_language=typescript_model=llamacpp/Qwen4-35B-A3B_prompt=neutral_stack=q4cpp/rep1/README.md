# Book API

A REST API service for managing a book collection, built with TypeScript, Express, and SQLite (Node's built-in `node:sqlite` — no native compilation needed).

## Requirements

- Node.js >= 22.5 (uses the built-in `node:sqlite` module)
- npm

## Setup

```bash
npm install
```

## Run

Development (runs TypeScript directly via tsx):

```bash
npm run dev
```

Production (compile, then run):

```bash
npm run build
npm start
```

The API listens on `http://localhost:3000` by default. Set `PORT` to change it:

```bash
PORT=8080 npm start
```

Data is stored in `books.db` (SQLite) in the working directory.

## Test

```bash
npm test
```

Runs 16 integration tests (node:test) against a real HTTP server backed by a temporary SQLite database.

## API

| Method | Path         | Description                                   | Status codes        |
|--------|--------------|-----------------------------------------------|---------------------|
| GET    | /health      | Health check                                   | 200                 |
| GET    | /books       | List all books; optional `?author=` filter     | 200                 |
| GET    | /books/:id   | Get one book                                   | 200, 400, 404       |
| POST   | /books       | Create a book                                  | 201, 400            |
| PUT    | /books/:id   | Update a book (partial updates allowed)        | 200, 400, 404       |
| DELETE | /books/:id   | Delete a book                                  | 204, 400, 404       |

### Book schema

```json
{
  "id": 1,
  "title": "The Hobbit",
  "author": "J.R.R. Tolkien",
  "year": 1937,
  "isbn": "978-0547928227"
}
```

- `title` and `author` are **required** (non-empty strings) on create; on update they may be omitted but not blanked out.
- `year` (integer) and `isbn` (string) are optional; pass `null` on update to clear them.
- Unknown fields in the request body are rejected with 400.

### Examples

```bash
# Health check
curl http://localhost:3000/health

# Create
curl -X POST http://localhost:3000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Hobbit","author":"J.R.R. Tolkien","year":1937,"isbn":"978-0547928227"}'

# List, filtered by author (case-insensitive substring match)
curl 'http://localhost:3000/books?author=tolkien'

# Get one
curl http://localhost:3000/books/1

# Update (partial)
curl -X PUT http://localhost:3000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"year":1967}'

# Delete
curl -X DELETE http://localhost:3000/books/1
```

### Validation errors

```json
{ "errors": [ { "field": "title", "message": "title is required" } ] }
```

## Project layout

```
src/db.ts       SQLite data layer (node:sqlite)
src/app.ts      Express app + validation (exported for tests)
src/server.ts   Entry point (listens on PORT)
test/api.test.ts  Integration tests
```

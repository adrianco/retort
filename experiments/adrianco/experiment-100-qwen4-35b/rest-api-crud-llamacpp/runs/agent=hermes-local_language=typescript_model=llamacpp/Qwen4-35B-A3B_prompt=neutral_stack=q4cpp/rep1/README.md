# Book API

A REST API service for managing a book collection, built with TypeScript, Express, and SQLite (via `better-sqlite3`).

## Features

- Full CRUD for books: create, list, read, update, delete
- Filter books by author (`?author=`)
- Input validation (title and author are required)
- Health check endpoint
- SQLite embedded database storage
- JSON responses with appropriate HTTP status codes
- Integration test suite (Jest + supertest)

## Requirements

- Node.js 18 or newer
- npm

## Setup

```bash
npm install
```

## Run

Build the TypeScript source and start the server:

```bash
npm run build
npm start
```

Or run directly in development mode (no build step):

```bash
npm run dev
```

The server listens on port 3000 by default. Override with the `PORT` environment variable:

```bash
PORT=8080 npm start
```

The SQLite database file (`books.db`) is created in the current working directory on first run. Override the location with the `DB_PATH` environment variable:

```bash
DB_PATH=/tmp/my-books.db npm start
```

## Endpoints

| Method | Path         | Description                          | Success status |
|--------|--------------|--------------------------------------|----------------|
| GET    | /health      | Health check                         | 200            |
| POST   | /books       | Create a new book                    | 201            |
| GET    | /books       | List all books (optional ?author=)   | 200            |
| GET    | /books/:id   | Get a single book by ID              | 200 / 404      |
| PUT    | /books/:id   | Update a book                        | 200 / 404      |
| DELETE | /books/:id   | Delete a book                        | 204 / 404      |

Error responses use JSON: `{ "error": "message" }` with status 400 (validation), 404 (not found), or 500 (server error).

### Book schema

```json
{
  "id": 1,
  "title": "The Pragmatic Programmer",
  "author": "Andrew Hunt",
  "year": 1999,
  "isbn": "978-0201616224"
}
```

`title` and `author` are required strings. `year` (integer) and `isbn` (string) are optional and default to `null`.

## Examples

Create a book:

```bash
curl -X POST http://localhost:3000/books \
  -H "Content-Type: application/json" \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441013593"}'
```

List all books:

```bash
curl http://localhost:3000/books
```

List books by author (substring match, case-sensitive):

```bash
curl "http://localhost:3000/books?author=Herbert"
```

Get one book:

```bash
curl http://localhost:3000/books/1
```

Update a book (partial updates supported — send only the fields to change):

```bash
curl -X PUT http://localhost:3000/books/1 \
  -H "Content-Type: application/json" \
  -d '{"year": 1966}'
```

Delete a book:

```bash
curl -X DELETE http://localhost:3000/books/1
```

Health check:

```bash
curl http://localhost:3000/health
```

## Tests

The test suite uses Jest and supertest against a temporary SQLite database (each test starts from a clean database):

```bash
npm test
```

Run with coverage:

```bash
npx jest --coverage
```

## Project structure

```
src/
  server.ts        # Entry point — initializes DB and starts HTTP server
  app.ts           # Express app factory (health check, routes, error handling)
  db.ts            # SQLite connection and schema initialization
  repository.ts    # Data access layer (CRUD queries)
  routes/
    books.ts       # /books route handlers with validation
  types.ts         # Shared TypeScript interfaces
tests/
  books.test.ts    # Integration tests for all /books endpoints
  health.test.ts   # Integration test for /health
```
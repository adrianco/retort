# Book API

A REST API for managing a book collection, built with **TypeScript**,
**Express 5**, and **SQLite** via Node's built-in `node:sqlite` module
(no native dependencies). Requires Node.js >= 22.5.

## Setup

```bash
npm install
```

## Run

```bash
npm run build
npm start
# Server listens on http://localhost:3000 by default.
# Override with: PORT=8080 DB_PATH=./data/books.db npm start
```

For development with hot reload:

```bash
npm run dev
```

Data is persisted in a SQLite file (`./books.db` by default; override with
`DB_PATH`). The table is created automatically on startup.

## Tests

```bash
npm test
```

Builds the project and runs the integration test suite (`node:test` +
`fetch`) against an ephemeral in-memory database.

## API

All responses are JSON except `DELETE`, which returns `204 No Content`.

| Method | Path          | Description                                            | Success |
| ------ | ------------- | ------------------------------------------------------ | ------- |
| GET    | `/health`     | Health check — `{"status": "ok"}`                      | 200     |
| POST   | `/books`      | Create a book (`title`, `author` required; `year`, `isbn` optional) | 201 |
| GET    | `/books`      | List all books; optional `?author=` filter (case-insensitive substring match) | 200 |
| GET    | `/books/{id}` | Get one book by ID                                     | 200     |
| PUT    | `/books/{id}` | Update a book (partial update; provided fields validated) | 200  |
| DELETE | `/books/{id}` | Delete a book                                          | 204     |

Errors return a JSON body of the form `{"error": "..."}` with status
`400` for invalid input, `404` for unknown books/routes, and `500` for
unexpected failures.

### Example

```bash
curl -X POST http://localhost:3000/books \
  -H 'content-type: application/json' \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441172719"}'

curl 'http://localhost:3000/books?author=herbert'
curl http://localhost:3000/books/1
```

Book shape:

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "9780441172719"
}
```

`year` and `isbn` are `null` when not provided.

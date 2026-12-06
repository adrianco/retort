# Book API

A REST API service for managing a book collection, written in Go with a
SQLite backend (via the pure-Go [`modernc.org/sqlite`](https://modernc.org/sqlite)
driver — no C toolchain required).

## Features

- CRUD endpoints for a book collection
- Filter books by author (`?author=`), case-insensitive exact match
- Input validation (`title` and `author` are required)
- JSON responses with appropriate HTTP status codes
- Health check endpoint
- Persistent storage in a SQLite file

## Requirements

- Go 1.26 or later (the SQLite driver requires it)

No C compiler is needed: the SQLite engine is a pure-Go transpilation of the
SQLite C source, so the project builds and runs with `CGO_ENABLED=0`.

## Setup

```sh
go mod tidy   # downloads dependencies (or: go mod download)
```

## Run

```sh
go run .                       # listens on :8000, database file books.db
```

Flags:

```sh
go run . -addr :3000 -db /path/to/books.db
```

| Flag   | Default      | Meaning                        |
| ------ | ------------ | ------------------------------ |
| `-addr`| `:8000`     | Address to listen on            |
| `-db`  | `books.db`  | Path of the SQLite database file |

The database file (and its schema) is created automatically on first run.

## API

All responses are JSON. Errors are returned as
`{"error": "message"}` with an appropriate status code.

### Health check

```
GET /health
```

```json
200 OK
{"status": "ok"}
```

### Create a book

```
POST /books
```

```json
{"title": "The Go Programming Language", "author": "Alan Donovan", "year": 2015, "isbn": "978-0134190440"}
```

`title` and `author` are required; `year` and `isbn` are optional.
Returns `201 Created` with the created book (including its generated `id`)
and a `Location` header.

### List all books

```
GET /books
```

Returns `200 OK` with a JSON array of books (empty array `[]` when there
are none).

### Filter books by author

```
GET /books?author=Alan+Donovan
```

Case-insensitive exact match on the author. An empty value (`?author=`)
returns all books.

### Get a single book

```
GET /books/{id}
```

Returns `200 OK` with the book, or `404 Not Found`.

### Update a book

```
PUT /books/{id}
```

Accepts the same JSON body as create (full replacement: `title` and
`author` are required). Returns `200 OK` with the updated book, or
`404 Not Found`.

### Delete a book

```
DELETE /books/{id}
```

Returns `204 No Content` on success, or `404 Not Found`.

## Examples

```sh
# health
curl http://localhost:8000/health

# create
curl -X POST http://localhost:8000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"The Go Programming Language","author":"Alan Donovan","year":2015}'

# list
curl http://localhost:8000/books

# filter by author
curl 'http://localhost:8000/books?author=Alan+Donovan'

# get one
curl http://localhost:8000/books/1

# update
curl -X PUT http://localhost:8000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"New Title","author":"Some Author"}'

# delete
curl -X DELETE http://localhost:8000/books/1
```

## Testing

```sh
go test ./...      # run all tests
go test -v ./...   # verbose
```

The test suite covers:

- **Storage layer** (`store_test.go`): create/get, list with author filter
  (including case-insensitivity), update, delete, and not-found behavior.
- **HTTP layer** (`api_test.go`): every endpoint and status code
  (201/200/204/400/404/405), input validation, request-body handling,
  the `Location` header, and the author filter.

## Project structure

```
main.go      entry point: flags, database, HTTP server
store.go     SQLite storage layer (Book model, CRUD queries)
api.go       HTTP layer (routing, handlers, JSON encoding/decoding, validation)
```

## Notes

- The SQLite database is a single file (`books.db` by default), created
  automatically with the schema on first run.
- Access is serialised through a single connection
  (`db.SetMaxOpenConns(1)`), which is the recommended way to use SQLite
  from concurrent Go code and avoids "database is locked" errors.
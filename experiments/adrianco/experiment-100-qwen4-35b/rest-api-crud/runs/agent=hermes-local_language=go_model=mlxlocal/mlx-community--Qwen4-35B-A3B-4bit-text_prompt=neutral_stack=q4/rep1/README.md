# Book API

A REST API service for managing a book collection, written in Go with a
SQLite backend.

## Features

- Create, list, get, update and delete books
- Filter the collection by author (`?author=` query parameter, exact match)
- Health check endpoint
- Input validation: `title` and `author` are required
- JSON responses with appropriate HTTP status codes
- Data stored in a SQLite database file (created automatically on first run)

## Requirements

- Go 1.22 or later (the module targets Go 1.27; any version >= 1.22 works)
- A C toolchain (the `github.com/mattn/go-sqlite3` driver uses cgo)

## Setup and run

```sh
# install dependencies
go mod tidy

# run the server (defaults to :8000 and ./books.db)
go run .

# or build and run the binary
go build -o book-api .
./book-api -addr :8000 -db books.db
```

Flags:

| Flag   | Default    | Description                        |
|--------|------------|------------------------------------|
| -addr  | `:8000`   | Address the HTTP server listens on |
| -db    | `books.db` | Path to the SQLite database file  |

## API

### Service index

    GET /

Returns `200 OK` with a short JSON index of the available endpoints.

### Health check

    GET /health

Response `200 OK`:

```json
{"status": "ok"}
```

### Create a book

    POST /books

Request body:

```json
{"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441013593"}
```

`title` and `author` are required; `year` and `isbn` are optional.
Returns `201 Created` with the stored book (including its generated `id`),
or `400 Bad Request` if validation fails.

### List books

    GET /books
    GET /books?author=Frank+Herbert

Returns `200 OK` with a JSON array of books (empty array when there are
none). The optional `author` parameter filters to an exact author match.

### Get a book

    GET /books/{id}

Returns `200 OK` with the book, or `404 Not Found` if it does not exist.

### Update a book

    PUT /books/{id}

Request body has the same shape as create (`title` and `author` required).
Returns `200 OK` with the updated book, `400 Bad Request` on invalid
input, or `404 Not Found` if the id does not exist.

### Delete a book

    DELETE /books/{id}

Returns `204 No Content` on success, or `404 Not Found` if the id does
not exist.

### Error responses

All errors are returned as JSON:

```json
{"error": "title is required"}
```

## Project layout

```
main.go       entry point: flags, server setup, graceful shutdown
store.go      Book model + SQLite storage layer (CRUD)
handlers.go   HTTP routing, request decoding, validation, JSON responses
main_test.go  integration tests for every endpoint
```

## Tests

```sh
go test ./...
```

The test suite runs the API against a throwaway SQLite database in a
temporary directory and covers:

- health check
- book creation (and retrieval by id)
- validation failures (missing/blank title or author, malformed JSON)
- listing and author filtering (including no-match results)
- get/update/delete, including 404 and 400 cases
- unsupported HTTP methods (405)

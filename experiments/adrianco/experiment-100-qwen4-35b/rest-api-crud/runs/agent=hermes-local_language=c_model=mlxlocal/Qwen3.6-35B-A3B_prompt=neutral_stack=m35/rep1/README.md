# Book API REST Service

A REST API service for managing a book collection, written in C with SQLite storage.

## Features

- **POST /books** — Create a new book (title, author, year, isbn)
- **GET /books** — List all books (supports `?author=` filter)
- **GET /books/{id}** — Get a single book by ID
- **PUT /books/{id}** — Update a book
- **DELETE /books/{id}** — Delete a book
- **GET /health** — Health check endpoint

All responses are JSON with appropriate HTTP status codes. Title and author are required fields on create and update.

## Prerequisites

- GCC (or clang) with C11 support
- SQLite3 development libraries
- cJSON library

On macOS with Homebrew:

```bash
brew install sqlite3 cjson
```

On Ubuntu/Debian:

```bash
sudo apt-get install libsqlite3-dev libcjson-dev
```

## Building

```bash
make
```

To clean build artifacts:

```bash
make clean
```

## Running

```bash
make run
```

The server starts on `http://localhost:8080`.

## Testing

```bash
make test
```

This starts the server, runs integration tests against all endpoints, and reports pass/fail results.

## API Examples

### Create a book

```bash
curl -X POST http://localhost:8080/books \
  -H "Content-Type: application/json" \
  -d '{"title":"The Great Gatsby","author":"F. Scott Fitzgerald","year":1925,"isbn":"978-0743273565"}'
```

### List all books

```bash
curl http://localhost:8080/books
```

### Filter by author

```bash
curl "http://localhost:8080/books?author=F.+Scott+Fitzgerald"
```

### Get a book by ID

```bash
curl http://localhost:8080/books/1
```

### Update a book

```bash
curl -X PUT http://localhost:8080/books/1 \
  -H "Content-Type: application/json" \
  -d '{"title":"The Great Gatsby (Updated)","author":"F. Scott Fitzgerald","year":1925,"isbn":"978-0743273565"}'
```

### Delete a book

```bash
curl -X DELETE http://localhost:8080/books/1
```

### Health check

```bash
curl http://localhost:8080/health
```

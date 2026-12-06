# Book API

A REST API service for managing a book collection, built with Clojure, Ring, and SQLite.

## Features

- **POST /books** — Create a new book (title, author, year, isbn)
- **GET /books** — List all books (supports `?author=` filter)
- **GET /books/{id}** — Get a single book by ID
- **PUT /books/{id}** — Update a book
- **DELETE /books/{id}** — Delete a book
- **GET /health** — Health check endpoint

## Requirements

- Java 17+ (OpenJDK or Oracle JDK)
- Leiningen 2.9+

## Setup and Run

### Start the server

```bash
lein run
```

The server starts on port 3000 by default. To use a different port:

```bash
lein run -m book-api.core 8080
```

### Run tests

```bash
lein test
```

## API Examples

### Create a book

```bash
curl -X POST http://localhost:3000/books \
  -H "Content-Type: application/json" \
  -d '{"title":"The Clojure Guide","author":"John Smith","year":2024,"isbn":"978-0-000000-00-0"}'
```

### List all books

```bash
curl http://localhost:3000/books
```

### List books by author

```bash
curl "http://localhost:3000/books?author=Alice"
```

### Get a single book

```bash
curl http://localhost:3000/books/1
```

### Update a book

```bash
curl -X PUT http://localhost:3000/books/1 \
  -H "Content-Type: application/json" \
  -d '{"title":"Updated Title"}'
```

### Delete a book

```bash
curl -X DELETE http://localhost:3000/books/1
```

### Health check

```bash
curl http://localhost:3000/health
```

## Tech Stack

- **Clojure 1.12** — Programming language
- **Ring** — Web server middleware
- **SQLite** — Embedded database
- **clojure.java.jdbc** — JDBC wrapper for SQL queries
- **Cheshire** — JSON encoding/decoding

## Architecture

The application uses a simple functional architecture:

- `book-api.db` — Database layer with CRUD operations
- `book-api.core` — HTTP routes, validation, and server setup
- `book-api.core-test` — Integration tests covering all endpoints

The database spec is injected into the app via `make-app`, making it easy to test with an in-memory database.

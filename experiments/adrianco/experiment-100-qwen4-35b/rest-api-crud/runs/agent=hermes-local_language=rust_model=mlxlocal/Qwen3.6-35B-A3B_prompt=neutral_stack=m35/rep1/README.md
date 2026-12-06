# Book API

A REST API service for managing a book collection, built with Rust, Axum, and SQLite.

## Features

- **POST /books** — Create a new book (title, author, year, isbn)
- **GET /books** — List all books (supports `?author=` query filter)
- **GET /books/{id}** — Get a single book by ID
- **PUT /books/{id}** — Update a book
- **DELETE /books/{id}** — Delete a book
- **GET /health** — Health check endpoint

## Technical Stack

- **Axum 0.8** — Web framework
- **SQLx 0.8** — Database driver with compile-time query checking
- **SQLite** — Embedded database
- **Tokio** — Async runtime

## Setup and Run

### Prerequisites

- Rust 1.70+ (installed via [rustup](https://rustup.rs/))

### Build

```bash
cargo build
```

### Run

```bash
# Default: uses book_api.db in the current directory
cargo run

# Or specify a custom database path
DATABASE_URL=sqlite://my_database.db cargo run
```

The server starts on `http://0.0.0.0:8080`.

### Run Tests

```bash
cargo test
```

### API Examples

#### Create a book

```bash
curl -X POST http://localhost:8080/books \
  -H "Content-Type: application/json" \
  -d '{"title": "The Rust Programming Language", "author": "Steve Klabnik", "year": 2024, "isbn": "978-1-71-851055-3"}'
```

#### List all books

```bash
curl http://localhost:8080/books
```

#### List books by author

```bash
curl "http://localhost:8080/books?author=Steve%20Klabnik"
```

#### Get a book by ID

```bash
curl http://localhost:8080/books/1
```

#### Update a book

```bash
curl -X PUT http://localhost:8080/books/1 \
  -H "Content-Type: application/json" \
  -d '{"title": "The Rust Programming Language (2nd Edition)"}'
```

#### Delete a book

```bash
curl -X DELETE http://localhost:8080/books/1
```

#### Health check

```bash
curl http://localhost:8080/health
```

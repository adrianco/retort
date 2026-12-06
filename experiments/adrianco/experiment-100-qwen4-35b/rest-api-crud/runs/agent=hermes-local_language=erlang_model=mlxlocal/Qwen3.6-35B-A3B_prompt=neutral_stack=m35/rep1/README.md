# book_api

An Erlang/OTP REST API for managing a book collection.

## Features

- POST /books - Create a new book (title, author, year, isbn)
- GET /books - List all books (supports ?author= filter)
- GET /books/{id} - Get a single book by ID
- PUT /books/{id} - Update a book
- DELETE /books/{id} - Delete a book
- GET /health - Health check endpoint

## Technical Stack

- Erlang/OTP
- rebar3 (OTP release structure)
- gen_server (HTTP server)
- JSX (JSON encoding)
- JSON file storage (books.db)

## Setup and Run

```bash
# Compile
$ rebar3 compile

# Run tests
$ rebar3 eunit

# Build release
$ rebar3 release

# Start the server
$ _build/default/rel/book_api/bin/book_api start
```

The server listens on port 8080 by default.

## API Examples

```bash
# Create a book
curl -X POST -H "Content-Type: application/json" -d '{"title":"The Great Gatsby","author":"F. Scott Fitzgerald","year":1925,"isbn":"978-0743273565"}' http://localhost:8080/books

# List all books
curl http://localhost:8080/books

# Filter by author
curl "http://localhost:8080/books?author=Orwell"

# Get a single book
curl http://localhost:8080/books/1

# Update a book
curl -X PUT -H "Content-Type: application/json" -d '{"title":"The Great Gatsby (Revised)"}' http://localhost:8080/books/1

# Delete a book
curl -X DELETE http://localhost:8080/books/1

# Health check
curl http://localhost:8080/health
```

# Book API — REST Service

A REST API service for managing a book collection, built with Elixir, Plug, and SQLite.

## Endpoints

| Method | Path | Description |
|--------|------|-------------|
| POST   | /books | Create a new book |
| GET    | /books | List all books (supports `?author=` filter) |
| GET    | /books/:id | Get a single book by ID |
| PUT    | /books/:id | Update a book |
| DELETE | /books/:id | Delete a book |
| GET    | /health | Health check endpoint |

## Book Fields

- `title` (string, required)
- `author` (string, required)
- `year` (integer, optional)
- `isbn` (string, optional)

## Prerequisites

- Elixir 1.20+
- Erlang/OTP 26+

## Setup and Run

```bash
# Install dependencies
mix deps.get

# Run database migrations
mix ecto.migrate

# Start the server
mix run --no-halt
```

The server will start on `http://localhost:4000`.

## Running Tests

```bash
mix test
```

## Example Usage

```bash
# Create a book
curl -X POST http://localhost:4000/books \
  -H "Content-Type: application/json" \
  -d '{"title":"The Great Gatsby","author":"F. Scott Fitzgerald","year":1925,"isbn":"978-0743273565"}'

# List all books
curl http://localhost:4000/books

# Filter by author
curl "http://localhost:4000/books?author=F.%20Scott%20Fitzgerald"

# Get a single book
curl http://localhost:4000/books/1

# Update a book
curl -X PUT http://localhost:4000/books/1 \
  -H "Content-Type: application/json" \
  -d '{"title":"The Great Gatsby (Updated)"}'

# Delete a book
curl -X DELETE http://localhost:4000/books/1

# Health check
curl http://localhost:4000/health
```

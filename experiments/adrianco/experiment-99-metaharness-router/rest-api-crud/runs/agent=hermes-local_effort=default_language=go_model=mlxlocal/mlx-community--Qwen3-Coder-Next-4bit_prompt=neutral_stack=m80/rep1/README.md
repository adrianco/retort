# Book API REST Service

A REST API service for managing a book collection using Go, SQLite, and the Gorilla Mux router.

## Features

- **POST /books** - Create a new book (title, author, year, isbn)
- **GET /books** - List all books (supports `?author=` filter)
- **GET /books/{id}** - Get a single book by ID
- **PUT /books/{id}** - Update a book
- **DELETE /books/{id}** - Delete a book
- **GET /health** - Health check endpoint

## Requirements

- Go 1.21 or higher
- SQLite3

## Installation

1. Clone or copy the files to your working directory

2. Install dependencies:
```bash
go mod tidy
```

## Running the Server

```bash
go run main.go
```

The server will start on port 8080 by default. You can change the port by setting the `PORT` environment variable:

```bash
PORT=3000 go run main.go
```

## API Usage Examples

### Health Check

```bash
curl http://localhost:8080/health
```

### Create a Book

```bash
curl -X POST http://localhost:8080/books \
  -H "Content-Type: application/json" \
  -d '{"title":"The Great Gatsby","author":"F. Scott Fitzgerald","year":1925,"isbn":"978-0743273565"}'
```

### List All Books

```bash
curl http://localhost:8080/books
```

### Filter Books by Author

```bash
curl "http://localhost:8080/books?author=Author%20Name"
```

### Get a Single Book

```bash
curl http://localhost:8080/books/1
```

### Update a Book

```bash
curl -X PUT http://localhost:8080/books/1 \
  -H "Content-Type: application/json" \
  -d '{"title":"Updated Title","author":"Updated Author","year":2024,"isbn":"123"}'
```

### Delete a Book

```bash
curl -X DELETE http://localhost:8080/books/1
```

## Testing

Run the tests with:

```bash
go test -v
```

## Project Structure

- `main.go` - Main application file with all API endpoints
- `main_test.go` - Unit tests for all endpoints
- `go.mod` - Go module definition
- `go.sum` - Go dependencies checksum
- `books.db` - SQLite database (created at runtime)
- `test_books.db` - Test database (created during tests)

## License

MIT

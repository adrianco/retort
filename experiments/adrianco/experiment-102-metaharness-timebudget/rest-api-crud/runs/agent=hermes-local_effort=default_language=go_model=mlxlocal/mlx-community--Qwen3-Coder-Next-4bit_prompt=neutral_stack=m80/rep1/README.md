# Book API REST Service

A REST API service for managing a book collection using Go and SQLite.

## Features

- Create, read, update, and delete books
- Filter books by author
- Health check endpoint
- Input validation (title and author are required)
- JSON responses with appropriate HTTP status codes
- SQLite database storage

## Endpoints

- `POST /books` - Create a new book (title, author, year, isbn)
- `GET /books` - List all books (support ?author= filter)
- `GET /books/{id}` - Get a single book by ID
- `PUT /books/{id}` - Update a book
- `DELETE /books/{id}` - Delete a book
- `GET /health` - Health check

## Prerequisites

- Go 1.21 or higher

## Installation

1. Clone the repository
2. Navigate to the project directory
3. Install dependencies:
   ```bash
   go mod tidy
   ```

## Running the Server

```bash
 go run main.go
```

The server will start on port 8080.

## Running Tests

```bash
 go test -v
```

## Usage Examples

### Health Check
```bash
curl http://localhost:8080/health
```

### Create a Book
```bash
curl -X POST http://localhost:8080/books \
  -H "Content-Type: application/json" \
  -d '{"title": "The Go Programming Language", "author": "Alan Donovan", "year": 2015, "isbn": "978-0134190440"}'
```

### List All Books
```bash
curl http://localhost:8080/books
```

### List Books by Author
```bash
curl "http://localhost:8080/books?author=Alan"
```

### Get a Single Book
```bash
curl http://localhost:8080/books/1
```

### Update a Book
```bash
curl -X PUT http://localhost:8080/books/1 \
  -H "Content-Type: application/json" \
  -d '{"title": "The Go Programming Language - Updated", "author": "Alan Donovan", "year": 2016, "isbn": "978-0134190441"}'
```

### Delete a Book
```bash
curl -X DELETE http://localhost:8080/books/1
```

## License

MIT

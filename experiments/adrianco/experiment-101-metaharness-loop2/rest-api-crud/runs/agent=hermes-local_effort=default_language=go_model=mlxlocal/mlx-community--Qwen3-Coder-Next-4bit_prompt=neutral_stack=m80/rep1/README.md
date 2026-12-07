# Book API REST Service

A REST API service for managing a book collection built with Go, Gin, and SQLite.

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

## Setup

1. Ensure you have Go 1.21+ installed:
   ```bash
   go version
   ```

2. Clone or navigate to the project directory

3. Install dependencies:
   ```bash
   go mod tidy
   ```

## Running the Application

1. Run the server:
   ```bash
   go run main.go
   ```

2. The API will be available at `http://localhost:8080`

## Testing

Run the test suite:
```bash
go test -v
```

## Example Usage

### Create a book
```bash
curl -X POST http://localhost:8080/books \
  -H "Content-Type: application/json" \
  -d '{"title":"The Great Gatsby","author":"F. Scott Fitzgerald","year":1925,"isbn":"978-0743273565"}'
```

### Get all books
```bash
curl http://localhost:8080/books
```

### Get a book by ID
```bash
curl http://localhost:8080/books/1
```

### Filter books by author
```bash
curl "http://localhost:8080/books?author=Fitzgerald"
```

### Update a book
```bash
curl -X PUT http://localhost:8080/books/1 \
  -H "Content-Type: application/json" \
  -d '{"title":"The Great Gatsby (Updated)"}'
```

### Delete a book
```bash
curl -X DELETE http://localhost:8080/books/1
```

### Health check
```bash
curl http://localhost:8080/health
```

## Database

The application uses SQLite stored in a local file `books.db`. The database is automatically created on first run with the appropriate schema.

## Dependencies

- `github.com/gin-gonic/gin` - Web framework
- `github.com/mattn/go-sqlite3` - SQLite driver
- `github.com/stretchr/testify` - Testing utilities

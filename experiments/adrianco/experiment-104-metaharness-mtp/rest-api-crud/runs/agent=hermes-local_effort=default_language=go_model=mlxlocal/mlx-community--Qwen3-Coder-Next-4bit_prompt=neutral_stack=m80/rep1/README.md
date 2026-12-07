# Book API REST Service

A REST API service for managing a book collection built with Go, SQLite, and Chi router.

## Features

- **POST /books** - Create a new book (title, author, year, isbn)
- **GET /books** - List all books (supports `?author=` filter)
- **GET /books/{id}** - Get a single book by ID
- **PUT /books/{id}** - Update a book
- **DELETE /books/{id}** - Delete a book
- **GET /health** - Health check endpoint

## Technical Stack

- Go 1.23+
- SQLite (embedded database)
- Chi router for HTTP routing
- JSON for API responses

## Installation

1. Clone this repository:

```bash
git clone <repository-url>
cd bookapi
```

2. Install dependencies:

```bash
go mod tidy
```

3. Build the application:

```bash
go build -o bookapi ./cmd/bookapi
```

## Running the Application

### Default (uses books.db in current directory)

```bash
./bookapi
```

### With custom database path

```bash
DB_PATH=./my-books.db ./bookapi
```

The server will start on `http://localhost:8080`.

## API Usage Examples

### Create a Book

```bash
curl -X POST http://localhost:8080/books \
  -H "Content-Type: application/json" \
  -d '{
    "title": "The Go Programming Language",
    "author": "Alan A. A. Donovan",
    "year": 2015,
    "isbn": "978-0134190440"
  }'
```

### List All Books

```bash
curl http://localhost:8080/books
```

### List Books by Author

```bash
curl "http://localhost:8080/books?author=donovan"
```

### Get Book by ID

```bash
curl http://localhost:8080/books/1
```

### Update a Book

```bash
curl -X PUT http://localhost:8080/books/1 \
  -H "Content-Type: application/json" \
  -d '{
    "title": "The Go Programming Language (Updated)",
    "author": "Alan A. A. Donovan",
    "year": 2016,
    "isbn": "978-0134190440"
  }'
```

### Delete a Book

```bash
curl -X DELETE http://localhost:8080/books/1
```

### Health Check

```bash
curl http://localhost:8080/health
```

## Testing

Run the test suite:

```bash
go test ./... -v
```

## Project Structure

```
bookapi/
├── cmd/
│   └── bookapi/
│       ├── main.go      # Application entry point
│       └── main_test.go # Integration tests
├── internal/
│   ├── handlers/
│   │   └── handlers.go  # HTTP handlers and router
│   ├── models/
│   │   └── book.go      # Data models and validation
│   └── storage/
│       └── storage.go   # SQLite storage layer
├── go.mod
├── go.sum
└── README.md
```

## License

MIT

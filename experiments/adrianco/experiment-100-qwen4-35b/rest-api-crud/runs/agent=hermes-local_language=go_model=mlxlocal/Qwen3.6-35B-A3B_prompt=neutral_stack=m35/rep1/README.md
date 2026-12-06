# Book API REST Service

A Go REST API for managing a collection of books, backed by SQLite.

## Endpoints

| Method | Path           | Description              |
|--------|----------------|--------------------------|
| GET    | /health        | Health check             |
| POST   | /books         | Create a new book        |
| GET    | /books         | List all books           |
| GET    | /books/{id}    | Get a single book        |
| PUT    | /books/{id}    | Update a book            |
| DELETE | /books/{id}    | Delete a book            |

### Query Parameters

- `GET /books?author=<name>` — Filter books by author name.

### Request Body (POST /books)

```json
{
  "title": "The Go Programming Language",
  "author": "Alan Donovan",
  "year": 2015,
  "isbn": "978-0134190440"
}
```

Both `title` and `author` are required.

## Setup and Run

### Prerequisites

- Go 1.21+

### Build

```bash
go build -o book-api .
```

### Run

```bash
./book-api
```

The server starts on `http://localhost:8000`.

### Run Tests

```bash
go test ./...
```

## Example

```bash
# Create a book
curl -X POST http://localhost:8000/books \
  -H "Content-Type: application/json" \
  -d '{"title":"Go in Action","author":"William Kennedy","year":2014,"isbn":"978-1617291393"}'

# List all books
curl http://localhost:8000/books

# List books by author
curl "http://localhost:8000/books?author=William+Kennedy"

# Get a single book
curl http://localhost:8000/books/1

# Update a book
curl -X PUT http://localhost:8000/books/1 \
  -H "Content-Type: application/json" \
  -d '{"title":"Go in Action (Updated)"}'

# Delete a book
curl -X DELETE http://localhost:8000/books/1

# Health check
curl http://localhost:8000/health
```

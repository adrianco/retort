# Book API - Objective-C REST Service

A REST API service for managing a book collection, built in Objective-C using BSD sockets and SQLite.

## Features

- **POST /books** — Create a new book (title, author, year, isbn)
- **GET /books** — List all books (supports `?author=` filter)
- **GET /books/{id}** — Get a single book by ID
- **PUT /books/{id}** — Update a book
- **DELETE /books/{id}** — Delete a book
- **GET /health** — Health check endpoint

## Requirements

- macOS with Xcode command line tools
- SQLite3 (bundled with macOS)
- libcurl (for tests)

## Building

```bash
# Compile all source files
clang -framework Foundation -framework CoreFoundation -lsqlite3 -std=c11 \
    -c main.m App.m Book.m BookDatabase.m HTTPRequestHandler.m Server.m

# Link the binary
clang -framework Foundation -framework CoreFoundation -lsqlite3 -std=c11 \
    main.o App.o Book.o BookDatabase.o HTTPRequestHandler.o Server.o \
    -o book_api
```

## Running

```bash
# Start the server (default port 8080)
./book_api

# Start on a specific port
./book_api 9000
```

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

### List books by author
```bash
curl "http://localhost:8080/books?author=F.%20Scott%20Fitzgerald"
```

### Get a single book
```bash
curl http://localhost:8080/books/1
```

### Update a book
```bash
curl -X PUT http://localhost:8080/books/1 \
  -H "Content-Type: application/json" \
  -d '{"title":"Updated Title","author":"New Author","year":2024,"isbn":"new-isbn"}'
```

### Delete a book
```bash
curl -X DELETE http://localhost:8080/books/1
```

### Health check
```bash
curl http://localhost:8080/health
```

## Running Tests

```bash
# Compile tests
clang -framework Foundation -framework CoreFoundation -lsqlite3 -lcurl -std=c11 \
    -c tests/book_api_tests.m -o tests/book_api_tests.o -I.

clang -framework Foundation -framework CoreFoundation -lsqlite3 -lcurl -std=c11 \
    tests/book_api_tests.o Book.o BookDatabase.o -o tests/book_api_tests

# Start the server on port 18923 (for tests)
./book_api 18923 &

# Run tests
./tests/book_api_tests

# Stop the server
kill %1
```

## Architecture

- **Book.h/m** — Book model with NSSecureCoding support
- **BookDatabase.h/m** — SQLite CRUD operations
- **HTTPRequestHandler.h/m** — HTTP request routing and JSON response handling
- **Server.h/m** — BSD socket-based HTTP server with dispatch queues
- **App.h/m** — Application entry point and lifecycle management
- **main.m** — Entry point

## Validation

- Title and author are required fields
- Book IDs must be positive integers
- Input is validated before database operations
- Appropriate HTTP status codes are returned (200, 201, 204, 400, 404, 500)

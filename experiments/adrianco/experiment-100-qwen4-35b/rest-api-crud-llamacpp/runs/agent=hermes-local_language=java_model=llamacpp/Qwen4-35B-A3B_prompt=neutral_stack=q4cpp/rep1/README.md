# Book API

A REST API service for managing a book collection, built in **Java** with
[Javalin](https://javalin.io) (embedded Jetty) and an embedded **SQLite**
database.

## Features

- Full CRUD for books: create, list (with author filter), read, update, delete
- SQLite storage (file-based, schema auto-created on first run)
- JSON requests/responses with appropriate HTTP status codes
- Input validation: `title` and `author` are required
- Health check endpoint
- 25 unit/integration tests (data layer + full end-to-end HTTP)

## Requirements

- JDK 17 or newer (built and tested on OpenJDK 27)
- Maven 3.9+

## Build

```bash
mvn clean package
```

This compiles the code, runs all tests, and produces a runnable fat jar at
`target/book-api-1.0.0.jar`.

## Run

```bash
java -jar target/book-api-1.0.0.jar
```

Or without packaging:

```bash
mvn compile exec:java
```

The service starts on `http://localhost:8080` and stores books in
`./books.db` (created automatically).

### Configuration

| Variable         | Env var        | System property | Default    | Description                  |
|------------------|----------------|-----------------|------------|------------------------------|
| HTTP port        | `PORT`         | `-DPORT=...`    | `8080`     | Port to listen on            |
| Database path    | `BOOKS_DB_PATH`| `-DBOOKS_DB_PATH=...` | `books.db` | SQLite file path       |

Example:

```bash
PORT=9090 BOOKS_DB_PATH=/tmp/books.db java -jar target/book-api-1.0.0.jar
```

## API

| Method | Path         | Description                                   | Success |
|--------|--------------|-----------------------------------------------|---------|
| GET    | `/health`    | Health check                                  | 200     |
| GET    | `/books`     | List all books (`?author=` filter supported)  | 200     |
| POST   | `/books`     | Create a book                                 | 201     |
| GET    | `/books/{id}`| Get one book                                  | 200     |
| PUT    | `/books/{id}`| Replace a book                                | 200     |
| DELETE | `/books/{id}`| Delete a book                                 | 204     |

Error responses are JSON: `{"error": "<message>"}` with status 400 (validation
/ malformed input) or 404 (unknown book id).

### Book representation

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441013593"
}
```

`id` is assigned by the database. `year` and `isbn` are optional; `title` and
`author` are required and must be non-blank.

### Examples

```bash
# Health check
curl http://localhost:8080/health
# -> 200 {"status":"ok"}

# Create a book
curl -X POST http://localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'
# -> 201 Created, Location: /books/1, body is the created book

# List all books
curl http://localhost:8080/books

# Filter by author (case-insensitive exact match)
curl 'http://localhost:8080/books?author=frank%20herbert'

# Get one book
curl http://localhost:8080/books/1

# Update a book (full replacement; title and author still required)
curl -X PUT http://localhost:8080/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}'

# Delete a book
curl -X DELETE http://localhost:8080/books/1
# -> 204 No Content
```

### Status code summary

- **200** — successful GET/PUT
- **201** — book created (POST), with `Location` header
- **204** — book deleted (DELETE), empty body
- **400** — missing/blank `title` or `author`, malformed JSON, empty body, or non-integer id
- **404** — no book with the given id (GET/PUT/DELETE)

## Tests

```bash
mvn test
```

- `BookRepositoryTest` — unit tests for the SQLite data layer (id assignment,
  ordering, case-insensitive author search, update/delete semantics), each
  against a fresh in-memory database.
- `BookApiIntegrationTest` — end-to-end tests that boot the real HTTP server
  on a random port against a fresh in-memory SQLite database and exercise
  every endpoint with `java.net.http.HttpClient`: status codes, JSON bodies,
  the `Location` header, validation errors, author filtering, and
  not-found handling.

## Project layout

```
pom.xml
src/main/java/com/example/bookapi/
  Main.java              # entry point: config, wiring, server startup
  BookController.java    # HTTP routes, validation, JSON responses
  BookRepository.java    # SQLite data access (JDBC)
  Book.java              # domain record
  BookRequest.java       # inbound DTO
  StorageException.java  # unchecked JDBC failure wrapper
src/test/java/com/example/bookapi/
  BookRepositoryTest.java
  BookApiIntegrationTest.java
```
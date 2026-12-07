# Book Collection REST API

A REST API for managing a book collection, built with **Java 17+, Spring Boot 3.5, and SQLite** (via the `sqlite-jdbc` driver and Spring's `JdbcTemplate`).

## Requirements

- Java 17 or newer (tested on OpenJDK 27)
- Maven 3.6+

No other setup is needed — the SQLite database file (`books.db`) is created automatically in the working directory on first start.

## Run

```bash
# Run directly
mvn spring-boot:run

# Or build a fat jar and run it
mvn package
java -jar target/book-api-1.0.0.jar
```

The service listens on port **8080** by default. Override with `--server.port=9000` or the `SERVER_PORT` environment variable.

## Run tests

```bash
mvn test
```

The test suite includes full-stack integration tests (MockMvc against a real temporary SQLite database) and unit tests for the service layer.

## Endpoints

| Method | Path         | Description                              | Success | Errors |
|--------|--------------|------------------------------------------|---------|--------|
| GET    | `/health`    | Health check                             | 200     | —      |
| POST   | `/books`     | Create a book                            | 201     | 400    |
| GET    | `/books`     | List all books (`?author=` to filter)    | 200     | —      |
| GET    | `/books/{id}`| Get one book                             | 200     | 400, 404 |
| PUT    | `/books/{id}`| Update a book                            | 200     | 400, 404 |
| DELETE | `/books/{id}`| Delete a book                            | 204     | 404    |

### Book fields

| Field  | Type    | Required | Notes                    |
|--------|---------|----------|--------------------------|
| title  | string  | yes      | must be non-blank        |
| author | string  | yes      | must be non-blank        |
| year   | integer | no       | publication year         |
| isbn   | string  | no       | ISBN                     |

`id` is assigned by the server and returned on create/update.

### Examples

```bash
# Health check
curl http://localhost:8080/health
# {"status":"ok"}

# Create a book
curl -X POST http://localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}'
# HTTP 201, Location: /books/1
# {"id":1,"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}

# List all books
curl http://localhost:8080/books

# List books by author (case-insensitive)
curl 'http://localhost:8080/books?author=Frank%20Herbert'

# Get one book
curl http://localhost:8080/books/1

# Update a book
curl -X PUT http://localhost:8080/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1966,"isbn":"978-0441172719"}'

# Delete a book
curl -X DELETE http://localhost:8080/books/1
# HTTP 204
```

### Error responses

Errors are returned as JSON with an `error` message:

```json
{"error": "title is required"}          // 400 — missing/blank required field
{"error": "Invalid or missing JSON request body"}  // 400 — malformed JSON
{"error": "Book with id 42 not found"}  // 404 — unknown book id
```

## Project layout

```
pom.xml
src/main/java/com/example/books/
  BookApiApplication.java      # Spring Boot entry point
  Book.java                    # Book model (record)
  BookRequest.java             # Create/update request payload
  BookRepository.java          # Persistence interface
  JdbcBookRepository.java      # SQLite/JdbcTemplate implementation
  BookService.java             # Business logic + validation
  BookController.java          # REST endpoints
  HealthController.java        # GET /health
  GlobalExceptionHandler.java  # JSON error responses
  ValidationException.java     # -> 400
  BookNotFoundException.java   # -> 404
src/main/resources/
  application.properties       # Port, datasource, pool settings
  schema.sql                   # books table (created on startup)
src/test/java/com/example/books/
  BookApiIntegrationTest.java  # End-to-end API tests (16 tests)
  BookServiceTest.java         # Service unit tests (9 tests)
```

## Configuration

Settings live in `src/main/resources/application.properties` and can be overridden via environment variables or command-line flags:

| Property                              | Default         | Description                |
|---------------------------------------|-----------------|----------------------------|
| `server.port`                         | `8080`          | HTTP port                  |
| `spring.datasource.url`               | `jdbc:sqlite:books.db` | SQLite file location |

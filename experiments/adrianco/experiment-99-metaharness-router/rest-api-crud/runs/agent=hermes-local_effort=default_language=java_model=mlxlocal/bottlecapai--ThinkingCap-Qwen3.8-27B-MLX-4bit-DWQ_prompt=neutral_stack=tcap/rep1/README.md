# Book API

A REST API for managing a book collection, built with **Java 17+ / Spring Boot 3.5** and **SQLite**.

## Endpoints

| Method | Path             | Description                              | Success | Errors          |
|--------|------------------|------------------------------------------|---------|-----------------|
| GET    | `/health`        | Health check                             | 200     | —               |
| POST   | `/books`         | Create a book                            | 201     | 400             |
| GET    | `/books`         | List all books (`?author=` to filter)    | 200     | —               |
| GET    | `/books/{id}`    | Get a book by ID                         | 200     | 404             |
| PUT    | `/books/{id}`    | Update a book                            | 200     | 400, 404        |
| DELETE | `/books/{id}`    | Delete a book                            | 204     | 404             |

### Book shape

```json
{
  "id": 1,
  "title": "The Hobbit",
  "author": "J.R.R. Tolkien",
  "year": 1937,
  "isbn": "978-0547928227"
}
```

`title` and `author` are **required** (must be non-blank); `year` and `isbn` are optional.
Validation failures return `400` with `{"error": "..."}`.

## Requirements

- JDK 17+ (tested on JDK 27)
- Maven 3.9+

No external database server is needed — SQLite is embedded. The database file
(`books.db`) is created in the working directory on first run.

## Run

```bash
mvn spring-boot:run
```

The API listens on `http://localhost:8080`.

### Example

```bash
curl -s -X POST http://localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441172719"}'

curl -s 'http://localhost:8080/books?author=Frank Herbert'
curl -s http://localhost:8080/books/1
curl -s -X PUT http://localhost:8080/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl -s -X DELETE http://localhost:8080/books/1 -o /dev/null -w '%{http_code}\n'
curl -s http://localhost:8080/health
```

## Test

```bash
mvn test
```

Test suites:

- `BookApiIntegrationTest` — full HTTP round-trips (MockMvc) against a real SQLite file:
  health, create (+validation 400s), list, author filter, get, 404s, update, delete.
- `BookRepositoryTest` — repository unit tests against a throwaway SQLite file.
- `ValidationTest` — unit tests for the title/author validation rules.

## Project layout

```
src/main/java/com/example/books/
  BookApplication.java     Spring Boot entry point
  Book.java                Book model (record)
  BookRepository.java      SQLite persistence via JdbcTemplate
  BookController.java      REST endpoints + validation
  ApiExceptionHandler.java JSON error responses
src/main/resources/
  application.properties   datasource + server config
  schema.sql               books table DDL
src/test/java/com/example/books/
  BookApiIntegrationTest.java
  BookRepositoryTest.java
  ValidationTest.java
```

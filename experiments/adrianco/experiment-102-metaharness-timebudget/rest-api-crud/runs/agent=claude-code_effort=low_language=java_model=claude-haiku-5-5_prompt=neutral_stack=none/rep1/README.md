# Book Collection API

A small REST service for managing a book collection. Built with Java 21+, the JDK's
built-in HTTP server, SQLite (via `sqlite-jdbc`), Jackson for JSON, and JUnit 5 for tests.

## Prerequisites

- JDK 21 or newer (developed against JDK 27)
- Apache Maven 3.8+

## Build and test

```bash
mvn test              # compile and run the test suite
mvn package           # produces target/book-api.jar (runnable, dependencies not bundled)
```

Note: the runtime dependencies are resolved by Maven. To run the jar outside Maven, use the
classpath form below.

## Run

Using Maven:

```bash
mvn -q dependency:build-classpath -Dmdep.outputFile=target/cp.txt
java -cp target/classes:$(cat target/cp.txt) com.example.books.Main
```

Or after `mvn package`:

```bash
java -cp target/book-api.jar:$(cat target/cp.txt) com.example.books.Main
```

Configuration is via environment variables:

| Variable   | Default      | Description                 |
|------------|--------------|-----------------------------|
| `PORT`     | `8080`       | HTTP port to listen on      |
| `BOOKS_DB` | `books.db`   | Path to the SQLite database file (created if missing) |

Example: `PORT=9000 BOOKS_DB=/tmp/books.db java -cp ... com.example.books.Main`

## API

All request and response bodies are JSON. Errors have the shape
`{"error": "<message>", "details": ["..."]}` (`details` only for validation failures).

### Book fields

| Field    | Type    | Required | Rules                                                     |
|----------|---------|----------|-----------------------------------------------------------|
| `id`     | integer | —        | Assigned by the server; read-only                         |
| `title`  | string  | yes      | Non-blank                                                 |
| `author` | string  | yes      | Non-blank                                                 |
| `year`   | integer | no       | 1 to next calendar year (inclusive)                       |
| `isbn`   | string  | no       | ISBN-10 or ISBN-13; hyphens/spaces are stripped, stored uppercase |

### Endpoints

| Method   | Path          | Success                    | Notes                                  |
|----------|---------------|----------------------------|----------------------------------------|
| `POST`   | `/books`      | `201` + `Location` header  | Create a book                          |
| `GET`    | `/books`      | `200`                      | List all books, ordered by id          |
| `GET`    | `/books?author=Name` | `200`               | Filter by author (exact, case-insensitive) |
| `GET`    | `/books/{id}` | `200`                      | `404` if not found                     |
| `PUT`    | `/books/{id}` | `200`                      | Full replacement; `title` and `author` required; omitted `year`/`isbn` are cleared |
| `DELETE` | `/books/{id}` | `204`                      | `404` if not found                     |
| `GET`    | `/health`     | `200` / `503`              | `{"status":"UP","checks":{"database":"UP"}}` |

Other status codes: `400` for malformed JSON, invalid id, or validation failure;
`405` (with `Allow` header) for unsupported methods; `404` for unknown paths;
`500` for unexpected server errors.

### Examples

```bash
# Create
curl -i -X POST localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0-441-17271-9"}'

# List / filter
curl localhost:8080/books
curl 'localhost:8080/books?author=Frank%20Herbert'

# Get, update, delete
curl localhost:8080/books/1
curl -X PUT localhost:8080/books/1 -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl -i -X DELETE localhost:8080/books/1

# Health
curl localhost:8080/health
```

## Tests

- `BookValidatorTest` — input validation rules (unit).
- `BookRepositoryTest` — SQLite persistence, including persistence across reopening a file DB.
- `BookApiServerTest` — end-to-end HTTP tests on an ephemeral port with an in-memory database.

Run with `mvn test`. The SQLite driver prints a native-access warning on JDK 24+; it is harmless.

## Project layout

```
pom.xml
src/main/java/com/example/books/
  Main.java                 entry point and configuration
  BookApiServer.java        HTTP routing and JSON responses
  BookValidator.java        request validation
  BookRepository.java       SQLite storage
  Book.java                 domain record
  ValidationException.java
src/test/java/com/example/books/   tests
```

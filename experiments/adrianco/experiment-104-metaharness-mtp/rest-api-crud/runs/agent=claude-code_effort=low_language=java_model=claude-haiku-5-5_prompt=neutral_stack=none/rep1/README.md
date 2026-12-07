# Book Collection API

A REST service for managing a book collection. Built with Java 21, the JDK's built-in
`com.sun.net.httpserver` HTTP server, and SQLite (via `sqlite-jdbc`). No web framework.

## Prerequisites

- JDK 21 or newer
- Maven 3.8+

## Build and test

```bash
mvn test       # runs unit and integration tests
mvn package    # builds target/book-api-1.0.0.jar
```

## Run

```bash
# Build the runtime classpath once (includes the SQLite driver)
CP="target/classes:$(mvn -q dependency:build-classpath -Dmdep.outputFile=/dev/stdout)"

java -cp "$CP" com.example.books.Main
```

Configuration is via environment variables:

| Variable  | Default     | Meaning                    |
|-----------|-------------|----------------------------|
| `PORT`    | `8080`      | HTTP port (bound to 127.0.0.1) |
| `DB_PATH` | `books.db`  | SQLite database file (created if missing) |

Example: `PORT=9000 DB_PATH=/tmp/books.db java -cp "$CP" com.example.books.Main`

## Data model

| Field    | Type    | Rules                                   |
|----------|---------|-----------------------------------------|
| `id`     | integer | assigned by the server (read-only)      |
| `title`  | string  | **required**, non-blank                 |
| `author` | string  | **required**, non-blank                 |
| `year`   | integer | optional, 0–9999                        |
| `isbn`   | string  | optional                                |

Unknown fields in request bodies are ignored.

## Endpoints

| Method   | Path                    | Success        | Notes                               |
|----------|-------------------------|----------------|-------------------------------------|
| `POST`   | `/books`                | `201` + book   | Body: `title`, `author`, `year`, `isbn` |
| `GET`    | `/books`                | `200` + array  | `?author=` filters (case-insensitive exact match) |
| `GET`    | `/books/{id}`           | `200` + book   |                                     |
| `PUT`    | `/books/{id}`           | `200` + book   | Full replacement; same validation as POST |
| `DELETE` | `/books/{id}`           | `204`          |                                     |
| `GET`    | `/health`               | `200` / `503`  | `{"status":"ok"}` when DB responds  |

Errors return JSON `{"error": "..."}` with one of: `400` (validation or malformed JSON),
`404` (unknown book or non-numeric id), `405` (wrong method), `413` (body over 64 KiB),
`500` (internal error).

## Examples

```bash
curl -i -X POST localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'

curl "localhost:8080/books?author=Frank%20Herbert"
curl localhost:8080/books/1
curl -X PUT localhost:8080/books/1 -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965}'
curl -X DELETE localhost:8080/books/1
curl localhost:8080/health
```

## Project layout

```
src/main/java/com/example/books/
  Main.java           entry point, reads PORT / DB_PATH
  BookServer.java     HTTP routing and JSON responses
  BookRepository.java SQLite persistence
  BookValidator.java  request validation
  Book.java           domain record
  Json.java           minimal flat-object JSON parser/quoter
src/test/java/com/example/books/
  JsonTest.java, BookRepositoryTest.java, BookApiTest.java
```

## Notes

- The server listens on `127.0.0.1` only. Put a reverse proxy in front for remote access.
- Requests are handled on a single thread and the database connection is serialized;
  this is adequate for a small collection but not for high write concurrency.

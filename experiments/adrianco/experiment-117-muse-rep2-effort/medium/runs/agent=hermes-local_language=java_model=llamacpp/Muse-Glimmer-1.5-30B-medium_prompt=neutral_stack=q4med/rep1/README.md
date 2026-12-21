# Book API

REST API for managing a book collection, backed by SQLite.

- **Language / framework:** Java 21, JDK built-in `HttpServer` (no web framework),
  Jackson for JSON, Xerial `sqlite-jdbc` for persistence
- **Build:** Maven

## Endpoints

| Method | Path | Description |
|---|---|---|
| GET | `/health` | Health check — `{"status":"ok"}` |
| POST | `/books` | Create a book — `201` with the created book, `400` on validation errors |
| GET | `/books` | List all books; optional `?author=` filter (case-insensitive substring) |
| GET | `/books/{id}` | Get one book — `404` if not found |
| PUT | `/books/{id}` | Replace a book — `200`, `400` on validation errors, `404` if not found |
| DELETE | `/books/{id}` | Delete a book — `204`, `404` if not found |

Book JSON:

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "9780441172719"
}
```

`title` and `author` are required (non-empty strings). `year` (integer) and
`isbn` are optional. Malformed JSON and wrong field types return `400` with an
`{"error": "..."}` body.

## Setup & run

Requires JDK 21+ and Maven 3.9+.

```bash
mvn package          # compiles and runs the tests, builds target/book-api-1.0.0.jar
java --enable-native-access=ALL-UNNAMED \
     -cp 'target/book-api-1.0.0.jar:target/lib/*' com.bookapi.Main
```

The server listens on `http://127.0.0.1:8080` and stores data in `./books.db`
(created automatically on first run).

Configuration via environment variables:

| Variable | Default | Description |
|---|---|---|
| `PORT` | `8080` | Listen port |
| `BOOKS_DB` | `books.db` | Path to the SQLite database file |

Example:

```bash
PORT=3000 BOOKS_DB=data/books.db java --enable-native-access=ALL-UNNAMED \
     -cp 'target/book-api-1.0.0.jar:target/lib/*' com.bookapi.Main
```

## Try it

```bash
curl http://127.0.0.1:8080/health

curl -X POST http://127.0.0.1:8080/books -H 'Content-Type: application/json' \
     -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'

curl 'http://127.0.0.1:8080/books?author=herbert'
curl http://127.0.0.1:8080/books/1
curl -X PUT http://127.0.0.1:8080/books/1 -H 'Content-Type: application/json' \
     -d '{"title":"Dune Messiah","author":"Frank Herbert","year":1969}'
curl -X DELETE http://127.0.0.1:8080/books/1
```

## Tests

12 tests (JUnit 5): HTTP integration tests covering every endpoint, validation,
filtering, and error codes, plus store tests for SQLite persistence and
author-filter wildcard escaping.

```bash
mvn test
```

## Layout

```
src/main/java/com/bookapi/
  Main.java            entry point (PORT / BOOKS_DB env vars)
  BookApiServer.java   routing, JSON parsing/validation, status codes
  BookStore.java       SQLite CRUD (synchronized, prepared statements)
  Book.java            record: id, title, author, year, isbn
src/test/java/com/bookapi/
  BookApiIntegrationTest.java
  BookStoreTest.java
```

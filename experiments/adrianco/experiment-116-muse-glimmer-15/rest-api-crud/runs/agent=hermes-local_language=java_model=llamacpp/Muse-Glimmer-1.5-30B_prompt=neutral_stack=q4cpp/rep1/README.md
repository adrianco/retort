# Book API

A REST API for managing a book collection, built with **Java 21 + Spring Boot 3.5.5**
(Servlet/Tomcat, `JdbcTemplate`) and **SQLite** storage.

## Endpoints

| Method | Path | Description |
|---|---|---|
| `GET` | `/health` | Health check — `{"status":"UP"}` |
| `POST` | `/books` | Create a book. Body: `{"title", "author", "year", "isbn"}`. `title` and `author` are required. Returns `201` with the created book (including `id`). |
| `GET` | `/books` | List all books. Optional `?author=` filter (case-insensitive substring match on author). |
| `GET` | `/books/{id}` | Get one book, or `404` if it does not exist. |
| `PUT` | `/books/{id}` | Replace a book. Same validation as create; `404` if it does not exist. |
| `DELETE` | `/books/{id}` | Delete a book. Returns `204`; `404` if it does not exist. |

Invalid input (missing/blank `title` or `author`, negative `year`, malformed JSON)
returns `400` with a JSON error body. All responses are JSON.

Example:

```bash
curl -s -X POST localhost:8080/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'

curl -s 'localhost:8080/books?author=herbert'
```

## Setup

Requires JDK 21+ and Maven 3.9+.

```bash
mvn test            # run the integration tests (7 tests, real HTTP + temp SQLite DB)
mvn spring-boot:run # start the server on http://localhost:8080
```

Configuration is in `src/main/resources/application.properties`:

- `PORT` — server port (default `8080`)
- `BOOKS_DB_URL` — JDBC URL for the SQLite database (default `jdbc:sqlite:books.db`,
  a file named `books.db` in the working directory). The `books` table is created
  automatically on startup via `src/main/resources/schema.sql`.

To package a runnable jar instead:

```bash
mvn package
java -jar target/book-api-1.0.0.jar
```

## Tests

`src/test/java/com/example/bookapi/BookApiIntegrationTest.java` — end-to-end tests
against the real embedded server and a temporary SQLite database, covering health,
create/get/list, author filtering, validation, 404s, update, and delete.

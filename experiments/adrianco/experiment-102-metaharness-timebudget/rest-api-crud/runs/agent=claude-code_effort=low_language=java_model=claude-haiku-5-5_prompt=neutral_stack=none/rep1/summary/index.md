# Architecture Summary

Java 21+ REST service for a book collection, built on the JDK's built-in
`com.sun.net.httpserver.HttpServer` (no web framework), SQLite via `sqlite-jdbc`,
Jackson for JSON, JUnit 5 for tests. Maven build (`pom.xml`).

## Modules (`src/main/java/com/example/books/`)

| File | Role |
|------|------|
| `Main.java` | Entry point; reads `PORT`/DB path from env, wires repository → server, starts listening. |
| `BookApiServer.java` | HTTP layer. One `/` context dispatches by path+method to the six routes plus `/health`. Handles JSON (de)serialisation, status codes, `Location` header on create, `Allow` on 405, and maps `BadRequestException`/`ValidationException` → 400, other runtime errors → 500. |
| `BookRepository.java` | SQLite-backed storage (`AutoCloseable`). Single JDBC connection guarded by `synchronized`. CRUD + `findAll(author)` filter + `ping()` for health. Creates the `books` table on construction. |
| `BookValidator.java` | Parses/validates a JSON body into a `Book`: `title`/`author` required non-blank, optional `year` (1..next year), optional ISBN-10/13. |
| `Book.java` | Immutable `record` (id, title, author, year, isbn) with `withId`. |
| `ValidationException.java` | Carries a list of field errors for the 400 response body. |

## Flow

`Main` → `BookRepository(jdbcUrl)` opens SQLite and ensures schema → `BookApiServer(repo, port)`
registers the dispatcher → requests routed to repository methods; responses serialised by Jackson.

## Interfaces (HTTP)

`POST /books` (201+Location) · `GET /books[?author=]` (200) · `GET /books/{id}` (200/404) ·
`PUT /books/{id}` (200/404) · `DELETE /books/{id}` (204/404) · `GET /health` (200/503).

## Tests (`src/test/java/com/example/books/`)

- `BookRepositoryTest` (5) — id assignment, null round-trip, update/delete of missing rows.
- `BookValidatorTest` (4) — whitespace trim, blank title, year range, non-object body.
- `BookApiServerTest` (9) — full HTTP round-trips against an ephemeral-port server incl. author
  filter, 404/400 paths, health, unsupported methods, invalid year/isbn.

18 `@Test` methods, 0 disabled/skipped.

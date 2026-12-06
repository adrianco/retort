# Architecture Summary — Book API (Java / Javalin / SQLite)

*(Generated inline; the `run-summary` skill was not separately invocable in this evaluation session.)*

## Modules

| File | Role |
|------|------|
| `src/main/java/com/bookapi/App.java` | Entry point. Reads `PORT`/`DB_URL` env vars, wires Jackson, registers routes on Javalin, starts the server. Holds the `HealthResponse` DTO. |
| `src/main/java/com/bookapi/Book.java` | Domain model / DTO (id, title, author, year, isbn) with Jackson annotations (`@JsonIgnoreProperties(ignoreUnknown=true)`). |
| `src/main/java/com/bookapi/BookRepository.java` | Data-access layer over SQLite via JDBC. `initSchema`, `create`, `findById`, `findAll(authorFilter)`, `update`, `delete`, `mapRowToBook`. |
| `src/main/java/com/bookapi/BookController.java` | HTTP handlers for the five book routes; validation and status-code mapping. Holds the `ErrorResponse` DTO. |
| `src/test/java/com/bookapi/BookApiTest.java` | 11 integration tests against a live Javalin server on a random port, backed by a file SQLite DB torn down in `@AfterAll`. |

## Layering & flow

Request → Javalin route (`App`) → `BookController` (parse path/body, validate) → `BookRepository` (JDBC/SQLite) → `Book` mapped from `ResultSet` → `ctx.json(...)` with an explicit `HttpStatus`.

- Clean three-layer separation (routing / controller / repository). No framework magic beyond Javalin + Jackson.
- Persistence is real SQLite (`jdbc:sqlite:books.db`, test uses `test_books.db`), schema created idempotently with `CREATE TABLE IF NOT EXISTS`, `isbn` UNIQUE.
- Error handling maps `UNIQUE constraint failed` → 409, bad id format → 400, not-found → 404.

## Build

Maven (`pom.xml`): Javalin, Jackson, sqlite-jdbc, JUnit 5; shade plugin for a runnable jar. `test_coverage=1.0` — build + all 11 tests pass.

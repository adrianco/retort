# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main/java/com/example/bookapi/BookApiApplication.java | Spring Boot entry point | `BookApiApplication`, `main()` |
| src/main/java/com/example/bookapi/BookController.java | REST handlers for `/books` CRUD + nested not-found exception | `create`, `list`, `getById`, `update`, `delete`, `BookNotFoundException` |
| src/main/java/com/example/bookapi/HealthController.java | `GET /health` liveness endpoint | `health()` |
| src/main/java/com/example/bookapi/BookRepository.java | JdbcTemplate persistence against SQLite | `findAll`, `findByAuthorContaining`, `findById`, `insert`, `update`, `deleteById` |
| src/main/java/com/example/bookapi/Book.java | Immutable book record returned in JSON | `Book`, `fromRequest()` |
| src/main/java/com/example/bookapi/BookRequest.java | Validated request body (Bean Validation) | `BookRequest` |
| src/main/java/com/example/bookapi/GlobalExceptionHandler.java | Maps exceptions to JSON error responses + status codes | `handleNotFound`, `handleValidation`, `handleUnreadable`, `handleTypeMismatch`, `handleBadId`, `handleGeneric` |
| src/main/resources/schema.sql | `books` table DDL (idempotent create) | — |
| src/main/resources/application.properties | SQLite datasource, schema init, port config | — |
| src/test/java/com/example/bookapi/BookApiIntegrationTest.java | End-to-end tests (random port + temp SQLite file) | 7 `@Test` methods |

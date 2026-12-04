# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main/java/com/example/books/BookApplication.java | Spring Boot entry point | `BookApplication`, `main()` |
| src/main/java/com/example/books/Book.java | Book model + request DTO (records) | `Book`, `Book.BookRequest` |
| src/main/java/com/example/books/BookRepository.java | SQLite persistence via JdbcTemplate | `create`, `findAll`, `findByAuthor`, `findById`, `update`, `deleteById` |
| src/main/java/com/example/books/BookController.java | REST endpoints + validation | `health`, `create`, `list`, `get`, `update`, `delete` |
| src/main/java/com/example/books/ApiExceptionHandler.java | JSON error responses (@RestControllerAdvice) | `badRequest`, `internalError` |
| src/main/resources/application.properties | Datasource + server config | SQLite URL, schema init, port 8080 |
| src/main/resources/schema.sql | `books` table DDL | `books` table |
| src/test/java/com/example/books/BookApiIntegrationTest.java | Full HTTP round-trips (MockMvc) | 14 test methods |
| src/test/java/com/example/books/BookRepositoryTest.java | Repository unit tests (throwaway SQLite) | 6 test methods |
| src/test/java/com/example/books/ValidationTest.java | Validation-rule unit tests | 6 test methods |
| pom.xml | Maven build (Spring Boot 3.5.3, sqlite-jdbc 3.49.1.0) | — |
| README.md | Setup/run/test instructions | — |

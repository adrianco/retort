# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main/java/com/example/books/BookApiApplication.java | Spring Boot entry point | `main()` |
| src/main/java/com/example/books/BookController.java | REST controller for `/books` CRUD | `create`, `list`, `get`, `update`, `delete` |
| src/main/java/com/example/books/HealthController.java | `/health` endpoint | `health()` |
| src/main/java/com/example/books/BookService.java | Business logic + validation | `create`, `findAll`, `findById`, `update`, `delete` |
| src/main/java/com/example/books/BookRepository.java | Persistence interface | `insert`, `findAll`, `findByAuthor`, `findById`, `update`, `delete` |
| src/main/java/com/example/books/JdbcBookRepository.java | SQLite-backed JdbcTemplate repository | implements `BookRepository` |
| src/main/java/com/example/books/Book.java | Book record (entity) | `Book` |
| src/main/java/com/example/books/BookRequest.java | Request payload record | `BookRequest` |
| src/main/java/com/example/books/GlobalExceptionHandler.java | Maps exceptions to JSON + HTTP codes | `handleValidation`, `handleNotFound`, `handleUnreadableBody`, `handleTypeMismatch`, `handleInvalidArgument` |
| src/main/java/com/example/books/ValidationException.java | 400 marker exception | `ValidationException` |
| src/main/java/com/example/books/BookNotFoundException.java | 404 marker exception | `BookNotFoundException` |
| src/main/resources/schema.sql | `books` table DDL | — |
| src/main/resources/application.properties | SQLite datasource + schema init | — |
| src/test/java/com/example/books/BookApiIntegrationTest.java | Full-stack MockMvc tests vs temp SQLite | 16 test methods |
| src/test/java/com/example/books/BookServiceTest.java | Service unit tests with mocked repo | 9 test methods |

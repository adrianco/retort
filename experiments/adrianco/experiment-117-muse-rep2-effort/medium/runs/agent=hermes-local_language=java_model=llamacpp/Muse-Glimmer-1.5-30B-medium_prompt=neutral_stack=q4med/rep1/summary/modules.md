# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main/java/com/bookapi/Main.java | Entry point; reads PORT / BOOKS_DB env vars, wires store + server, installs shutdown hook | `main()` |
| src/main/java/com/bookapi/BookApiServer.java | HTTP layer: routing, JSON parse/validation, status codes (JDK `HttpServer`) | `BookApiServer`, `start()`, `port()`, `close()` |
| src/main/java/com/bookapi/BookStore.java | SQLite-backed persistence via JDBC; synchronized CRUD with prepared statements | `BookStore`, `create()`, `list()`, `findById()`, `update()`, `delete()` |
| src/main/java/com/bookapi/Book.java | Immutable book record with Jackson annotations | `Book` (record) |
| src/test/java/com/bookapi/BookApiIntegrationTest.java | HTTP integration tests against a live server on an ephemeral port | 10 test methods |
| src/test/java/com/bookapi/BookStoreTest.java | Store-level persistence + filter-escaping tests | 2 test methods |

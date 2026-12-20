# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.cpp | CLI entry: parse `--host/--port/--db`, `PORT` env, start server | `main()` |
| src/http_server.cpp | Boost.Beast/Asio HTTP server, routing, request handling, validation | `HttpServer`, `handle()`, `parse_book_body()` |
| src/http_server.hpp | HttpServer interface (`run()`/`stop()`) | `HttpServer` |
| src/book_store.cpp | Thread-safe SQLite store (prepared stmts, WAL) + JSON serialization | `BookStore`, `book_to_json()` |
| src/book_store.hpp | `Book` struct + `BookStore` CRUD interface | `Book`, `BookStore` |
| src/json.hpp | Self-contained JSON parser/serializer (no third-party dep) | `json::parse`, `json::stringify`, `json::Value` |
| tests/test_books.cpp | JSON, store CRUD/filter/persistence, and live HTTP integration tests | 4 test functions |

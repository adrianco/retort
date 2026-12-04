# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.cpp | Process entry point; reads `BOOKS_DB`/`BOOKS_HOST`/`BOOKS_PORT` env, constructs repo + server, listens | `main()` |
| src/app.hpp / src/app.cpp | HTTP layer: registers all routes + `/health`, JSON serialization, id/body parsing | `register_routes()` |
| src/book.hpp / src/book.cpp | Domain model + request validation/serialization | `Book`, `ValidationError`, `parse_book()`, `book_to_json()` |
| src/repository.hpp / src/repository.cpp | SQLite-backed, mutex-guarded CRUD store with prepared statements | `BookRepository` (`create`/`find`/`list`/`update`/`remove`/`ping`) |
| tests/tests.cpp | Self-contained test runner: validation, repository, and HTTP integration tests | 8 TEST_CASE functions, `main()` |
| CMakeLists.txt | Build: FetchContent for httplib + nlohmann_json, `find_package(SQLite3)`, `book_core` lib, service + test targets, CTest | — |

# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| include/book_api.hpp | Public API: `Book` struct, `Store` class, server factory | `Book`, `Store`, `create_server()`, `book_to_json()` |
| src/main.cpp | Executable entry; reads env config, opens store, listens | `main()` |
| src/server.cpp | HTTP route handlers, JSON parsing, input validation | `create_server()` |
| src/store.cpp | SQLite persistence (schema, CRUD, author filter) | `Store::create/list/get/update/remove`, `book_to_json()` |
| tests/test_bookapi.cpp | doctest store + HTTP integration tests | 5 `TEST_CASE`s |

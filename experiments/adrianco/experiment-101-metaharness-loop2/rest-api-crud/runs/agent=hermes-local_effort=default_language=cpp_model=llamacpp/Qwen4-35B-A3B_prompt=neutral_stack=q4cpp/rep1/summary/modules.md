# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.cpp | Process entry: parses port/db from argv or `PORT`/`DB_PATH` env, starts server, waits for signal | `main()` |
| src/server.hpp / src/server.cpp | HTTP server (Boost.Beast/Asio, pimpl); request routing, validation, JSON responses | `BookServer`, `handle_request` |
| src/store.hpp / src/store.cpp | Thread-safe SQLite-backed CRUD store with prepared statements | `BookStore`, `Book` |
| src/json.hpp / src/json.cpp | Self-contained JSON value type, recursive-descent parser, serializer | `json::Value`, `Value::parse`, `Value::dump` |
| tests/test_harness.hpp | Dependency-free test macros (`TEST`, `CHECK`, `CHECK_EQ`) + registry | `bookapi_tests` |
| tests/test_main.cpp | Test runner entry point | `main()` |
| tests/json_tests.cpp | JSON parser/serializer unit tests | 9 tests |
| tests/store_tests.cpp | Storage-layer unit tests (incl. concurrency, persistence across reopen) | 9 tests |
| tests/integration_tests.cpp | End-to-end HTTP tests against the real server on an ephemeral port | 10 tests |

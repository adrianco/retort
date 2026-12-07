# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.cpp | CLI entry point: arg parsing, opens Store, registers routes, binds and listens | `main()` |
| src/api.cpp | HTTP route handlers, JSON (de)serialization, input validation, error handling | `bookapi::Api::register_routes()` |
| src/store.cpp | SQLite-backed persistence (RAII `Stmt` wrapper, CRUD + author filter) | `Store::create/get/list/update/remove` |
| include/book_api/book.hpp | Data model: `Book` record and `BookInput` partial-update struct | `bookapi::Book`, `bookapi::BookInput` |
| include/book_api/store.hpp | Store class declaration + `StoreError` exception | `bookapi::Store`, `bookapi::StoreError` |
| include/book_api/api.hpp | Api class declaration (wraps a `Store&`) | `bookapi::Api` |
| tests/test_api.cpp | End-to-end HTTP integration tests (real server on ephemeral port) | 10 doctest `TEST_CASE`s |
| tests/test_store.cpp | Store unit tests (CRUD, persistence, validation) | 8 doctest `TEST_CASE`s |
| tests/test_util.hpp | Test helper: `TempDb` RAII temp-file database | `testutil::TempDb` |
| tests/test_main.cpp | doctest `main()` entry point | `DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN` |

Third-party single-header libraries are vendored under `third_party/` (`httplib.h`, `json.hpp`, `doctest.h`); SQLite is linked from the system.

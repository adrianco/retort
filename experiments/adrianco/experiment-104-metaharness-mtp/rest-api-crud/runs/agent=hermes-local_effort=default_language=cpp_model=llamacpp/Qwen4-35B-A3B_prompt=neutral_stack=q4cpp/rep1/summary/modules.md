# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| include/bookapi/store.h | Store interface: thread-safe SQLite wrapper, `Book`/`BookUpdate` structs, `StoreError` | `Store`, `Book`, `BookUpdate`, `StoreError` |
| include/bookapi/api.h | HTTP-facing layer interface: validates bodies, maps Store ops to JSON | `Api` |
| include/bookapi/server.h | Owns Store+Api+httplib::Server, wires routes, runs serving thread | `BookServer` |
| src/store.cpp | SQLite implementation: prepared-statement RAII, CRUD, schema init (WAL) | `Store::create/get/list/listByAuthor/update/remove` |
| src/api.cpp | Request handlers, JSON (de)serialization, input validation, error responses | `Api::health/createBook/listBooks/getBook/updateBook/deleteBook/methodNotAllowed` |
| src/server.cpp | Route registration, error handler, bind/listen/stop lifecycle | `BookServer::start/stop/wait`, `registerRoutes` |
| src/main.cpp | CLI entry: parses `--host/--port/--db`, starts server, blocks | `main` |
| tests/test_store.cpp | Store-layer unit tests against temp SQLite files | 9 `TEST_CASE` |
| tests/test_api.cpp | Api-handler unit tests using synthetic httplib Request/Response | 10 `TEST_CASE` |
| tests/test_integration.cpp | Full HTTP integration tests over a live `BookServer` | 5 `TEST_CASE_FIXTURE` |
| tests/test_main.cpp | doctest `main()` translation unit | (provides `main`) |
| tests/test_util.h | `TempDb` RAII helper: self-deleting temp SQLite path (+WAL sidecars) | `testutil::TempDb` |

Build config: `CMakeLists.txt` (not a source module). Vendored deps under `third_party/`
(cpp-httplib, nlohmann/json, doctest) and system sqlite3 are excluded per instructions.

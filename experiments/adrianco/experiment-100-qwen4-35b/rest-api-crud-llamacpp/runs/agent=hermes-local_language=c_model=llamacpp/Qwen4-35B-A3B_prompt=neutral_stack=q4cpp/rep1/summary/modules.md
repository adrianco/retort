# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.c | CLI entry: parse `--port`/`--db`, wire app to HTTP server | `main()` |
| src/app.c | Routing, input validation, JSON encoding of books | `app_new`, `app_free`, `app_handle`, `app_response_free` |
| src/app.h | App/request/response types | `app`, `app_request`, `app_response` |
| src/db.c | SQLite persistence layer (schema, CRUD, author filter) | `db_open`, `db_close`, `db_add`, `db_get`, `db_list`, `db_update`, `db_delete` |
| src/db.h | DB types | `db`, `db_book`, `db_book_array` |
| src/http_server.c | Minimal threaded HTTP/1.1 server (POSIX sockets + pthreads) | `http_server_start`, `http_server_stop` |
| src/http_server.h | HTTP server API | `http_server`, request callback typedef |
| src/json.c | Hand-rolled JSON parser + escaping builder | `json_parse`, `json_free`, `json_object_get`, `json_builder_*` |
| src/json.h | JSON value/builder types | `json_value`, `json_builder` |
| tests/test_json.c | JSON parser/builder unit tests | `test_parse_object`, `test_parse_escapes`, `test_parse_errors`, `test_builder_escaping`, `test_builder_roundtrip` |
| tests/test_db.c | SQLite layer tests | `test_crud`, `test_persistence_across_reopen` |
| tests/test_app.c | Route/validation unit tests (HTTP-agnostic) | `test_health`, `test_create_and_get`, `test_list_and_filter`, `test_update_and_delete`, `test_validation`, `test_routing` |
| tests/test_http.c | End-to-end tests over real sockets | `test_http_health`, `test_http_crud_lifecycle`, `test_http_validation_over_wire`, `test_http_concurrent_requests` |
| tests/test_main.c | Test runner — registers and runs all suites | `main()` |
| tests/test_harness.h | Tiny assertion harness (CHECK macros, counters) | `CHECK`, `CHECK_EQ`, ... |

14 source files (9 under `src/`, 5 under `tests/` incl. the harness header).

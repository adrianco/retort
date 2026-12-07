# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.c | Server entry point: CLI/env config, signal handling, clean shutdown | `main()` |
| src/http.c | Minimal HTTP/1.1 server over POSIX sockets (Content-Length, `Expect: 100-continue`, I/O timeouts, body/header caps) | `http_server_run()` |
| src/http.h | Request-handler contract + `http_response_t` helpers | `http_handler_t`, `http_response_init/free` |
| src/api.c | Transport-independent routing, validation, JSON response shaping | `api_handle_request()` |
| src/api.h | API request entry declaration + `book_input_t` | `api_handle_request` |
| src/db.c | SQLite persistence: schema auto-creation, prepared-statement CRUD, case-insensitive author filter | `db_open/close`, `db_insert/list/get/update/delete`, `db_free_list`, `book_free` |
| src/db.h | DB handle + `book_t` record types | `db_t`, `book_t` |
| src/json.c | In-tree JSON parser (escapes, `\u`, surrogate pairs) + response string builder | `json_parse`, `json_object_get`, `sb_*` |
| src/json.h | JSON value/accessor + string-builder API | `json_value_t`, `json_sb_t` |
| tests/test_api.c | Unit tests driving `api_handle_request()` against temp SQLite DBs | 8 test functions |
| tests/test_integration.sh | End-to-end curl tests against a live `bookserver` | 9 endpoint checks |

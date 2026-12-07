# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.c | CLI entry: arg parsing (`--host/--port/--db`), signal handling, server lifecycle | `main` |
| src/http_server.c | From-scratch threaded HTTP/1.1 server (thread-per-connection, request parse, body limits) | `http_server_start`, `http_server_stop`, `http_server_port`, `http_header` |
| src/book_api.c | Routing, CRUD handlers, request validation | `book_api_dispatch`, `book_api_validate` |
| src/store.c | SQLite persistence layer (WAL, FULLMUTEX, prepared-statement CRUD) | `store_open`, `store_close`, `store_create`, `store_get`, `store_list`, `store_update`, `store_delete`, `book_free`, `book_list_free` |
| src/json.c | Hand-rolled JSON parser + escaping serializer (`\uXXXX`, surrogate pairs, 64-level depth cap) | `json_parse`, `json_free`, `json_object_get`, `json_append_string` |
| src/util.c | Growable string buffer, URL decode, blank-string check, byte search | `strbuf_*`, `url_decode`, `str_is_blank`, `buf_find` |
| tests/test_main.c | Test harness runner | `main`, `test_json_suite`, `test_book_api_suite` |
| tests/test_json.c | JSON parser unit tests | 6 test functions |
| tests/test_book_api.c | Validation unit tests + HTTP integration tests (boots real server on ephemeral port) | 17 test functions |

All source is hand-written C with no third-party dependency beyond `libsqlite3` and `libpthread`.

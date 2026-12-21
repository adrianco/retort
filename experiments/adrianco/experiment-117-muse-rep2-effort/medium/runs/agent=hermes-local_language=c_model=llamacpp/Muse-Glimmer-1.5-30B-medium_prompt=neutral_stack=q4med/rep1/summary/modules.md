# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| server.c | HTTP server on POSIX sockets + request routing/handlers | `main`, `handle_connection`, `handle_create`, `handle_list`, `handle_get`, `handle_update`, `handle_delete` |
| db.c | SQLite storage layer and book→JSON serialization | `db_open`, `db_create`, `db_get`, `db_list`, `db_update`, `db_delete`, `book_to_json`, `book_free` |
| db.h | Storage-layer interface + `book_t` struct | `book_t`, `db_*` prototypes |
| json.c | Minimal JSON object parser, string escaping, URL decode | `jobj_parse`, `jobj_get`, `jobj_free`, `json_escape`, `url_decode` |
| json.h | JSON parser interface + `jobject_t`/`jfield_t` types | `jobject_t`, `jfield_t`, `jtype_t` |
| Makefile | Build (`book-api`) and `make test` targets | `all`, `test`, `clean` |
| tests/test_api.py | HTTP integration tests against the real binary | 10 test functions |
| README.md | Setup, build, run, and API documentation | — |

# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.c | Raw-socket HTTP/1.1 server: request parsing, routing, JSON serialization, per-endpoint handlers | `main()`, `route()`, `read_request()`, `handle_create/list/get/update/delete` |
| db.c | SQLite persistence layer (parameterized queries, table auto-creation) | `db_open`, `db_create`, `db_get`, `db_list`, `db_update`, `db_delete`, `db_close`, `book_free` |
| db.h | Persistence API + `Book` struct declaration | `Book`, `db_*` prototypes |
| Makefile | Build: auto-detects Homebrew sqlite/cJSON kegs, falls back to pkg-config | targets `all`, `run`, `test`, `clean` |
| README.md | Setup, run, endpoint, and example documentation | — |
| tests/test_api.py | HTTP integration tests against the compiled binary | 8 inline test blocks in `main()` |

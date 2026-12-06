# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| app.c | HTTP server, route dispatch, SQLite persistence, JSON (de)serialization | `main`, `handle_request`, `handle_create_book`, `handle_get_books`, `handle_get_book`, `handle_update_book`, `handle_delete_book`, `handle_health`, `db_init` |
| test_app.c | Socket-level integration tests against a running server | `main`, `test_health`, `test_create_book`, `test_get_books`, `test_get_book`, `test_update_book`, `test_delete_book`, `http_request` |
| Makefile | Build + `make test` harness (launches `app`, runs `test_app`, reaps port 8080) | `all`, `test`, `run`, `clean` |
| README.md | Setup, build, run, test, and curl examples | — |

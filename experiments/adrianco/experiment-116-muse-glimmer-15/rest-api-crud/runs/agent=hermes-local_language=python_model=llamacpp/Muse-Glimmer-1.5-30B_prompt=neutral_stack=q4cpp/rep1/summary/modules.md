# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| app.py | Stdlib HTTP server, routing, validation, SQLite store | `BookStore`, `validate_book`, `BookRequestHandler`, `make_handler`, `create_server`, `main` |
| tests/test_api.py | HTTP integration tests against a live server on an ephemeral port | 12 test functions (18 cases with parametrization) |
| README.md | Setup, run, and endpoint documentation | — |
| requirements.txt | Documents zero third-party deps (stdlib-only) | — |

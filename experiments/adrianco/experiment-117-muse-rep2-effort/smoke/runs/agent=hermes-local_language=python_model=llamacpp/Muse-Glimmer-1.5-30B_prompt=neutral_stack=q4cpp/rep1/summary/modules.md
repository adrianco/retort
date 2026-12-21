# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| app.py | HTTP server, SQLite store, route handlers | `create_server()`, `main()`, `BookStore`, `validate_book()`, `make_handler()` |
| test_app.py | HTTP integration tests (real server, temp SQLite) | 7 test functions |
| README.md | Setup, run, and endpoint docs | — |
| requirements.txt | Dev/test dependency (`pytest`); server is stdlib-only | — |

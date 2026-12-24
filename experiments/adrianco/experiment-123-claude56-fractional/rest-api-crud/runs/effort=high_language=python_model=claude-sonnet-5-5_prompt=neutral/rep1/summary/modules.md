# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| books_api.py | stdlib WSGI app, SQLite store, routing, validation, server | `BooksApp`, `validate()`, `serve()`, `HTTPError` |
| test_books_api.py | HTTP integration tests against a live server | 10 test functions (one parametrized ×7 → 16 cases) |
| README.md | Setup, run, endpoint and error documentation | — |

# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| app.py | Flask HTTP server, SQLite-backed book store, route handlers, payload validation | `app`, `create_app()`, `BookStore`, `validate_book_payload()` |
| test_app.py | Integration tests via Flask test client against a temp SQLite DB | 11 test functions (one parametrized with 8 cases) |
| requirements.txt | Runtime/dev dependencies | `Flask>=3.0`, `pytest>=8.0` |
| README.md | Setup, run, endpoint, and test documentation | — |

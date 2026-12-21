# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| app.py | Flask HTTP server, SQLite persistence, route handlers, validation | `create_app()`, `app`, `get_db()`, `init_db()`, `validate_book()`, `row_to_book()` |
| test_app.py | Integration tests via Flask test client | 8 `test_*` functions, `client` fixture, `make_book()` helper |
| requirements.txt | Dependency pins | Flask>=3.0, pytest>=8.0 |
| README.md | Setup, run, test, endpoint docs | — |

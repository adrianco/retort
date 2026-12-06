# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| app.py | Flask app factory, SQLite helpers, validation, and all route handlers | `create_app()`, `validate_book_payload()`, `init_db()`, `connect_db()`, `get_db()` |
| test_app.py | pytest integration tests against a fresh temp SQLite DB per test | 20 `test_*` functions, `client` fixture, `make_book()` helper |
| README.md | Setup, run, and API documentation | — |
| requirements.txt | Runtime dependency (`flask>=3.0`) | — |
| requirements-dev.txt | Test dependencies (`pytest>=8.0`, `pytest-cov>=5.0`) | — |

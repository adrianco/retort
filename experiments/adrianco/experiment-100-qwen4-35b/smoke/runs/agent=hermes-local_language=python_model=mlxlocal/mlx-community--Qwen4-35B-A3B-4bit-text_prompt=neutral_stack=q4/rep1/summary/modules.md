# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| book_api/__init__.py | Package entry; re-exports the app factory | `create_app` |
| book_api/app.py | Flask application factory, config, JSON error handlers | `create_app()` |
| book_api/routes.py | HTTP route handlers + request validation on a Blueprint | `api`, `health`, `list_books`, `get_book`, `create_book`, `update_book`, `delete_book` |
| book_api/db.py | SQLite schema, per-request connection, row mapping | `init_db()`, `get_db()`, `close_db()`, `row_to_book()`, `connect()` |
| run.py | Dev server entry point (HOST/PORT/BOOK_API_DB overrides) | `__main__` |
| tests/conftest.py | Pytest fixtures: temp-DB app, client, sample_book | `app`, `client`, `sample_book` |
| tests/test_book_api.py | Integration tests through the Flask test client | 27 test functions |

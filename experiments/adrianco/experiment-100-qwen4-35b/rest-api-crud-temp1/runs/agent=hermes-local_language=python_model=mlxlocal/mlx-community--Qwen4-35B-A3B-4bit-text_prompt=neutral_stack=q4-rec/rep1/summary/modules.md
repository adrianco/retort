# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| app.py | Flask HTTP server, route handlers, SQLite access | `app`, `get_db()`, `init_db()`, `health_check()`, `get_books()`, `get_book()`, `create_book()`, `update_book()`, `delete_book()` |
| test_app.py | pytest integration tests via Flask test client | 12 test functions across `TestHealthCheck`, `TestBooksAPI`, `TestValidation` |
| verify.py | Standalone verification/smoke script for the API | `verify.py` (run directly) |

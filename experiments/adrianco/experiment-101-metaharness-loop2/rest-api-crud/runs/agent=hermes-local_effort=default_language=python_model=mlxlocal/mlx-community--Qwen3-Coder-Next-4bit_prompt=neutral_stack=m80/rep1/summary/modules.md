# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| app.py | Flask HTTP server, SQLite connection, all route handlers | `app`, `get_db()`, `init_db()`, `health_check()`, `create_book()`, `get_books()`, `get_book()`, `update_book()`, `delete_book()` |
| test_app.py | unittest integration tests against the Flask test client | `BookAPITestCase` (11 test methods) |
| requirements.txt | Python dependencies | `Flask==3.0.0` |
| README.md | Setup and run documentation | — |

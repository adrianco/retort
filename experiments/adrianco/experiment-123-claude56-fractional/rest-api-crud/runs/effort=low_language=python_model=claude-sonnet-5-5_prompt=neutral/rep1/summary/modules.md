# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| app.py | Flask app factory, SQLite setup, route handlers for the books CRUD API | `create_app()`, `FIELDS` |
| test_app.py | pytest integration tests exercising the HTTP API via Flask test client | 5 test functions |
| requirements.txt | Runtime/test dependencies | `flask`, `pytest` |
| README.md | Setup, run, and test instructions | — |

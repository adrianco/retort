# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| app.py | stdlib HTTP server, routing, validation, SQLite persistence | `create_server()`, `main()`, `BookStore`, `BookHandler`, `validate_book()`, `ApiError` |
| test_app.py | integration tests against a live server on a free port | 9 test functions (29 cases with parametrization) |
| README.md | setup, run, and API documentation | — |

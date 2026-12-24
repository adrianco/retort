# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| `app.py` | WSGI application: routing, request parsing, JSON responses | `BookAPI`, `create_app()`, `HTTPError`, `read_json()` |
| `db.py` | SQLite storage; one connection per operation | `BookRepository` (`create`, `list`, `get`, `update`, `delete`, `ping`) |
| `validation.py` | Validation of book payloads | `validate_book()`, `ValidationError` |
| `server.py` | Threaded `wsgiref` HTTP server entry point | `build_server()`, `main()`, `ThreadingWSGIServer` |
| `test_app.py` | Unit + integration tests | 19 test functions (several parametrized) |

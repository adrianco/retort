# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| books_api/__init__.py | Package marker (empty) | — |
| books_api/main.py | FastAPI app + route handlers; validation-error handler | `create_app()`, `app` |
| books_api/repository.py | SQLite storage (connection-per-op, schema, CRUD) | `BookRepository` |
| books_api/schemas.py | Pydantic request/response models and field constraints | `BookIn`, `Book` |
| tests/test_api.py | HTTP integration tests via `TestClient` against real SQLite | 18 test functions (40 cases with parametrize) |

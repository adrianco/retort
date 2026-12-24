# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.go | CLI flags, HTTP server lifecycle, graceful shutdown | `main`, `run()` |
| handlers.go | HTTP router, route handlers, JSON/validation helpers | `NewHandler()`, `api` |
| store.go | SQLite persistence layer and `Book` model | `NewStore()`, `Store`, `Book`, `ErrNotFound` |
| handlers_test.go | API integration tests via `httptest` | 5 test functions (`TestCRUDLifecycle`, `TestListAndAuthorFilter`, `TestValidation`, `TestRoutingErrors`, `TestHealth`) |

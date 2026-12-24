# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.go | Process entry: reads `DB_PATH`/`ADDR` env, opens store, serves HTTP | `main()` |
| handlers.go | HTTP server, routing, request decode/validation, JSON responses | `Server`, `NewServer()`, `ServeHTTP`, `bookInput`, `validISBN()` |
| store.go | SQLite persistence and the `Book` domain model | `Book`, `Store`, `NewStore()`, `Create/List/Get/Update/Delete`, `ErrNotFound` |
| main_test.go | API integration tests via `httptest` | 7 test functions |

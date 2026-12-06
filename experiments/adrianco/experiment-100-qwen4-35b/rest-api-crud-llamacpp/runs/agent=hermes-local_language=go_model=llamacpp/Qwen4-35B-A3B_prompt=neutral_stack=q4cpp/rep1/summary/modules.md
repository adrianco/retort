# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.go | Entry point: flags/env parsing, DB open, HTTP server lifecycle with graceful shutdown | `main()` |
| server.go | HTTP routing (Go 1.22+ `net/http` patterns) and handlers, JSON/validation helpers | `NewServer()`, `server`, `bookInput` |
| store.go | SQLite storage layer (`database/sql` + `modernc.org/sqlite`) | `Store`, `OpenStore()`, `Create/Get/List/Update/Delete`, `ErrBookNotFound` |
| models.go | `Book` domain type | `Book` |
| api_test.go | HTTP integration tests via `net/http/httptest` | 8 test functions |
| store_test.go | Storage-layer unit tests | 2 test functions |

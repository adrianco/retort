# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.go | Flags, store init, HTTP server bootstrap | `main()` |
| api.go | HTTP router + handlers, JSON helpers, body decode/validate | `Server`, `newServer()`, `Routes()`, `bookRequest` |
| store.go | SQLite persistence: schema, CRUD queries | `Store`, `NewStore()`, `Book`, `List/Get/Create/Update/Delete`, `ErrBookNotFound` |
| api_test.go | HTTP integration tests (httptest server) | 16 test functions (+ table subtests) |
| store_test.go | Storage-layer unit tests | 6 test functions |

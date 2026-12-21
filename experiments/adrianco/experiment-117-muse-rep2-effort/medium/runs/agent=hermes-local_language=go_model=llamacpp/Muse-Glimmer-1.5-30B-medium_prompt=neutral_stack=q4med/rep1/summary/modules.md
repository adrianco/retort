# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.go | Process entry point; reads `PORT`/`BOOKS_DB` env, opens store, serves HTTP | `main()` |
| handlers.go | HTTP router + CRUD handlers, JSON encoding, request decode/validation | `NewHandler()`, `server`, `decodeBook()`, `writeJSON()` |
| store.go | SQLite-backed persistence and the `Book` model | `NewStore()`, `Store`, `Book`, `ErrNotFound` |
| handlers_test.go | HTTP integration + persistence tests | 5 test functions |

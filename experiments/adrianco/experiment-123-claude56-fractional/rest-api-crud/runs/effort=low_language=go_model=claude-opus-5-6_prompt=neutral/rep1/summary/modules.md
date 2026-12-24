# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.go | Command entry: flag parsing, server lifecycle, graceful shutdown | `main`, `run()` |
| handlers.go | HTTP routing, request decoding/validation, JSON responses | `NewHandler()`, `server`, `validate()`, `writeJSON()` |
| store.go | SQLite persistence layer and the `Book` model | `OpenStore()`, `Store`, `Book`, `ErrNotFound` |
| api_test.go | HTTP + persistence integration tests | 6 test functions (`TestHealth`, `TestBookLifecycle`, `TestListAndAuthorFilter`, `TestInvalidBodies`, `TestErrorStatuses`, `TestPersistsAcrossReopen`) |

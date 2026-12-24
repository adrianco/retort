# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.go | Command entry: config parsing, DB open, HTTP server lifecycle with graceful shutdown | `main`, `parseConfig`, `run`, `serve` |
| handlers.go | HTTP routing, CRUD/health handlers, JSON encode/decode, middleware (logging, panic recovery, 404/405) | `newHandler`, `server`, `handleCreateBook`, `handleListBooks`, `handleGetBook`, `handleUpdateBook`, `handleDeleteBook`, `handleHealth` |
| store.go | SQLite persistence layer: schema, CRUD queries, `Book`/`BookInput` types | `Store`, `OpenStore`, `Book`, `BookInput`, `Create`, `Get`, `List`, `Update`, `Delete`, `Ping`, `ErrNotFound` |
| validation.go | Input normalization and validation (required fields, lengths, year, ISBN format) | `BookInput.normalize`, `BookInput.validate`, `FieldErrors`, `validISBNFormat` |
| handlers_test.go | HTTP-level integration tests (httptest) | 12 test functions |
| store_test.go | Store/SQLite tests incl. persistence-across-reopen, concurrency | 7 test functions |
| validation_test.go | Validation and normalization unit tests | 4 test functions |
| main_test.go | Config parsing, server run/shutdown tests | 5 test functions |

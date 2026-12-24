# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.go | Process entry point; env config, HTTP server lifecycle, graceful shutdown | `main`, `run`, `listenAddr` |
| handlers.go | HTTP router, CRUD + health handlers, request decoding/validation, JSON responses, logging/recover middleware | `Server`, `NewServer`, `(*Server).Handler` |
| store.go | SQLite persistence layer; schema, CRUD queries, DSN building | `Store`, `OpenStore`, `ErrNotFound` |
| book.go | Domain model and input validation/normalization | `Book`, `BookInput`, `(BookInput).Validate`, `(*BookInput).Normalize` |
| handlers_test.go | HTTP-level integration tests (health, CRUD, validation, routing, concurrency) | 11 test functions |
| store_test.go | Store-level and validation unit tests (persistence, not-found, id reuse, validate) | 4 test functions |

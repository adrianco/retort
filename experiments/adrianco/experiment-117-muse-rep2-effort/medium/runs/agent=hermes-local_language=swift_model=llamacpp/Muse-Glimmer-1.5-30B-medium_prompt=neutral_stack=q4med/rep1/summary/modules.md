# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| Sources/BookAPI/main.swift | Executable entry point; reads HOST/PORT/DB_PATH, starts server | top-level program |
| Sources/BookAPILib/Book.swift | Domain model, input payload, validation, error types | `Book`, `BookInput`, `ValidationError`, `APIError` |
| Sources/BookAPILib/BookStore.swift | SQLite persistence layer (CRUD + author filter) | `BookStore`, `create/list/get/update/delete` |
| Sources/BookAPILib/HTTPServer.swift | POSIX-socket HTTP server + request router | `HTTPServer`, `BookRouter`, `HTTPRequest`, `HTTPResponse` |
| Tests/BookAPITests/BookAPITests.swift | End-to-end integration tests over a live server | 7 test functions |

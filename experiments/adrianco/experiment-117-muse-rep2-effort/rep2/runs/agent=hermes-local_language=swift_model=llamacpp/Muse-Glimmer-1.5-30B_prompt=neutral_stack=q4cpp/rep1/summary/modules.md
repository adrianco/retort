# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| Sources/BookAPI/main.swift | Executable entry point; reads `PORT`/`BOOKS_DB` env, wires store→router→server | top-level `main` |
| Sources/BookAPILib/Book.swift | `Book` model, `BookInput` payload, input validation | `Book`, `BookInput`, `BookValidation.validate` |
| Sources/BookAPILib/BookStore.swift | Thread-safe SQLite-backed persistence (CRUD) | `BookStore`, `StoreError`, `NSLock.with` |
| Sources/BookAPILib/Router.swift | Transport-independent request→response routing | `BookRouter.handle`, `HTTPResponse` |
| Sources/BookAPILib/HTTPServer.swift | POSIX-socket HTTP/1.1 server adapting the router | `HTTPServer.run` |
| Tests/BookAPITests/BookAPITests.swift | XCTest integration tests against the router | 7 test functions |

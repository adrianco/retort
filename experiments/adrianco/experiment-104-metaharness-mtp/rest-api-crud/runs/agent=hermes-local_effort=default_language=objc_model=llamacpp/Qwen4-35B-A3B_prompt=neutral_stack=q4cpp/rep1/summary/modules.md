# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.m | CLI entry point: parses port/db path, boots store+API+server, handles SIGINT/SIGTERM | `main()` |
| src/HTTPServer.m | BSD-socket HTTP/1.1 server + request/response value types | `HTTPServer`, `HTTPRequest`, `HTTPResponse`, `APIHandler` protocol |
| src/HTTPServer.h | Public interface for the server and HTTP value types | `HTTPServer`, `HTTPRequest`, `HTTPResponse` |
| src/BookAPI.m | Routing and JSON response shaping (implements `APIHandler`) | `BookAPI` (`-handle:`) |
| src/BookAPI.h | Public interface for the API handler | `BookAPI` |
| src/BookStore.m | Thread-safe SQLite-backed CRUD storage | `BookStore` (createBook/allBooks/booksFilteredByAuthor/bookWithId/updateBook/deleteBook) |
| src/BookStore.h | Public interface + error codes for the store | `BookStore`, `BookStoreErrorCode` |
| tests/RunTests.m | XCTest-free unit + integration suite (5 suites, 85 checks) | `main()`, `TestStoreCRUD`, `TestStoreValidation`, `TestStoreAuthorFilter`, `TestAPIRoutingAndValidation`, `TestIntegrationOverHTTP` |

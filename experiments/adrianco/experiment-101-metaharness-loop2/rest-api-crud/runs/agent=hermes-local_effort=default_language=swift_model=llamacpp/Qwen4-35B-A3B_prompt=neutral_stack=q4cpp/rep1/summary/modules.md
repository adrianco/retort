# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| Sources/BookAPI/main.swift | Executable entry point; reads PORT/DB_PATH env, wires store→router→server, runs the run loop | top-level `main` |
| Sources/BookAPIKit/Book.swift | Domain model and request payload | `Book`, `BookInput` |
| Sources/BookAPIKit/BookStore.swift | SQLite-backed repository; serialized CRUD on a private queue | `BookStore`, `BookStoreError` |
| Sources/BookAPIKit/BookRouter.swift | Transport-agnostic routing + input validation | `BookRouter.handle(_:)` |
| Sources/BookAPIKit/HTTPModels.swift | Parsed request / response value types and JSON helpers | `HTTPRequest`, `HTTPResponse` |
| Sources/BookAPIKit/HTTPRequestParser.swift | Minimal HTTP/1.1 request-line + framing parser | `HTTPRequestParser.parse(_:)`, `HTTPParseOutcome` |
| Sources/BookAPIKit/HTTPServer.swift | Network.framework (`NWListener`) HTTP server, one request per connection | `HTTPServer`, `HTTPServerError` |
| Sources/BookAPIKit/APIError.swift | Error enum mapped onto HTTP responses | `APIError` |
| Tests/BookAPITests/BookStoreTests.swift | Store unit tests (in-memory DB) | 7 test functions |
| Tests/BookAPITests/BookRouterTests.swift | Router unit tests (validation, CRUD, status codes) | 19 test functions |
| Tests/BookAPITests/HTTPRequestParserTests.swift | Parser unit tests (framing, query decode) | 7 test functions |
| Tests/BookAPITests/HTTPIntegrationTests.swift | End-to-end tests over a real socket + SQLite file | 3 test functions |

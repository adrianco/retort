# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| Sources/BookAPI/main.swift | Executable entry: arg parsing, server bootstrap, signal handling | `parseArguments`, `installSignalHandlers`, top-level `do` |
| Sources/BookAPIKit/BookRoutes.swift | Route table + handlers, body parsing, input validation | `makeBookRouter(repository:)`, `parseNewBook`, `parseBookUpdate`, `ValidationError` |
| Sources/BookAPIKit/BookRepository.swift | SQLite-backed storage, thread-safe via serial queue | `BookRepository`, `create/list/get/update/delete`, `BookRepositoryError` |
| Sources/BookAPIKit/Book.swift | Domain model + partial-update value type + JSON serialization | `Book`, `BookUpdate`, `UpdateField`, `jsonObject()` |
| Sources/BookAPIKit/HTTPMessage.swift | HTTP request/response model, incremental parser, URI helpers | `HTTPRequest`, `HTTPResponse`, `HTTPParser`, `makeJSONResponse`, `percentDecode` |
| Sources/BookAPIKit/HTTPServer.swift | POSIX-socket HTTP/1.1 server loop | `HTTPServer`, `start()`, `stop()`, `port` |
| Sources/BookAPIKit/Router.swift | Pattern-based router with `{id}` path params + 404/405 | `Router`, `add(_:_:handler:)`, `route(_:)` |
| Tests/BookAPITests/BookAPIServerTests.swift | End-to-end HTTP integration tests | 16 test functions |
| Tests/BookAPITests/BookRepositoryTests.swift | Repository-layer unit tests | 12 test functions |
| Tests/BookAPITests/HTTPParserTests.swift | HTTP parser unit tests | 8 test functions |
| Tests/BookAPITests/HTTPTestClient.swift | Test helper: in-process HTTP client | (helper, no tests) |

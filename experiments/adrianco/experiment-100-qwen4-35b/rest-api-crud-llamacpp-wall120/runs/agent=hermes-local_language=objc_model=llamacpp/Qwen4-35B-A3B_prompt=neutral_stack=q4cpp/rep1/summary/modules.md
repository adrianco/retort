# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| Sources/Book.h/m | Book model + JSON dictionary conversion | `Book`, `-toDictionary` |
| Sources/BookStore.h/m | SQLite persistence, serialized via a GCD serial queue | `BookStore`, `-initWithPath:`, `-insertBookWithTitle:...`, `-allBooks`, `-booksByAuthor:`, `-bookWithIdentifier:`, `-updateBook:error:`, `-deleteBookWithIdentifier:` |
| Sources/BookAPI.h/m | Router: maps requests to store ops, validation, status codes | `BookAPI`, `-registerRoutesOnServer:`, `-handleMethod:path:query:body:` |
| Sources/HTTPServer.h/m | Minimal HTTP/1.1 server on BSD sockets + GCD; route templates, query parsing | `HTTPServer`, `HTTPRequest`, `HTTPResponse`, `-routeMethod:path:handler:`, `-start:`, `-stop` |
| Sources/main.m | CLI entry point (`--port`/`--host`/`--db`), graceful SIGINT/SIGTERM shutdown | `main` |
| Tests/BookAPITests.m | XCTest suite (store, router, end-to-end HTTP) | 14 test methods across `BookStoreTests`, `BookAPITests`, `BookAPIHTTPIntegrationTests` |
| Makefile | build / test / run / clean | `all`, `test`, `run`, `clean` |

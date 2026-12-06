# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.m | CLI entry point: parses `--port`/`--db` (+ env), opens the store, registers routes, runs the server | `main()` |
| src/HTTPServer.h/.m | Dependency-free HTTP/1.1 server on BSD sockets: request parse, query decode, exact + wildcard routing, 404/405, JSON responses | `HTTPServer`, `HTTPRequest`, `HTTPResponse`, `-route:path:handler:`, `-startWithError:`, `-stop` |
| src/BookRouter.h/.m | Endpoint handlers wiring the store to HTTP; id parsing, JSON body parsing, status-code mapping | `BookRouter`, `-registerRoutesOnServer:` |
| src/BookStore.h/.m | SQLite persistence + input validation; thread-safe via `@synchronized` | `BookStore`, `-createBook:error:`, `-updateBook:withId:error:`, `-bookWithId:`, `-booksFilteredByAuthor:`, `-deleteBookWithId:`, `BookStoreErrorCode` |
| tests/BookAPITests.m | 4 unit + 9 integration tests (real server on ephemeral port) with a tiny assertion framework | `main()`, 13 `RUN_TEST` cases |
| Makefile | build / test / run / clean targets (clang + Foundation + libsqlite3) | `all`, `test`, `run`, `clean` |
| README.md | Setup, run, endpoint table, curl examples, design notes | — |

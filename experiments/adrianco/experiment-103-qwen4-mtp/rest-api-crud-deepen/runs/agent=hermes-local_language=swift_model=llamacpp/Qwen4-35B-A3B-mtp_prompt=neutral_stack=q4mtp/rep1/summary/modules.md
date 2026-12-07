# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| Sources/BookAPI/main.swift | Executable entry point; resolves port (CLI arg/`PORT`, default 8080) and DB path (CLI arg/`BOOKS_DB`, default `books.db`), boots store + app + server | top-level `do` block, `resolvePort()`, `resolveDatabasePath()` |
| Sources/BookAPI/HTTPServer.swift | HTTP/1.1 server on raw POSIX sockets: IPv6 dual-stack with IPv4 fallback, poll-based accept loop, per-connection dispatch, request parsing, response writing, percent decoding | `HTTPServer`, `HTTPRequest`, `HTTPResponse`, `HTTPResponse.json(_:_:extraHeaders:)` |
| Sources/BookAPI/BookStore.swift | SQLite persistence (SDK `SQLite3` module); FULLMUTEX connection, prepared statements, bound params, author index | `BookStore`, `Book`, `ColumnValue`, `create`/`list`/`get`/`update`/`delete` |
| Sources/BookAPI/BookAPIApp.swift | Request routing + validation; maps outcomes to JSON responses and status codes | `BookAPIApp`, `handle(_:)` |
| Tests/BookAPITests/BookStoreTests.swift | Unit tests for the persistence layer | 8 test functions |
| Tests/BookAPITests/HTTPIntegrationTests.swift | End-to-end tests booting the real server on an ephemeral port against a temp DB, driven over URLSession | 9 test functions |

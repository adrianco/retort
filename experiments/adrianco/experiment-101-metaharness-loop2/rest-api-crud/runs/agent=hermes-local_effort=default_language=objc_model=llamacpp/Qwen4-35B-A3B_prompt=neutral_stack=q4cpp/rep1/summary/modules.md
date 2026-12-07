# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| Sources/main.m | CLI entry point; parses `--port`/`--db`, wires store→API→server, runs until SIGINT/SIGTERM | `main()` |
| Sources/HTTPServer.m | Hand-rolled BSD-socket HTTP/1.1 server: parses request line, headers, Content-Length body; dispatches to a handler block | `HTTPServer`, `HTTPRequest`, `HTTPResponse` |
| Sources/BookAPI.m | Request router / REST handlers; maps method+path to store operations and JSON responses | `BookAPI`, `-handleRequest:response:` |
| Sources/BookStore.m | SQLite persistence layer; serial-queue-guarded CRUD + author filter | `BookStore`, `-createBook:error:`, `-listBooksFilteredByAuthor:`, `-bookWithId:`, `-updateBook:error:`, `-deleteBookWithId:` |
| Sources/Book.m | Book model; JSON parse/validate and serialize | `Book`, `+bookFromJSONObject:error:`, `-JSONDictionary` |
| Sources/Book.h, BookAPI.h, BookStore.h, HTTPServer.h | Public interfaces for the above | (headers) |
| Tests/BookTests.m | Standalone test runner (no XCTest): validation, store CRUD, live HTTP integration | `TestBookValidation`, `TestBookStore`, `TestHTTPIntegration`, `main()` |

# Architecture Summary

Dependency-free Objective-C REST service (Foundation + BSD sockets + libsqlite3).
No Xcode project, no third-party packages — built via `Makefile`.

## Modules

| Module | Role |
|--------|------|
| `src/main.m` | CLI entry (`--port/--host/--db`), builds the stack, clean SIGINT/SIGTERM shutdown |
| `src/HTTPServer.{h,m}` | HTTP/1.1 server on raw BSD sockets; accepts connections, reads Content-Length bodies, dispatches to a handler block |
| `src/HTTPMessage.{h,m}` | `HTTPRequest`/`HTTPResponse` value types: method/path/query parsing (percent-decoding), JSON body/response helpers, header setters |
| `src/BookAPI.{h,m}` | Routing + request validation; maps `BookStore` errors to HTTP status codes |
| `src/BookStore.{h,m}` | SQLite persistence: prepared statements, `@synchronized` thread-safety, typed `NSError` codes (validation / not-found / storage), LIKE-escaped author filter |
| `src/Book.{h,m}` | Model + `toDictionary` JSON projection |

## Request flow

`HTTPServer` (socket) → handler block → `BookAPI handleRequest:response:` →
route match → `BookStore` query/mutation → `Book toDictionary` → JSON response.

## Routes

`GET /`, `GET /health`, `GET|POST /books`, `GET|PUT|DELETE /books/{id}`.
Create returns 201 + `Location`; delete returns 204; errors are JSON with
400/404/405/500 as appropriate; `Allow` header on 405.

## Tests

`tests/TestHarness.{h,m}` is a tiny CHECK-macro harness. `StoreTests.m`
(7 unit tests: CRUD round-trip, optional fields, required-field validation,
author filter, not-found semantics, persistence across reopen) and `APITests.m`
(8 integration tests driving the real server over an ephemeral port). 15 tests
total; `test_coverage=1.0` (all passed).

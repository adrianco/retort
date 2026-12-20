# Architecture Summary — BookAPI (Swift)

Zero-dependency Swift package (SwiftPM). Split into a library target
(`BookAPILib`), an executable (`BookAPI`), and a test target so routing logic is
testable without sockets.

## Modules

| File | Role |
|------|------|
| `Sources/BookAPILib/Book.swift` | `Book` model (Codable), `BookInput` lenient decoder, `BookValidation` (title/author required, year ≥ 0) |
| `Sources/BookAPILib/BookStore.swift` | Thread-safe SQLite store over `import SQLite3`; serial `DispatchQueue`, prepared statements, parameterised binds |
| `Sources/BookAPILib/Router.swift` | `BookRouter.handle(method:path:query:body:)` → `HTTPResponse`; maps CRUD + `/health` to status codes (200/201/204/400/404/405/500); socket-free |
| `Sources/BookAPILib/HTTPServer.swift` | Raw POSIX-socket HTTP/1.1 server; manual header/Content-Length parsing, dispatches to the router, ephemeral-port support for tests |
| `Sources/BookAPI/main.swift` | Entry point; reads `PORT`/`HOST`/`BOOKS_DB` env vars, starts server |
| `Tests/BookAPITests/BookAPITests.swift` | 7 tests: router CRUD, author filter, validation, persistence-across-instances, and a live end-to-end HTTP test |

## Request flow

socket accept (HTTPServer) → parse request line + headers + body →
`BookRouter.handle` → `BookStore` (SQLite) → `HTTPResponse` JSON → socket write.

## Notable design choices

- **Persistence is real SQLite** (file-backed, `CREATE TABLE IF NOT EXISTS`), not
  in-memory — survives reopen (`testStorePersistsAcrossInstances`).
- **Router is decoupled from transport**, so CRUD is unit-tested directly plus one
  socket-level integration test on an ephemeral port.
- **`?author=` is a case-insensitive substring LIKE match** with `%`/`_`/`\`
  escaping — broader than exact match; documented in README.
- **PUT is a full replace** (title/author required), returning 404 for unknown id.

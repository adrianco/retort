# Architecture Summary — Book API (Objective-C)

A dependency-free REST API for a book collection, built on Foundation +
libsqlite3 + a hand-rolled HTTP/1.1 server on BSD sockets/GCD. Clean layered
design; ~1956 LOC across `Sources/` and `Tests/`.

## Modules

| File | Role |
|------|------|
| `Sources/Book.{h,m}` | Immutable model object + `JSONDictionary` serialization (null for omitted year/isbn). |
| `Sources/BookStore.{h,m}` | SQLite persistence: schema init, prepared statements, `NSLock`-guarded CRUD, field validation, LIKE-wildcard-escaped author filter. |
| `Sources/HTTPServer.{h,m}` | Minimal HTTP/1.1 server: request-line/header/Content-Length parsing, percent-decoded query strings, socket timeouts, clean shutdown. |
| `Sources/BookAPI.{h,m}` | Routing + JSON responses: maps paths/methods to store operations, status codes (201/200/204/400/404/405), `Location`/`Allow` headers. |
| `Sources/main.m` | CLI entry point (`--port`, `--db`), SIGINT/SIGTERM graceful shutdown. |
| `Tests/Tests.m` | 6-suite custom test harness (151 checks): store CRUD, validation, author filtering, file persistence, router-level routing, full HTTP integration over real sockets. |

## Flow

`main` → opens `BookStore` (SQLite) → builds `BookAPI` → starts `HTTPServer`
with a handler block. Per request: `HTTPServer` parses → `BookAPI.routeRequest`
dispatches by path/method → `BookStore` executes a prepared statement →
`BookAPI.sendJSONResponse` serializes the result.

## Layering

`main` → `HTTPServer` (transport) + `BookAPI` (routing) → `BookStore`
(persistence) → `Book` (model). No layer reaches around another; the store is
the only component touching sqlite3, guarded by a single `NSLock`.

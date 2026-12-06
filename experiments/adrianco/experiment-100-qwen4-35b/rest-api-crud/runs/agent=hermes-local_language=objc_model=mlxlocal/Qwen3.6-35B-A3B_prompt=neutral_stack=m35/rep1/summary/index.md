# Architecture Summary

Objective-C REST API for a book collection, built on Foundation + a hand-rolled
BSD-socket HTTP server, persisting to SQLite via the `sqlite3` C API.

## Modules

| File | Role |
|------|------|
| `main.m` | Entry point. Parses optional port arg (default 8080), creates `App`, runs `CFRunLoopRun`. |
| `App.h/.m` | Thin lifecycle wrapper around `Server` (start/stop). |
| `Server.h/.m` | BSD-socket TCP listener. Accept loop on a serial GCD queue; each client handled on a handler queue. Parses the HTTP request line (method, path, `?query`), reads `Content-Length` body, dispatches to `HTTPRequestHandler`, blocks on a semaphore for the callback, writes the HTTP response, closes the socket. |
| `HTTPRequestHandler.h/.m` | Routing + JSON. Maps method+path to CRUD ops on `BookDatabase`, serialises via `NSJSONSerialization`, sets status codes (200/201/204/400/404; 500 for unknown method). |
| `BookDatabase.h/.m` | SQLite data layer. Prepared statements for create/list/get-by-id/list-by-author/update/delete; `open`/`close`/`dropTable`; `books` table with NOT NULL columns. |
| `Book.h/.m` | Model (id/title/author/year/isbn). `NSSecureCoding`, `initWithDictionary:`, `toDictionary`. |
| `tests/book_api_tests.m` | Hand-rolled harness: 7 SQLite unit tests (run in-process) + 8 libcurl HTTP tests (conditional — skip when no server is listening on port 18923). |

## Request flow

socket accept → `Server handleClient:` → parse request line + body →
`HTTPRequestHandler handleRequest:path:query:body:` → method dispatch →
`BookDatabase` CRUD → JSON body + status via callback → `Server` writes response.

## Notable issues (see findings.jsonl)

- **Author filter is unreachable.** `handleGetRequestWithPath:` returns the full
  list for any `/books` path (`HTTPRequestHandler.m:70`) *before* the `?author=`
  block (`HTTPRequestHandler.m:111`), so the HTTP filter is dead code. The DB
  method `getBooksByAuthor:` works and is unit-tested, but it is never invoked
  by the list route.
- **HTTP tests never run the server.** The harness `main` starts no server and
  the Makefile `test` target links only `Book.o` + `BookDatabase.o`, so all 8
  libcurl tests take the "SKIP: Server not running" branch and assert nothing.
  Only the 7 SQLite unit tests actually verify behaviour.

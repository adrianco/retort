# Architecture Summary — Book API (Objective-C)

A dependency-free REST service: Foundation + raw POSIX sockets + `libsqlite3`.
Built with `clang -fobjc-arc` via a hand-written Makefile.

## Modules

| File | Role |
|------|------|
| `main.m` | Entry point. Reads `PORT` (default 8080) and `BOOKS_DB` (default `books.db`) from the environment, opens a `BookStore`, starts a `BookServer`. |
| `BookStore.{h,m}` | Persistence + validation layer over SQLite. Creates the `books` table (`id` autoincrement, `title`/`author` NOT NULL, `year`, `isbn`). CRUD via prepared statements, guarded by an `NSLock`. Input validation in `ValidateBookJSON`. Typed errors (`Validation`/`NotFound`/`Database`). |
| `BookServer.{h,m}` | A blocking single-threaded HTTP/1.1 server. Reads headers to `\r\n\r\n`, then `Content-Length` bytes; parses method/path/query; routes to the store; serialises JSON responses with correct status/reason lines. Rejects chunked transfer-encoding. |
| `Tests.m` | A custom `Check()`-based runner (`main` returns failure count). 16 store-level assertions + 13 live-server HTTP integration assertions against an ephemeral port (18099) on temp databases. |

## Request flow

`accept()` → `handleClient:` reads+parses request → dispatch by path
(`/health`, `/books`, `/books/{id}`) and method → `BookStore` call →
`sendJSONTo:` writes `HTTP/1.1 <status> <reason>` + JSON body + `Connection: close`.

## Notable design choices

- No third-party deps — portable to a bare macOS + CLT toolchain.
- Validation is centralised in the store (`ValidateBookJSON`), so both HTTP and
  direct-store paths enforce the same rules. `year` must be an integer (floats
  and strings rejected); `isbn` must be a string.
- `?author=` is a case-insensitive substring match (`LIKE %x% COLLATE NOCASE`).
- PUT is a full replace (title+author required), documented as such in the README.
- Thread-safety via a single `NSLock` around every DB operation.

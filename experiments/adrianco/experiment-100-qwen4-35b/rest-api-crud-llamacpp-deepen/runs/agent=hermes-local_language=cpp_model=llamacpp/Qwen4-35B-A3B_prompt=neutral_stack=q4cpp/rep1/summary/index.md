# Run Summary

A from-scratch C++17 REST API for a book collection, written with **zero third-party
dependencies beyond SQLite and the standard library**. The model hand-rolled every
layer that a Python/TS stack would get from a framework: a threaded HTTP/1.1 server on
POSIX sockets, a JSON parser/serializer, `{param}` path routing with percent-decoding,
and a mutex-serialized SQLite persistence layer.

See [modules.md](modules.md) and [interfaces.md](interfaces.md).

## Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/json.{h,cpp} | Minimal JSON parser/serializer (scalars, nesting, escapes, `\u`, offset-reporting errors) | `json_parse`, `json_dump`, `Json` |
| src/http_server.{h,cpp} | Threaded HTTP/1.1 server on POSIX sockets; request/header/query parsing, `{param}` routing, 404/405, clean shutdown | `HttpServer`, `route()`, `HttpRequest`, `HttpResponse` |
| src/book_store.{h,cpp} | SQLite persistence (file or `:memory:`), mutex-serialized, prepared statements, validation | `BookStore`, `create/get/list/update/remove`, `validate_book`, `trim` |
| src/book_api.{h,cpp} | Route handlers: POST/GET/PUT/DELETE `/books`, `?author=`, GET `/health`; JSON ↔ Book; status codes | `BookApi::register_routes`, `book_from_json`, `book_to_json` |
| src/main.cpp | Entry point; port/DB via args, `PORT`/`DB_PATH` env, or defaults | `main` |
| tests/test_json.cpp | JSON parser unit tests | `main` (~28 checks) |
| tests/test_book_store.cpp | CRUD, validation, filtering, update-clears-omitted, persistence-across-reopen | `main` (~44 checks) |
| tests/test_http_api.cpp | End-to-end: real server on an ephemeral port driven over raw sockets | `main` (~42 checks) |
| tests/test_util.h | Tiny assertion harness | `CHECK`-style macros |

## Interfaces

HTTP routes:

| Method | Path | Behavior |
|--------|------|----------|
| GET | `/health` | `{"status":"ok"}`, 200 |
| POST | `/books` | Create (title, author required; year, isbn optional) → 201 + `Location` header |
| GET | `/books` | List all; `?author=` case-insensitive filter (`COLLATE NOCASE`) → 200 |
| GET | `/books/{id}` | Single book → 200, or 404; 400 on malformed id |
| PUT | `/books/{id}` | Full update → 200, or 404; omitted optional fields cleared |
| DELETE | `/books/{id}` | Remove → 204, or 404 |

Data schema (`books` table): `id INTEGER PK AUTOINCREMENT, title TEXT NOT NULL,
author TEXT NOT NULL, year INTEGER, isbn TEXT`.

## Control flow

`main` → `BookStore(db_path)` opens/creates SQLite + schema → `BookApi` binds handlers
onto `HttpServer.route(...)` → server accept loop dispatches each request to a handler,
which parses JSON, validates, calls the store under a mutex, and serializes the result.

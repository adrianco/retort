# Architecture Summary — bookstore

> The `run-summary` skill was not registered as invocable in this session; this
> is a hand-written stand-in covering the same ground.

A small REST API for a book collection, **standard library only** (`http.server`
+ `sqlite3`), no third-party runtime dependencies.

## Modules

| Module | Responsibility |
|---|---|
| `bookstore/server.py` | HTTP layer: a `BaseHTTPRequestHandler` subclass with regex-based routing (`ROUTES`), JSON (de)serialisation, status codes, body-size guards, keep-alive correctness, and a single `_dispatch` wired to every verb. `make_server()` binds a `ThreadingHTTPServer` with an injected repository. |
| `bookstore/db.py` | `BookRepository` — thread-safe CRUD over SQLite (single locked connection, works for `:memory:`). Schema auto-created; author index; Unicode-aware `casefold()` for case-insensitive author filter; `created_at`/`updated_at` timestamps; `ping()` for health. |
| `bookstore/validation.py` | `validate_book()` — required `title`/`author`, optional `year` (int/integral-float, range-checked, rejects bool), optional `isbn` (ISBN-10/13 with separators). Returns a cleaned record; raises `ValidationError` with a per-field error map. Supports partial-merge for updates. |
| `bookstore/__main__.py` | `python -m bookstore` entry point → `server.main()` (argparse + `HOST`/`PORT`/`BOOKS_DB` env). |

## Request flow

`do_*` → `_dispatch` → match `ROUTES` → handler → `(status, payload, headers)` →
`_send`. `ValidationError` → 400 with field details; `HTTPError` → its status;
unhandled → 500 and connection closed.

## Routes

`GET /health`, `GET|POST /books`, `GET|PUT|DELETE /books/{id}` (id `\d{1,18}`).
`HEAD` is routed as `GET`; unknown method → 405 with `Allow`.

## Tests

`tests/` — `test_api.py` (24, in-process client against a live ephemeral server),
`test_db.py` (4), `test_validation.py` (12). 40 test functions, 0 skips.

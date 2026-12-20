# Architecture summary

A single-file WSGI book-collection JSON API on the Python standard library only
(`wsgiref`, `sqlite3`, `json`, `http`). No third-party dependencies.

## Modules

| File | Role |
|------|------|
| `app.py` | The whole service: request parsing, routing, persistence, WSGI app factory, dev server entrypoint. |
| `test_app.py` | Four `unittest` integration tests driving the WSGI callable directly. |
| `README.md` | Setup, run, and curl example documentation. |

## Interfaces (`app.py`)

- `read_book(env)` — parses/validates the JSON request body; enforces
  `application/json`, 1 MiB cap, non-empty `title`/`author`, optional
  int `year` / str `isbn`. Raises `ValueError` on any violation.
- `dispatch(db, env)` — pure router returning `(status, body, headers)`.
  Handles `/health` and `/books(/{id})?` with a `re.fullmatch`, method
  allow-lists (405 + `Allow` header), id-range guard, and the five CRUD ops.
- `create_app(database)` — creates the `books` table once, returns a WSGI
  `application` closure that opens a per-request `sqlite3` connection,
  translates `ValueError`→400 and `sqlite3.Error`→500, and JSON-encodes the body.

## Request flow

`application(env)` → open connection (Row factory) → `with connection:` (txn) →
`dispatch()` (or `read_book()` for write bodies) → serialize JSON + set
`Content-Type`/`Content-Length` → `start_response`. Errors are caught at the
closure boundary and mapped to 400/500. Connection always closed in `finally`.

## Persistence

SQLite table `books(id PK AUTOINCREMENT, title NOT NULL, author NOT NULL,
year INTEGER, isbn TEXT)`. One connection per request; writes wrapped in the
connection context manager for automatic commit/rollback.

> Generated inline by evaluate-run (the `run-summary` skill was not invoked as a
> separate agent for this tiny single-file codebase).

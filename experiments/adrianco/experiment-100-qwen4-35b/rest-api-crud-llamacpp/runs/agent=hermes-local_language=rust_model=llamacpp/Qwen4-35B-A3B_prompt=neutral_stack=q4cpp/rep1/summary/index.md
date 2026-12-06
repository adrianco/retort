# Architecture Summary — book-api

> The `run-summary` skill was not invocable in this session; this is a concise
> hand-written substitute covering modules, interfaces, and request flow.

## Overview

A small Rust REST service (axum 0.8 + rusqlite/SQLite + tokio) for a book
collection. Split into a library crate (exercised in-process by integration
tests) and a thin binary that boots the HTTP server.

## Modules

| File | Responsibility |
|------|----------------|
| `src/main.rs` | Binary entrypoint. Reads `DATABASE_PATH`/`PORT` env vars, opens the repo, builds the router, binds a TCP listener, serves. |
| `src/lib.rs` | Library root. Declares modules, defines `AppState = Arc<BookRepo>`, exposes `create_repo(db_path)` and `app(state) -> Router`. |
| `src/handlers.rs` | Router construction and the six route handlers (`health`, `create_book`, `list_books`, `get_book`, `update_book`, `delete_book`). `ListQuery` holds the `?author=` param. |
| `src/db.rs` | `BookRepo` — a single `Connection` behind a `tokio::sync::Mutex`; async CRUD methods with bound parameters (no SQL interpolation). Creates the `books` table on open. |
| `src/models.rs` | `Book` (stored/returned), `BookInput` (all-optional deserialize payload), `NewBook` (validated). |
| `src/validation.rs` | `validate_and_build` — trims and requires non-empty `title`/`author`; normalizes blank `isbn` to `None`. |
| `src/error.rs` | `ApiError` enum (`BadRequest`/`NotFound`/`Internal`) with `IntoResponse` → JSON `{error}` and status; `From<rusqlite::Error>` → 500. |
| `tests/api.rs` | 7 in-process integration tests over an isolated `:memory:` DB via `tower::oneshot`. |

## Request flow

`main`/`test_app` → `app(state)` → `handlers::router` wires routes with
`.with_state(Arc<BookRepo>)`. A request hits a handler, which runs
`validate_and_build` (for create/update), calls the async `BookRepo` method,
and maps the result to a typed `Response`. Errors propagate as `ApiError`,
rendered to the right status + JSON body by its `IntoResponse` impl.

## Interfaces

- HTTP: `POST /books`, `GET /books[?author=]`, `GET|PUT|DELETE /books/{id}`, `GET /health`.
- Storage: SQLite `books(id PK AUTOINCREMENT, title NOT NULL, author NOT NULL, year, isbn)`.
- Status codes: 201 create, 200 list/get/update, 204 delete, 400 validation, 404 missing, 500 db error.

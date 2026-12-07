# Codebase Summary: books-api (Rust / axum / SQLite)

A small REST service for a book collection. ~650 LOC across 5 source files, cleanly
layered: domain → storage → HTTP → entry point.

## Modules

| File | Role | Key symbols |
|------|------|-------------|
| `src/book.rs` | Domain types + input validation | `Book`, `BookInput`, `NewBook`, `BookInput::validate`, `normalise_isbn`, `required` |
| `src/db.rs` | SQLite persistence (rusqlite, bundled) | `Store` (`open`, `in_memory`, `create`, `get`, `list`, `update`, `delete`), `DbError`, `row_to_book` |
| `src/lib.rs` | HTTP router + handlers | `app`, `ApiError`, `health`, `create_book`, `list_books`, `get_book`, `update_book`, `delete_book` |
| `src/main.rs` | Server entry point | `main` (binds `PORT`, opens `BOOKS_DB`, serves) |
| `tests/api.rs` | HTTP integration tests via `tower::ServiceExt::oneshot` | 8 `#[tokio::test]` cases |

## Interfaces / flow

- `main` reads `PORT` (default 3000) and `BOOKS_DB` (default `books.db`), opens a
  `Store`, and serves `app(store)` over axum.
- `app` wires routes: `/health`, `/books` (GET list + POST create),
  `/books/{id}` (GET + PUT + DELETE). State is `Arc<Mutex<Store>>`.
- Request flow: body → `parse_body` (JSON rejection → 400) → `BookInput::validate`
  (collects all errors, trims, normalises ISBN) → `Store` method → `Book` JSON.
- Error mapping: `DbError` → `ApiError` → HTTP status
  (NotFound→404, Conflict→409, Sqlite→500; validation→400).

## Data model

SQLite table `books(id PK AUTOINCREMENT, title NOT NULL, author NOT NULL, year,
isbn UNIQUE)`. ISBN uniqueness enforced at the DB layer and surfaced as 409.

## Notes

README documents a deliberate concurrency trade-off (single `Mutex`-guarded
connection; suggests `spawn_blocking`/pool for heavier load). Validation returns
every problem at once rather than the first.

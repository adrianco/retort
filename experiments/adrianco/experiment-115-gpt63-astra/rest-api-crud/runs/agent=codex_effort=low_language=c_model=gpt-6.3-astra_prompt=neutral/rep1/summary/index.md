# Codebase summary — rest-api-crud (C / codex / gpt-6.3-astra)

> `run-summary` skill is not available as a Skill tool in this session; this is a hand-written equivalent.

## Modules

| File | LOC | Role |
|------|-----|------|
| `books.c` | 213 | Entire service: HTTP daemon, routing, SQLite persistence, JSON (de)serialization, validation |
| `test_books.py` | 76 | Integration tests driving a `-DTEST_SOCKET` build over a Unix socketpair |
| `Makefile` | 9 | Build (`books`), test (`books_test` + `python3 -m unittest`), clean |
| `README.md` | 42 | Dependencies, setup for macOS/Debian, run + curl examples |

## Architecture

Single-file C service built on three libraries:
- **libmicrohttpd** — embedded HTTP server (`MHD_start_daemon`, internal polling thread).
- **sqlite3** — persistence; table `books(id PK AUTOINCREMENT, title NOT NULL, author NOT NULL, year INTEGER, isbn TEXT)`.
- **json-c** — strict JSON parsing (`JSON_TOKENER_STRICT | VALIDATE_UTF8`) and response serialization.

## Request flow

`handle()` (MHD callback) accumulates the body into a fixed 64 KiB `Request` buffer (over-size → 413),
then dispatches to `route()`. `route()` parses `/health`, `/books`, and `/books/{id}` (numeric id via
`strtoll` with full error checking), selects a single SQL statement per method, and uses SQLite
`RETURNING *` so create/update/delete all echo the affected row as JSON. `read_book()` maps columns to a
JSON object by column name; NULL columns become JSON null. List queries use
`WHERE ?1 IS NULL OR author=?1` so the optional `?author=` filter is one prepared statement.

## Notable design points

- `bind_book()` validates title/author (non-blank strings), optional integer year, optional string isbn
  before any write; invalid → 400 with a descriptive message.
- Graceful shutdown via `SIGINT`/`SIGTERM` handler.
- Test build injects a pre-connected fd through `MHD_add_connection`, so tests need no TCP port and run
  against the exact production code path.

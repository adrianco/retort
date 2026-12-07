# Architecture Summary

*(Written inline; the `run-summary` skill is not exposed to this session's Skill tool.)*

Standard Erlang/OTP + Cowboy application, cleanly layered.

## Modules

| Module | Role |
|--------|------|
| `book_api_app` | OTP application entry; compiles the Cowboy router (`/health`, `/books`, `/books/:id`), starts `cowboy:start_clear` on configurable port, boots the supervision tree. |
| `book_api_sup` | `one_for_one` supervisor owning the single `book_store` worker. |
| `book_store` | `gen_server` owning one `esqlite3` SQLite connection; all DB access serialised through it. Creates the `books` schema on init; exposes `insert/get/list/update/delete/ping`. |
| `book_validation` | Pure validation of request payloads — title/author required, year/isbn optional with range/ISBN checks; returns normalised attrs or a list of error binaries. |
| `book_http` | Shared helpers: JSON reply, error reply, body read+decode, book→JSON (null handling). |
| `book_books_handler` | `/books` — GET (list, optional `?author=`) and POST (create → 201 + Location). |
| `book_item_handler` | `/books/{id}` — GET/PUT/DELETE with id parsing (non-numeric → 404). |
| `book_health_handler` | `/health` — pings DB, 200/503. |

## Request flow

Cowboy router → per-route handler `init/2` → dispatch on method → `book_validation` (writes) → `book_store` gen_server call → `book_http` JSON reply.

## Data / persistence

SQLite via `esqlite3`, single serialising process, `AUTOINCREMENT` id, nullable `year`/`isbn`. In-memory (`:memory:`) used for tests. `rebar.config` carries a macOS-only esqlite link-flag override so the NIF links on recent toolchains.

## Tests

- `book_validation_tests` — 6 EUnit unit tests over validation edge cases.
- `book_api_integration_tests` — `{setup,...}` generator starting the full app on an ephemeral port with `:memory:` DB, exercising health, full CRUD, author filter, validation (422/400), and 404/405 over real HTTP.

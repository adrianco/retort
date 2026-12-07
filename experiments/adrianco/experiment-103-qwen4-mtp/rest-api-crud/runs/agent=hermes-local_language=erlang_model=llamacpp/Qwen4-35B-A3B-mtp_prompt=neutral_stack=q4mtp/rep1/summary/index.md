# Architecture summary — books_api (Erlang/OTP)

A small, idiomatic Erlang/OTP application implementing a book-collection REST API
on Cowboy, with Mnesia (OTP's built-in embedded DB) for persistence.

## Modules

| Module | Role |
|--------|------|
| `books_api_app` | OTP `application` behaviour. Reads `port`/`storage_dir` env, initialises the store, starts the supervisor. |
| `books_api_sup` | `supervisor`. Compiles the Cowboy router (`/[...]` catch-all → `books_handler`) and starts the `cowboy:start_clear` listener. `one_for_all`. |
| `books_handler` | `cowboy_handler`. All routing + HTTP-status/JSON decisions: parses method+path, dispatches to health/collection/item handlers, maps store errors to 404/400/500. |
| `books_store` | Mnesia-backed CRUD + validation. Maps with binary keys (json:decode shape); integer IDs via an ETS counter resynced to the max stored key on restart. |

## Request flow

HTTP → ranch/cowboy listener → `books_handler:init/2` → `dispatch/3` →
`route/1` (path → `health | books | {book,Id} | unknown`) → per-method handler →
`books_store` transaction → JSON reply via `json:encode`.

## Persistence

Mnesia `disc_copies` table `books` (record `#book{id,title,author,year,isbn}`),
bootstrapped with an on-disk schema under `storage_dir`. ID allocation is a
named ETS counter; `resync_counter/0` lifts it past the highest key after a
disc-copies reload so IDs are never reused.

## Tests

- `books_store_tests` — 7 unit tests (validation, CRUD, sequential IDs, author filter, update/delete).
- `books_api_http_tests` — 9 end-to-end tests over real HTTP (httpc) against an ephemeral-port Cowboy server (health, create/fetch, invalid input, list, author filter, 404, update, delete, unknown routes/methods).

All 16 tests pass (`test_coverage=1.0`); build is clean under `warnings_as_errors`.

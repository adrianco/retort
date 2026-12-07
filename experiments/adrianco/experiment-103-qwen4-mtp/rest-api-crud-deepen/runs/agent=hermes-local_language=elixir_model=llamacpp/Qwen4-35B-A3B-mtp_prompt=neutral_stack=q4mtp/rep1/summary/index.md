# Architecture Summary — Books API (Elixir)

> Generated inline by `evaluate-run` (the `run-summary` skill was not available in
> this harness; see evaluation.md § Architecture).

## Stack

Plug.Router on Bandit · SQLite via `exqlite` · JSON via `Jason`. Four deps
(`mix.exs`): plug 1.20, bandit 1.15, exqlite 0.43, jason 1.4.

## Modules

| Module | File | Responsibility |
|--------|------|----------------|
| `BooksAPI.Application` | `lib/books_api/application.ex` | OTP app; supervises `Repo` + Bandit. `start_servers: false` in test so each test boots ephemeral resources. Config via `PORT` / `BOOKS_API_DB`. |
| `BooksAPI.Repo` | `lib/books_api/repo.ex` | GenServer wrapping one `Exqlite.Sqlite3` connection; serializes all SQL. `insert` does INSERT + `last_insert_rowid` atomically in one call. `safe_bind/2` converts bind errors to tagged tuples. Schema created in `init/1`. |
| `BooksAPI.Books` | `lib/books_api/books.ex` | CRUD + validation. Tagged tuples `{:ok, _}` / `{:error, {:invalid, msg}}` / `{:error, :not_found}`. `?author=` filter is case-insensitive substring with `%`/`_`/`\` escaped for LIKE. PUT merges: omitted key keeps stored value, explicit null clears. year/isbn coercion. |
| `BooksAPI.Router` | `lib/books_api/router.ex` | All 6 endpoints + `/health` + JSON catch-all 404. Status codes 201/200/204/400/404/413/500. Request-body size capped at 16 MB → 413. |

## Request flow

HTTP → `Router` (parse query params, match route) → `Books` (validate, coerce) →
`Repo` (serialized SQLite) → back up as tagged tuple → JSON response with status.

## Test layers

- `test/books_test.exs` (29) — unit tests of the `Books` module: validation,
  filtering, LIKE-wildcard escaping, CRUD, coercion.
- `test/router_test.exs` (23) — router integration via `Plug.Test`: every endpoint,
  status codes, content type, unmatched routes.
- `test/http_test.exs` (2) — end-to-end over real TCP sockets against a live Bandit
  server, with a dependency-free HTTP/1.0 client.

54 tests, 0 skipped (`test_coverage=1.0` in scores.json ⇒ build + all tests pass).

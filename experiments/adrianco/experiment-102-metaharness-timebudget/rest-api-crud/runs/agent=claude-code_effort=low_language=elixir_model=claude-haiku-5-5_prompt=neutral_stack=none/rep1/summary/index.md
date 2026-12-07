# Architecture Summary — book_api (Elixir / Plug / Ecto-SQLite3)

A small, idiomatic Elixir REST service. ~244 LOC of `lib`, ~176 LOC of tests.

## Modules

| Module | File | Responsibility |
|--------|------|----------------|
| `BookApi.Application` | `lib/book_api/application.ex` | OTP app: starts `Repo` and (outside `:test`) a `Plug.Cowboy` HTTP listener. Listener is gated by `:start_server` config so tests call the router directly. |
| `BookApi.Router` | `lib/book_api/router.ex` | `Plug.Router` HTTP layer. Routes `/health` and CRUD `/books`. JSON encode/decode, error rendering, status-code mapping. |
| `BookApi.Books` | `lib/book_api/books.ex` | Context/business layer: `create/list/get/update/delete`, author filter, id parsing. Only layer that touches `Repo`. |
| `BookApi.Books.Book` | `lib/book_api/books/book.ex` | Ecto schema + changeset: required title/author, trimming, year range, ISBN normalization/format, unique ISBN. `@derive Jason.Encoder`. |
| `BookApi.Repo` | `lib/book_api/repo.ex` | Ecto repo on `Ecto.Adapters.SQLite3`. |

## Flow

HTTP request → `Router` (match/dispatch) → `read_json` → `Books` context → `Book.changeset` validation → `Repo` (SQLite) → JSON response with mapped status code.

Layering is clean: Router → Books → Repo; the schema owns validation. Error handling is centralized in `render_error/2`, distinguishing invalid JSON (400), not-found (404), validation (422), and unique-constraint (409).

## Persistence

SQLite via `ecto_sqlite3`; migration `priv/repo/migrations/20261206000000_create_books.exs` creates `books` with NOT NULL title/author and a unique index on `isbn` (nulls distinct, so ISBN is optional).

## Tests

`test/book_api/books_test.exs` (context/validation, 7 tests) and `test/book_api/router_test.exs` (HTTP end-to-end, 10 tests) — 17 total, 0 skipped. `mix test` alias auto-creates/migrates the test DB.

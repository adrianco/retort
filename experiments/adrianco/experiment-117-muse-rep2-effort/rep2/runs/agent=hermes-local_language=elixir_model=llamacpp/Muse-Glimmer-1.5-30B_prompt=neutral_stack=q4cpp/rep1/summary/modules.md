# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| lib/books_api.ex | Top-level module / moduledoc | `BooksApi` |
| lib/books_api/application.ex | OTP application: supervises Repo + Bandit HTTP | `start/2` |
| lib/books_api/repo.ex | Single-connection SQLite (Exqlite) GenServer; all SQL serialized | `start_link/1`, `reset/0`, `all/0`, `by_author/1`, `get/1`, `insert/4`, `update/5`, `delete/1` |
| lib/books_api/books.ex | Validation + CRUD domain layer over Repo | `create/1`, `list/1`, `get/1`, `update/2`, `delete/1` |
| lib/books_api/router.ex | Plug.Router HTTP endpoints, JSON encoding, status codes | `BooksApi.Router` (plug) |
| config/config.exs | Port / DB path / test-mode config from env | — |
| test/test_helper.exs | ExUnit bootstrap | — |
| test/books_test.exs | Domain-layer unit tests | 8 test functions |
| test/router_test.exs | Router tests via `Plug.Test` | 7 test functions |
| test/http_test.exs | End-to-end lifecycle over real HTTP (Bandit + :httpc) | 1 test function |

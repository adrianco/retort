# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| lib/books_api/router.ex | Plug.Router HTTP routing, JSON encoding, status codes | `BooksAPI.Router` (match/dispatch) |
| lib/books_api/books.ex | Validation + CRUD orchestration, delegates storage to Repo | `create/2`, `list/1`, `list_by_author/2`, `get/2`, `update/3`, `delete/2` |
| lib/books_api/repo.ex | GenServer over a single Exqlite.Sqlite3 connection; all SQL serialized | `start_link/1`, `all/1`, `by_author/2`, `get/2`, `insert/2`, `update/3`, `delete/2` |
| lib/books_api/application.ex | OTP application: supervises Repo + Bandit HTTP server | `start/2` |
| lib/books_api.ex | (top-level module file) | — |
| config/config.exs | Port / DB path / start_http config; test env disables HTTP | — |
| mix.exs | Project + deps (plug, bandit, exqlite, jason) | `BooksAPI.MixProject` |
| test/books_test.exs | Unit tests for validation + CRUD via Books/Repo | 6 test functions |
| test/router_test.exs | Plug.Test router tests | 6 test functions |
| test/http_test.exs | Raw :gen_tcp end-to-end HTTP lifecycle against real Bandit | 1 test function |
| test/test_helper.exs | ExUnit bootstrap | — |

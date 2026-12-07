# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| lib/books_api/application.ex | OTP application: supervises Repo and (outside test env) Bandit HTTP server | `BooksAPI.Application.start/2` |
| lib/books_api/router.ex | Plug.Router HTTP interface; JSON responses, status-code mapping | routes `GET /health`, `POST/GET /books`, `GET/PUT/DELETE /books/:id` |
| lib/books_api/books.ex | Domain layer: input validation + CRUD, PUT merge semantics | `create_book/1`, `update_book/2`, `list_books/0`, `list_books_by_author/1`, `get_book/1`, `delete_book/1` |
| lib/books_api/repo.ex | SQLite persistence via exqlite; single GenServer owning one connection | `BooksAPI.Repo` GenServer, `insert_book/1`, `update_book/2`, `get_book/1`, `delete_book/1`, `search_books_by_author/1`, `reset/0` |
| config/config.exs | App config (db path, port, start_http flag) | (config) |
| mix.exs | Mix project + deps (plug, bandit, exqlite, jason) | `BooksAPI.MixProject` |
| test/books_test.exs | Domain-layer unit tests (validation, CRUD, merge, filter escaping) | 18 tests |
| test/router_test.exs | Plug.Test router tests | 17 tests |
| test/http_test.exs | Raw-socket end-to-end HTTP tests against a live Bandit instance | 3 tests |
| test/test_helper.exs | ExUnit bootstrap | `ExUnit.start()` |

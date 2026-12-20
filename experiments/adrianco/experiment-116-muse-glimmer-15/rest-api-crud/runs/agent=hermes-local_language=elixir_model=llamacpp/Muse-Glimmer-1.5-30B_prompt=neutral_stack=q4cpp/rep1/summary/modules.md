# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| lib/books_api/application.ex | OTP application: supervises Repo + Bandit HTTP server | `BooksApi.Application.start/2` |
| lib/books_api/router.ex | Plug.Router: all HTTP routes, JSON encoding, status codes | `BooksApi.Router` (use Plug.Router) |
| lib/books_api/books.ex | Domain/context: CRUD + validation + author filter | `list_books/1`, `get_book/1`, `create_book/1`, `update_book/2`, `delete_book/1` |
| lib/books_api/repo.ex | Single-connection Exqlite (SQLite) GenServer, table DDL | `BooksApi.Repo.start_link/1`, `query/2`, `execute/2`, `insert/2` |
| config/config.exs | PORT / BOOKS_API_DB env config; test env uses port 0 | (config) |
| mix.exs | Mix project + deps (plug, bandit, exqlite, jason) | `BooksApi.MixProject` |
| test/books_api_test.exs | Integration + unit tests (5 tests) | 5 test functions |
| test/test_helper.exs | ExUnit bootstrap | `ExUnit.start()` |

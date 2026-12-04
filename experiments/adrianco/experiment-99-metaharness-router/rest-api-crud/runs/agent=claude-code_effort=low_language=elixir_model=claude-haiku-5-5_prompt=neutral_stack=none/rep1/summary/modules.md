# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| lib/book_api/application.ex | OTP application: supervises the Store and the Bandit HTTP listener | `start/2` |
| lib/book_api/router.ex | Plug HTTP router, route handlers, JSON encoding, status codes | `BookApi.Router` (Plug) |
| lib/book_api/store.ex | SQLite-backed GenServer storage; serializes all reads/writes | `create/2`, `list/2`, `get/2`, `update/3`, `delete/2`, `ping/1`, `clear/1` |
| lib/book_api/book.ex | Book map shape and pure input validation/casting | `build/1`, `apply_params/2`, `empty/0` |
| mix.exs | Mix project + deps (plug, bandit, jason, exqlite) | `project/0`, `application/0` |
| config/config.exs | Runtime config (port, database path) | — |
| test/book_api/router_test.exs | HTTP endpoint integration tests (Plug.Test) | 9 test functions |
| test/book_api/store_test.exs | Storage-layer unit tests (in-memory DB) | 7 test functions |
| test/test_helper.exs | ExUnit bootstrap | — |

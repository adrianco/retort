# Summary: elixir · llamacpp/Qwen4-35B-A3B-mtp · neutral/q4mtp · rep 1

- **Shape:** Elixir Plug + Bandit REST API with SQLite (exqlite) persistence behind a single GenServer.
- **Structure:** 4 lib modules + config, 3 test files (38 tests), README.
- **Interfaces:** 6 HTTP routes (+ catch-all 404) over a single `books` table.
- **Notable:** Parameterized SQL throughout with escaped LIKE metacharacters on the `?author=` filter; GenServer-serialized DB access; HTTP disabled in test env; one end-to-end test suite drives a live Bandit instance over a raw socket. Clean, idiomatic, defensive — no shortcuts observed.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

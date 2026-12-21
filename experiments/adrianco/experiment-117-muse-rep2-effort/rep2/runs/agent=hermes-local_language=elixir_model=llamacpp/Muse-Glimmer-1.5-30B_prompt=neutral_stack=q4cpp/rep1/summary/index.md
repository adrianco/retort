# Summary: elixir · Muse-Glimmer-1.5-30B · hermes-local · rep 1

- **Shape:** Elixir Plug.Router + Bandit REST API with a single-connection Exqlite/SQLite GenServer store
- **Structure:** 5 source modules + 1 config, 3 test files (16 tests)
- **Interfaces:** 6 declared HTTP routes (+ a 404 fallback), `books` SQLite table, `BooksApi.Books` domain API
- **Notable:** cleanly layered (Router → Books validation → Repo); serializes all SQL through one GenServer for atomic insert+rowid; case-insensitive `LIKE` filter with `ESCAPE`; three test tiers including a real-HTTP end-to-end lifecycle on a free port

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

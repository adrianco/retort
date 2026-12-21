# Summary: typescript · hermes-local · Muse-Glimmer-1.5-30B-medium · q4med · rep 1

- **Shape:** Express 5 REST CRUD API with SQLite persistence via Node's built-in `node:sqlite` (no native deps), strict TypeScript.
- **Structure:** 3 source modules (app / store / server) + 1 test file.
- **Interfaces:** 6 HTTP routes (+ fallback 404 + error middleware) / 0 CLI commands / `createApp` + `SqliteBookStore` exported.
- **Notable:** Clean store/app separation enables dependency-injected `:memory:` DB in tests; LIKE wildcard escaping in the author filter; partial-update PUT; JSON error bodies for malformed input and unknown routes.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

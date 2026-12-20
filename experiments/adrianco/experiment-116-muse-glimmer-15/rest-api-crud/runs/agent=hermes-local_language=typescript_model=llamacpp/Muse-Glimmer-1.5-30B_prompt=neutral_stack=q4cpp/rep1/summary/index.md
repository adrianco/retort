# Summary: hermes-local · typescript · llamacpp/Muse-Glimmer-1.5-30B · neutral · q4cpp · rep 1

- **Shape:** Express 5 REST API in TypeScript, persisted with Node's built-in `node:sqlite` (zero native deps).
- **Structure:** 3 source modules (`index`, `app`, `store`) + 1 integration test file.
- **Interfaces:** 6 HTTP routes (health + full books CRUD with `?author=` filter) / 0 CLI / `BookStore` + `createApp` exported.
- **Notable:** Clean layering (store/app/entry split), parameterised SQL with escaped `LIKE`, dedicated JSON-parse and fallback error middleware, graceful shutdown, and 8 integration tests over a live server. No deviations from spec.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

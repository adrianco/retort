# Summary: Qwen4-35B-A3B-mtp · typescript · q4mtp · rep 1

- **Shape:** TypeScript + Express 5 REST API over Node's built-in `node:sqlite` (synchronous, zero native dependencies).
- **Structure:** 3 source modules (`store.ts`, `app.ts`, `server.ts`) + 1 test file (19 integration tests).
- **Interfaces:** 6 HTTP routes (health + full CRUD) plus a `?author=` filter; `BookStore` persistence class and `createApp(store)` factory exported.
- **Notable:** Dependency-injected store so tests run against a fresh `:memory:` DB; LIKE-wildcard escaping on the author filter; central JSON error handler maps body-parser failures to 4xx. Clean separation of persistence / routing / entry point.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

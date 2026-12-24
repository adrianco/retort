# Summary: effort=xhigh_language=typescript_model=claude-opus-5-6_prompt=neutral · rep 1

- **Shape:** Express 5 (TypeScript, ESM, native `.ts` execution) REST API backed by Node's built-in `node:sqlite` — no ORM, no native add-on.
- **Structure:** 4 source modules (server / app / repository / validation) + 2 test files.
- **Interfaces:** 6 HTTP routes (+ catch-all 404), 1 SQLite table, 3 exported library surfaces.
- **Notable:** cleanly layered (entry / routing / storage / validation); parameterized SQL with an injection test; Unicode-aware case-insensitive author filter via a custom `fold()` SQL function; whole-object PUT semantics; graceful shutdown; single centralized JSON error handler that masks 5xx internals.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

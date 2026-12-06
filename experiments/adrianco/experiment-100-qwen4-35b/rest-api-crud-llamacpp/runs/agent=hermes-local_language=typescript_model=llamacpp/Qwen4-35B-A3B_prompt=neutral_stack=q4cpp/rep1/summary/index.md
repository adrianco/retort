# Summary: agent=hermes-local language=typescript model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 1

- **Shape:** Express (TypeScript) REST API with better-sqlite3 persistence, layered into app/router/repository/db.
- **Structure:** 6 source modules, 2 test files (19 integration tests via Jest + supertest).
- **Interfaces:** 6 declared HTTP routes (health + full CRUD, with `?author=` filter) plus a 404 fallback; one `books` SQLite table; 5 exported repository functions.
- **Notable:** Clean separation of concerns, dependency-injectable DB for tests, parameterized SQL, explicit error/404 middleware. Author filter is a `LIKE` substring match, not exact. All 19 tests pass; coverage 55.8%.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

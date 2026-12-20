# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| api.ts | HTTP server, route handlers, SQLite schema, input validation | `createApi(path)`, `readBook()` (internal) |
| server.ts | Process entry point — binds `createApi` to a port | top-level `createApi(...).listen(port)` |
| api.test.ts | In-process integration tests against the HTTP handler | 4 `node:test` tests |

# Architecture Summary

> `run-summary` skill not invocable in this session; concise summary produced inline.

## Modules

| File | LOC | Role |
|------|-----|------|
| `src/app.ts` | 69 | App factory `createApp(dbPath)`: schema bootstrap, validation, all routes, error middleware. |
| `src/server.ts` | 3 | Entry point: reads `PORT`/`DB_PATH` env, calls `createApp().listen()`. |
| `src/app.test.ts` | 48 | 5 `node:test` integration tests driving a real `listen(0)` server over `fetch`. |

## Interfaces

- `createApp(dbPath = ":memory:") => express.Express` — the single public surface. Tests use the in-memory default; `server.ts` passes a file path.
- Persistence: Node's built-in `node:sqlite` (`DatabaseSync`), table `books(id PK AUTOINCREMENT, title NOT NULL, author NOT NULL, year, isbn)`.

## Flow

`server.ts` → `createApp(DB_PATH)` → express app with `express.json()` body parsing →
routes (`/health`, CRUD on `/books`) → shared `validate()` + `getId()` helpers → prepared
SQL statements against SQLite → JSON responses. A trailing error middleware maps JSON-parse
failures to 400 and anything else to 500.

Design is a single-file app factory with no layering (no separate repository/service modules),
appropriate for the task's scale. Testability is good: the factory + ephemeral port + in-memory DB
make each test hermetic.

# Run summary — rust / axum + sqlx (SQLite)

The `run-summary` skill was not invoked as a sub-skill. This is a short summary written in its place.

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.rs | Binary: loads .env, opens the pool, serves on 0.0.0.0:8080 | `main` |
| src/lib.rs | Crate root, re-exports modules for integration tests | `models`, `db`, `routes`, `errors` |
| src/routes.rs | axum Router and the 6 handlers (health + 5 CRUD) | `create_router(DbPool)` |
| src/db.rs | Pool creation and a `CREATE TABLE IF NOT EXISTS` migration | `create_pool`, `migrate`, `DbPool = Arc<SqlitePool>` |
| src/models.rs | `Book` (FromRow/Serialize), Create/Update request DTOs (all fields Option) | `Book`, `CreateBookRequest`, `UpdateBookRequest` |
| src/errors.rs | `AppError` → JSON `{"error":...}` with 404/400/500 | `AppError` |
| tests/api_tests.rs | 14 tokio integration tests via `tower::ServiceExt::oneshot` against `sqlite::memory:` | `setup`, `make_request` |

Flow: request → axum extractor (Json/Path/Query) → handler validates title/author → compile-time-checked `sqlx::query_as!` → JSON response or `AppError`.

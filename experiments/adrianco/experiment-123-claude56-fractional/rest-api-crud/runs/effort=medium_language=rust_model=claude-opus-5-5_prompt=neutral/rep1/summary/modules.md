# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/lib.rs | Library crate: router, handlers, SQLite repo, validation, error type | `app()`, `Db`, `Book`, `BookInput`, `ValidBook`, `ApiError` |
| src/main.rs | Binary entry: opens DB, binds TCP, serves `app()` | `main()` |
| tests/api.rs | HTTP integration tests via `tower::oneshot` against an in-memory DB | 8 `#[tokio::test]` functions |

(Unit tests also live inline in `src/lib.rs` under `mod tests` — 3 `#[test]` functions.)

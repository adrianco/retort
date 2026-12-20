# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.rs | Entire MCP server: CSV loader, normalization, query engine, JSON-RPC stdio loop, tests | `main()`, `Db::load()`, `Db::query()`, `rpc()`, `tool()` |
| Cargo.toml | Crate manifest (bin `soccer`) | deps: csv, serde_json, unicode-normalization |
| data/kaggle/*.csv | 6 provided datasets (5 match files + fifa_data) | loaded by `Db::load()` via `FILES` |
| README.md | Usage / protocol notes | — |

Single-file implementation; no separate test file — tests live in `main.rs` under `#[cfg(test)] mod tests` (6 test functions).

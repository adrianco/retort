# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.rs | Single-file MCP server: CSV ingest, query engine, JSON-RPC stdio loop, tests | `main()`, `Graph::load()`, `Graph::query()`, `tools()`, `rpc()` |
| Cargo.toml | Crate manifest (bin `soccer-mcp`) | deps: csv, serde_json, unicode-normalization |
| data/kaggle/*.csv | Supplied datasets (6 CSVs: 4 match feeds, 1 extended feed, 1 FIFA player feed) | — |
| README.md | Usage / tool documentation | — |

All source lives in one file (`main.rs`, 560 lines including a `#[cfg(test)] mod tests`).

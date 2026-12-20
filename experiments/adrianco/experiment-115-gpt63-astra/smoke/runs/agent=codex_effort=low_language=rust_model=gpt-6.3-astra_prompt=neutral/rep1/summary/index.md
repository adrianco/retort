# Summary: agent=codex effort=low language=rust model=gpt-6.3-astra prompt=neutral · rep 1

- **Shape:** Single-file Rust MCP server (JSON-RPC 2.0 over stdio) over in-memory CSV data; deps csv + serde_json + unicode-normalization.
- **Structure:** 1 source file (`main.rs`, 560 lines), 1 embedded `#[cfg(test)] mod tests` (5 tests), 6 data CSVs.
- **Interfaces:** 5 MCP tools (`matches`, `statistics`, `standings`, `players`, `team_profile`) + MCP lifecycle (`initialize`/`ping`/`tools/list`/`tools/call`).
- **Notable:** Unusually compact and dense — the entire server, query engine, team-name alias normalization, cross-feed dedup, and tests fit in one 560-line file. No async, no DB, no web framework. Standings/stats computed from match results, not hardcoded.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

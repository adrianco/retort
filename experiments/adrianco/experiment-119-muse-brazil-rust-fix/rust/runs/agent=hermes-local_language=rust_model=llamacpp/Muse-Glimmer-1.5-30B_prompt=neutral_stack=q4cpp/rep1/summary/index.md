# Summary: agent=hermes-local language=rust model=llamacpp/Muse-Glimmer-1.5-30B prompt=neutral stack=q4cpp · rep 1

- **Shape:** Rust MCP server (JSON-RPC 2.0 over stdio) over an in-memory store built from six Kaggle CSVs; `serde`/`csv`/`unicode-normalization`, no network.
- **Structure:** 2 source modules (`lib.rs`, `main.rs`) + 1 integration test file; 8 tests total (3 unit + 5 integration).
- **Interfaces:** 9 MCP tools + 4 JSON-RPC methods; ~19 exported library symbols on `Store` and its data types.
- **Notable:** Thorough data-quality handling — accent folding, team-name alias map, two-Atlético disambiguation, multi-format date parsing, and cross-file dedup with a ±2-day tolerance for timezone-shifted rows; a regression test asserts exactly 380 matches for the 2019 Brasileirão. The `ask` tool is keyword-heuristic, not LLM-backed.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

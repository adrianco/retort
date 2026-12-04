# Summary: agent=claude-code effort=low language=rust model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

- **Shape:** Rust MCP server (JSON-RPC 2.0 over stdio, no SDK dependency) answering Brazilian-soccer queries from in-memory CSV data.
- **Structure:** 8 source modules, 5 integration test files + 4 inline unit-test modules (68 `#[test]` total); 3 third-party deps (`csv`, `serde_json`, `unicode-normalization`).
- **Interfaces:** 9 MCP tools, 4 JSON-RPC methods, ~15 exported library functions; loads all 6 Kaggle CSVs with cross-file fixture de-duplication.
- **Notable:** MCP protocol hand-rolled rather than via an SDK; thorough team-name normalisation (state suffixes, accents, full-name/historical aliases, ambiguous-base disambiguation); standings and stats computed from results; integration tests assert real-data facts (2019 Brasileirão → Flamengo 90 pts over 38 games).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

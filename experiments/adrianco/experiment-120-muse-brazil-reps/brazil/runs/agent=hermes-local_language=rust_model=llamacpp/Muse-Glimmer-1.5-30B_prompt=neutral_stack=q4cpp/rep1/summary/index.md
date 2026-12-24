# Summary: hermes-local · rust · Muse-Glimmer-1.5-30B · q4cpp · rep 1

- **Shape:** Rust MCP server (stdio JSON-RPC 2.0) over Brazilian soccer CSVs, zero external crates (hand-rolled CSV + JSON).
- **Structure:** 5 source modules (src/), 1 test file (tests/bdd.rs), 2,500 LOC total.
- **Interfaces:** 4 JSON-RPC methods, 11 MCP tools, ~15 exported library symbols; no HTTP/web layer.
- **Notable:** loads all 6 datasets (23,954 matches, 18,207 players); accent/suffix team-name normalization and cross-source deduplication for standings/H2H; a keyword `ask` router answers the spec's sample NL questions. 2019 Brasileirão standings reproduce the spec's figures.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

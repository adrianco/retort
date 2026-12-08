# Summary: Qwen4-35B-A3B-mtp · python · neutral · rep 2

- **Shape:** Stdlib-only Python MCP server (hand-rolled JSON-RPC 2.0 over stdio) over 6 Brazilian-soccer CSVs, with a query engine and an in-memory knowledge graph.
- **Structure:** 8 source modules (~2,560 LOC) + 6 test files (153 test functions, ~1,670 LOC).
- **Interfaces:** 12 MCP tools, 6 CSV resources, 1 CLI entry (`python -m soccer_mcp`); no external dependencies.
- **Notable:** Deliberate dedup of the two overlapping Brasileirão CSVs; computed standings match the spec example (2019 Flamengo, 90 pts); graceful handling of data gaps (unlicensed players, relegation/top-scorers not in data). A full knowledge-graph layer is an enhancement beyond the spec.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

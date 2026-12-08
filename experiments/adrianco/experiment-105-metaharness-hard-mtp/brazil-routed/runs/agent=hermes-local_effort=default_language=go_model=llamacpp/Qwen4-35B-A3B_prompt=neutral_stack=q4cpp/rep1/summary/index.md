# Summary: agent=hermes-local effort=default language=go model=llamacpp/Qwen4-35B-A3B prompt=neutral stack=q4cpp · rep 1

- **Shape:** Go MCP server (JSON-RPC 2.0 over stdio) over an in-memory Brazilian-soccer knowledge graph loaded from six Kaggle CSVs; no external deps (`go.mod` has only `go 1.22`).
- **Structure:** 13 non-test source files across 4 internal packages (`dataset`, `normalize`, `graph`, `query`) plus `mcp` and `main`; 6 test files (69 test functions total, incl. a 28-scenario BDD suite).
- **Interfaces:** 6 JSON-RPC methods, 10 MCP tools, 3 MCP resources, 3 CLI subcommands (serve/query/info).
- **Notable:** Substantially complete, idiomatic implementation — cross-file team-name canonicalization with state-suffix disambiguation, two-key match deduplication (fixture + round identity), calculated standings for league and knockout formats, and honest "not in dataset" handling for absent FIFA clubs. Query layer separated cleanly from protocol layer; all queries are pure index traversals sized to meet the spec's latency budgets.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

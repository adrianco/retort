# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/brazilian_soccer/core.clj | Entry point: loads datasets once, serves MCP over stdio | `-main` |
| src/brazilian_soccer/mcp.clj | JSON-RPC 2.0 MCP server over stdio (initialize/ping/tools/list/tools/call) | `serve`, `handle-message` |
| src/brazilian_soccer/tools.clj | MCP tool definitions, JSON schemas, arg handling, text formatting | `tool-specs`, `tool-list`, `call-tool` |
| src/brazilian_soccer/queries.clj | Pure query functions over the loaded dataset | `find-matches`, `team-record`, `head-to-head`, `standings`, `league-stats`, `compare-seasons`, `search-players` |
| src/brazilian_soccer/data.clj | Loads the six Kaggle CSVs into a unified in-memory dataset | `load-dataset` |
| src/brazilian_soccer/normalize.clj | Team-name / competition / date normalization (accents, state suffixes, formats) | `parse-team`, `parse-competition`, `parse-date`, `fold`, `team-label`, `competition-label` |
| test/brazilian_soccer/normalize_test.clj | Normalization tests | 17 test functions |
| test/brazilian_soccer/data_test.clj | Dataset-loading tests | 9 test functions |
| test/brazilian_soccer/queries_test.clj | Query-function tests | 28 test functions |
| test/brazilian_soccer/tools_test.clj | Tool handler / formatting tests | 15 test functions |
| test/brazilian_soccer/mcp_test.clj | JSON-RPC protocol tests | 10 test functions |
| test/brazilian_soccer/support.clj | Shared test fixtures/helpers | (helpers) |
| test/brazilian_soccer/test_runner.clj | Runs all test namespaces, exits non-zero on failure | `-main` |

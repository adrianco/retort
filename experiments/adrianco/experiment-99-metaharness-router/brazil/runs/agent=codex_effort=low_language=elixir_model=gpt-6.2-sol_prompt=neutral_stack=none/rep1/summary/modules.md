# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| lib/soccer/mcp.ex | MCP server: newline-delimited JSON-RPC over stdio; tool registry, schema generation, request dispatch and argument validation | `Soccer.MCP.main/1`, `handle/2` |
| lib/soccer/data.ex | Loads the six Kaggle CSVs, normalizes team names via alias table, links fixtures and FIFA players by canonical club key, merges/reconciles duplicate fixtures | `Soccer.Data.load/1`, `normalize/1`, `team_key/1`, `competition/1`, `date/1` |
| lib/soccer/query.ex | Read-only query engine behind each tool: match filtering, team records, head-to-head, player search, standings, bracket, statistics, rankings | `Soccer.Query.run/3` |
| test/soccer_test.exs | ExUnit integration tests driving the MCP handler end-to-end | 15 test functions |
| test/test_helper.exs | ExUnit bootstrap | `ExUnit.start()` |

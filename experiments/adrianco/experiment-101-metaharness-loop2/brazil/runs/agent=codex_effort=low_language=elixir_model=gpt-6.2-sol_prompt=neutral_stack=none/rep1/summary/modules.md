# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| lib/soccer/data.ex | Loads the six CSV snapshots, normalizes team names/dates/competitions, dedups & merges fixtures across files | `Soccer.Data.load/1`, `team/1`, `competition/1`, `date/1`, `key/1` |
| lib/soccer/query.ex | Query engine over the loaded graph: filtering, records, standings, brackets, stats, rankings | `Soccer.Query.call/3` (12 query names) |
| lib/soccer/mcp.ex | MCP JSON-RPC 2.0 server over stdio; tool schemas, request dispatch, argument validation | `Soccer.MCP.main/1`, `handle_line/2`, `handle/2`, `tools/0` |
| mix.exs | Mix project; escript config (main module `Soccer.MCP`) | `Soccer.MixProject` |
| test/soccer_test.exs | ExUnit suite exercising all tools against real data | 25 test functions |
| test/test_helper.exs | ExUnit bootstrap | `ExUnit.start()` |
| .formatter.exs | Formatter config | — |
| README.md | Describes implementation, data sources & licenses | — |

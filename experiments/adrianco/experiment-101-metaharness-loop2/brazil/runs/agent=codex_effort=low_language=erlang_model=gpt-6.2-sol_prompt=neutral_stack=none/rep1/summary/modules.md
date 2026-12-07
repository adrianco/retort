# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| soccer_mcp.erl | JSON-RPC 2.0 MCP server reading requests line-by-line from stdin, dispatching to query tools | `main/1`, `handle_line/2` |
| soccer_data.erl | Loads/parses the six Kaggle CSVs, normalizes team names/dates/competitions, merges duplicate fixtures | `load/1`, `csv/1`, `team/1`, `competition/1`, `date/1`, `fold/1`, `number/1` |
| soccer_query.erl | Tool definitions + JSON schema, argument validation, and query execution over the loaded data | `tools/0`, `run/3` |
| soccer_tests.erl | EUnit suite: CSV parser unit test + 29 scenario tests driving the query/protocol layer | `csv_test/0`, `queries_test_/0` |

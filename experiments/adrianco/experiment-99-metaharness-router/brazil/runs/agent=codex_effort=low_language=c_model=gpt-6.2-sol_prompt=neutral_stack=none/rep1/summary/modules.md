# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| soccer.h | Shared declarations + inline JSON helpers | `load_data`, `normalize`, `parse_date`, `list_tools`, `call_tool`, `get()`, `string()` |
| server.c | JSON-RPC 2.0 MCP server over stdio (initialize / tools/list / tools/call / ping) | `main`, `handle`, `initialize`, `invoke`, `rpc_error` |
| data.c | CSV ingest + team-name normalization + date parsing into in-memory SQLite | `load_data`, `normalize`, `parse_date`, `import_file`, `read_row` |
| query.c | Tool schemas, argument validation, and SQL query construction for all 8 tools | `list_tools`, `call_tool`, `match_query`, `standings_query`, `player_query`, `validate` |
| Makefile | Build (`cc -std=c11`, json-c + sqlite3 via pkg-config) and `make test` | `all`, `test`, `clean` |
| tests.py | 28 behavior scenarios driven through the MCP stdio transport | `SoccerScenarios` (28 `test_*` methods) |

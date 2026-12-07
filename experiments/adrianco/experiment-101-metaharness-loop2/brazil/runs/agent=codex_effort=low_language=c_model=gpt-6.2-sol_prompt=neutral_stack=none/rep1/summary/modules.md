# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| soccer.h | Shared declarations: `Tool` struct, data/query API | `load_data`, `normalize`, `team_key`, `iso_date`, `tool_list`, `call_tool` |
| server.c | JSON-RPC 2.0 stdio loop; MCP `initialize`/`ping`/`tools/list`/`tools/call` dispatch | `main`, `handle_line`, `dispatch`, `initialize`, `tool_result` |
| data.c | CSV ingestion into in-memory SQLite; text normalization, team-name canonicalization, date parsing, fixture dedup/merge | `load_data`, `normalize`, `team_key`, `iso_date` |
| queries.c | Tool definitions, argument validation, and SQL for all 7 tools | `tool_list`, `call_tool` |
| test_mcp.py | Behavior tests over MCP stdio against the bundled datasets | 28 test methods in `SoccerMCP` |
| Makefile | Build + `test` targets (pkg-config libcjson, -lsqlite3) | `all`, `test`, `clean` |

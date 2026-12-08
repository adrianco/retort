# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| soccer_mcp/__init__.py | Package marker + public exports | package metadata |
| soccer_mcp/__main__.py | `python -m soccer_mcp` entry | delegates to `server.main` |
| soccer_mcp/normalize.py | Canonicalize team/club names, parse dates, strip accents | `strip_accents`, `canonical_team`, date parsers |
| soccer_mcp/loader.py | Load 6 CSVs into `DataStore`, dedup Brasileirão files | `DataStore`, `Match`, `Player`, `_read_csv` |
| soccer_mcp/queries.py | Query engine over the loaded data | `iter_matches`, `head_to_head`, `team_record`, `standings`, `league_stats`, `biggest_wins`, `search_players`, `player_details`, `club_report` |
| soccer_mcp/graph.py | In-memory knowledge graph (nodes/edges) with triple queries | `KnowledgeGraph`, `graph_query`, `neighbors`, `summary` |
| soccer_mcp/mcp.py | Minimal JSON-RPC 2.0 MCP transport (tools/resources) | `Server`, `add_tool`, `add_resource`, `handle_message` |
| soccer_mcp/server.py | Registers 12 tools + 6 CSV resources; stdio main loop | `build_server`, `main`, `_tool_*` handlers |
| tests/test_normalize.py | Name/date normalization tables | test functions |
| tests/test_loader.py | Loader + dedup policy | test functions |
| tests/test_queries.py | Query engine behaviour | test functions |
| tests/test_graph.py | Knowledge-graph build + queries | test functions |
| tests/test_mcp_protocol.py | JSON-RPC protocol, errors, subprocess stdio session | test functions |
| tests/test_bdd_scenarios.py | Gherkin scenarios + sample-question coverage | test functions |
| conftest.py | Session-scoped `store`/`graph`/`mcp_server`/`call_tool` fixtures | pytest fixtures |

153 test functions across 6 test files (loader/graph built once per session).

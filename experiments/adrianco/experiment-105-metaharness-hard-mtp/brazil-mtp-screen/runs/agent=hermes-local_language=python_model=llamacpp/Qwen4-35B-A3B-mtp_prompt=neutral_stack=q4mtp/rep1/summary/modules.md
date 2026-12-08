# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| soccer_mcp/normalization.py | Team-name/competition/date normalization, canonical registry, derby definitions (609 LOC) | `normalize_team`, `canonical_registry`, derby tables |
| soccer_mcp/data_store.py | Loads 6 CSVs into indexed in-memory store (492 LOC) | `SoccerStore`, `get_store()`, per-file loaders |
| soccer_mcp/knowledge_graph.py | Graph of teams/players/competitions with typed edges (171 LOC) | `KnowledgeGraph`, PLAYED_IN/RIVAL_OF/PLAYS_FOR |
| soccer_mcp/queries.py | 16 query functions over the store (1104 LOC) | `search_matches`, `head_to_head`, `get_team_record`, `standings`, `search_players`, `get_player`, `biggest_wins`, … |
| soccer_mcp/nl_query.py | Rule-based NL intent router (570 LOC) | `nl_query()` |
| soccer_mcp/server.py | MCP server, 17 tool definitions, stdio (293 LOC) | `create_server()`, `main()` |
| soccer_mcp/__main__.py | `python -m soccer_mcp` entry | `main` |
| tests/*.py | 12 test files, 260 tests | match/team/player/competition/statistics/nl/mcp/performance |

## Control flow

`python -m soccer_mcp` → `server.main()` → `create_server(get_store())` builds the
`MCPServer`, lazily loading `SoccerStore` (parses the 6 CSVs once). Each `@server.tool()`
delegates through a `guard()` wrapper to a function in `queries.py`, converting
`QueryError` into `{"error": ..., "candidates": [...]}` payloads. The `ask` tool routes a
natural-language question through `nl_query.py` to the same query layer.

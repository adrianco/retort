# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| soccer.py | Data layer: loads 6 CSVs, normalizes club names/dates, query + aggregation functions | `matches()`, `statistics()`, `search_players()`, `standings()`, `select()`, `records()`, `club()` |
| server.py | MCP server: line-delimited JSON-RPC over stdio, exposes the soccer functions as tools | `dispatch()`, `schema()`, `TOOLS` |
| test_soccer.py | unittest suite exercising queries + the stdio server | 6 test methods (`Scenarios`) |
| README.md | Seed task doc — data sources and licenses (not agent-authored) | — |
| USAGE.md | Agent-authored usage/config guide for MCP hosts | — |
| brazilian-soccer-mcp-guide.md | Seed spec copy (not agent-authored) | — |

Data: `data/kaggle/` holds the 6 provided CSVs (5 match files + `fifa_data.csv`).

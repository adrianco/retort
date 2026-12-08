# Summary: swift · claude-haiku-5-5 · effort=low · prompt=neutral · rep 1

- **Shape:** Swift Package (SwiftPM) MCP server — JSON-RPC 2.0 over stdio exposing 8 Brazilian-soccer query tools backed by in-memory tables loaded from Kaggle CSVs.
- **Structure:** 13 source modules (`SoccerCore` library + `BrazilianSoccerMCP` executable), 5 test files (51 test functions).
- **Interfaces:** 0 HTTP routes / 1 CLI executable / 8 MCP tools (`search_matches`, `team_record`, `team_rankings`, `head_to_head`, `standings`, `league_statistics`, `search_players`, `brazilian_players_by_club`).
- **Notable:** Clean layering — protocol (`MCPServer`) / tool catalog (`ToolCatalog`) / queries (`MatchQueries`, `PlayerQueries`) / loading (`DataLoader`, `CSV`) / identity normalization (`TeamIdentity`, `TextFold`). Team-name normalization (accents, state/country suffixes, renamed clubs) is unusually thorough for a low-effort run. Duplicate-match de-duplication across overlapping Brasileirão sources.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

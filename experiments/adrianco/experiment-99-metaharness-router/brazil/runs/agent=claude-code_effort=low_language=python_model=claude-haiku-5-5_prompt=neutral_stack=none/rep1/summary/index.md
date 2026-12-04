# Summary: agent=claude-code effort=low language=python model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

- **Shape:** Stdlib-only Python MCP server (JSON-RPC 2.0 over stdio) with an in-memory dataset and a rule-based natural-language front end over the Brazilian soccer CSVs.
- **Structure:** 8 source modules (~1440 LOC) + 6 test files (76 test functions, ~618 LOC); zero runtime dependencies.
- **Interfaces:** 4 MCP methods, 10 MCP tools (`ask`, `search_matches`, `team_record`, `head_to_head`, `standings`, `season_stats`, `biggest_wins`, `rank_teams`, `search_players`, `players_by_club`), 1 CLI entry.
- **Notable:** Clean layering (loaders → dataset → nl/server → render); state-aware team-id resolution and multi-source dedup; accent/date/competition normalisation; goes beyond the 12-requirement spec with `ask`, `finals`, `biggest_wins`, `rank_teams`, `players_by_club`. No LLM and no external APIs — NL routing is deterministic keyword matching.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

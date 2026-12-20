# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| server.py | FastMCP server wrapping the query engine as MCP tools/resources/prompt | `mcp`, `main()`, 16 `@mcp.tool` fns |
| soccer/__init__.py | Package exports | `SoccerData`, `Match`, `Player` |
| soccer/__main__.py | CLI front-end (`python -m soccer ask "..."`) | `main()` |
| soccer/models.py | Frozen dataclasses for records | `Match`, `Player` |
| soccer/normalize.py | Team-name / date / competition / text normalization | `normalize_team()`, `display_team()`, `parse_date()`, `parse_int()`, `normalize_competition()`, `fold()`, `DERBIES` |
| soccer/data.py | Loads + de-duplicates the 6 CSVs into Match/Player lists | `SoccerData`, `load_brasileirao/…/load_players` |
| soccer/queries.py | Match/team/player/standings/stats queries + NL router | `search_matches`, `head_to_head`, `team_stats`, `standings`, `biggest_wins`, `competition_averages`, `best_records`, `most_goals_team`, `search_players`, `top_players`, `answer_question`, … |
| soccer/formatting.py | Human-readable rendering of query results | `format_matches`, `format_h2h`, `format_team_stats`, `format_standings`, `format_averages`, `format_players`, `format_season_comparison` |
| tests/test_soccer.py | Synthetic-fixture unit tests | 14 test fns (incl. parametrized NL) |
| tests/test_real_data.py | Real-CSV acceptance tests | 7 test fns (incl. 22-question parametrize) |

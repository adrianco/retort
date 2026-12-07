# Interfaces

## MCP protocol (JSON-RPC 2.0 over stdio)

| Method | Returns | Handler |
|--------|---------|---------|
| `initialize` | protocolVersion, capabilities.tools, serverInfo, instructions | `server.c:initialize` |
| `ping` | `{}` | `server.c:dispatch` |
| `tools/list` | `{tools: [...]}` with JSON input schemas | `queries.c:tool_list` |
| `tools/call` | `{content: [{type:"text", text}], isError}` | `server.c:tool_result` → `queries.c:call_tool` |
| `notifications/initialized` (notification) | (no reply) | `server.c:dispatch` |

Standard JSON-RPC error codes: `-32700` parse, `-32600` invalid request, `-32601` method not found, `-32602` invalid params.

## MCP tools

| Tool | Purpose | Key arguments |
|------|---------|---------------|
| `find_matches` | Fixtures/scores, derbies, finals, brackets | team, opponent, competition, season, venue (home/away/either), start_date, end_date, stage, round, derby, sort, source, limit, offset |
| `team_stats` | W/L/D, goals, points, win rate; head-to-head; rankings | team, opponent, competition, season, venue, group_by (team/competition/season/venue), sort, min_matches, paging |
| `standings` | Série A/B season table computed from match results | competition, season (required), paging |
| `competition_stats` | Goal averages, home/away outcomes, cross-season comparison | competition, season, end_season, group_by, metric (summary/top_scorers), paging |
| `find_players` | FIFA roster search by name/nationality/club/position | name, nationality, club, position, brazilian_club, group_by (club), paging |
| `team_profile` | Join a club's competition records with its FIFA roster | team (required), competition, season, paging |
| `data_sources` | Loaded CSV row counts per source | (none) |

## Data schema (in-memory SQLite)

- `raw` — every imported match row with provenance (priority, source, competition, season, date, home/away keys + labels, goals, round, stage, stadium, states, extended stats).
- `matches` — deduplicated/merged fixtures built by linking overlapping sources by competition/season/oriented-teams.
- `players` — FIFA snapshot: name, club, nationality, position, overall, full attributes JSON.

Sources loaded from `data/kaggle/`: Brasileirao_Matches.csv, novo_campeonato_brasileiro.csv, Brazilian_Cup_Matches.csv, Libertadores_Matches.csv, BR-Football-Dataset.csv, fifa_data.csv.

# Interfaces

## MCP protocol (JSON-RPC 2.0 over stdio)

| Method | Returns | Handler |
|--------|---------|---------|
| `initialize` | protocolVersion, capabilities.tools, serverInfo | `dispatch()` soccer.cpp:521 |
| `tools/list` | 3 tool definitions with inputSchema | `dispatch()` soccer.cpp:533 |
| `tools/call` | `{content:[{type:text,text:<json>}]}` | `call()` soccer.cpp:460 |
| `ping` | `{}` | soccer.cpp:544 |

## MCP tools

| Tool | Purpose | Key arguments |
|------|---------|---------------|
| `matches` | Search fixtures/scores/schedules | team, opponent, competition, season, from, to, stage, source, venue, derby, sort, details, limit, offset |
| `statistics` | Played-only aggregates: standings, head-to-head, grouped trends, global home/away | team, opponent, competition, season, venue, group_by (team/season/venue/competition), sort (points/goals/win_rate) |
| `players` | FIFA player snapshot | name, club, nationality, position, details, limit, offset |

## Data schema (internal)

- `struct Match`: source, competition, day, season, stage, home, away, h/a goals, raw row. `played()` = both goals ≥ 0.
- `struct Record`: wins/draws/losses, goals for/against, points (3·W+D), win_rate, goals_per_match.
- CSV sources normalized across 5 match files + 1 FIFA player file; team names folded (accent-stripped, lowercased) and alias-mapped; overlapping calendar-year rows de-duplicated into a `combined` fixture index.

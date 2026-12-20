# Interfaces

## MCP protocol (JSON-RPC 2.0 over stdio)

| Method | Returns | Handler |
|--------|---------|---------|
| `initialize` | protocolVersion, capabilities, serverInfo, instructions | `soccer_mcp:request/3` |
| `ping` | `{}` | `soccer_mcp:request/3` |
| `tools/list` | `{tools:[...]}` (5 tools) | `soccer_mcp:request/3` |
| `tools/call` | `{content:[{text}], structuredContent}` | `soccer_mcp:request/3` → `soccer:query/3` |

Notifications (requests without `id`) return `none` and emit no reply. Errors use JSON-RPC codes -32700/-32600/-32601/-32602.

## MCP tools

| Tool | Purpose | Key arguments |
|------|---------|---------------|
| `matches` | Fixtures & scores; head-to-head via team+opponent; biggest/earliest/latest order; derby filter | team, opponent, venue, from, to, season, seasons, competition, source, stage, derby, order, limit, offset |
| `records` | Standings, team W/L/D records, head-to-head aggregates; grouping and sort | team, opponent, competition, season, group, min_matches, sort, venue |
| `summary` | Aggregate goals/match, home win rate, fixture counts; season comparison | season(s), competition, group |
| `players` | FIFA player search by name substring, nationality, club, position (incl. "forward") | name, club, nationality, position, limit, offset |
| `club` | Join FIFA roster + match history + records for one team | team (required) |

## Data schema (in-memory, loaded from `data/kaggle/*.csv`)

- Match map: `source, competition, date, home, away, home_team, away_team, home_goal, away_goal, season, stage` (+ extended stats for BR-Football feed).
- Player tuple: `{normalized_name, normalized_club, nationality, attribute_map}` where attribute_map carries numeric `Overall`, `Age`, `Potential`, `Position`, etc.
- Five match CSVs (league, history, cup, lib, extended) + one FIFA players CSV.

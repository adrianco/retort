# Interfaces

## MCP / JSON-RPC methods (stdio)

| Method | Returns | Handler |
|--------|---------|---------|
| `initialize` | serverInfo + protocolVersion + capabilities.tools | `main.swift:handle` |
| `ping` | empty result | `main.swift:handle` |
| `tools/list` | the 3 tool definitions | `main.swift:handle` |
| `tools/call` | `content[].text` = JSON query result, or -32602 on bad args | `main.swift:handle` → `Graph.query` |
| (unknown) | -32601 Method not found; -32700 Parse error on bad JSON | `main.swift:handle` |

## MCP tools

| Tool | Args | Purpose |
|------|------|---------|
| `matches` | team, opponent, venue, season, competition, stage, from, to, source, derby, sort, limit, offset | Filter/sort match results & schedules; head-to-head via team+opponent |
| `statistics` | team, opponent, venue, season, competition, stage, from, to, source, sort, groupBy, limit, offset | Standings & W/L/D/goals records computed from matches; `homeSummary`, `fixtures` |
| `players` | name, nationality, position, club, team, limit, offset | FIFA player search sorted by Overall |

## Data schema

- **Match**: source, date (ISO), competition, home, away (normalized keys), season (Int), stage, h/a goals (Int?), raw row dict.
- **Player**: name, country, club (normalized), position, full FIFA row dict.
- **Record** (aggregate): played, wins, draws, losses, goalsFor, goalsAgainst, difference, points, winRate, goalsPerMatch.
- **Sources** (6 CSVs under `data/kaggle/`): novo_campeonato_brasileiro, Brasileirao_Matches, Brazilian_Cup_Matches, Libertadores_Matches, BR-Football-Dataset, fifa_data.

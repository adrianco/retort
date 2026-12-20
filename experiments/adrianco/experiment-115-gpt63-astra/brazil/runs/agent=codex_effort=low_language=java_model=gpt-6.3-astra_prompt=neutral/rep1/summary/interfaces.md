# Interfaces

## MCP protocol (JSON-RPC over stdio, one message per line)

| Method | Returns | Handler |
|--------|---------|---------|
| `initialize` | protocolVersion + capabilities.tools + serverInfo | `Soccer.java:318` |
| `ping` | `{}` | `Soccer.java:323` |
| `tools/list` | tool definitions with inputSchema | `Soccer.java:324` |
| `tools/call` | tool result content (`isError` flag) | `Soccer.java:326` → `call()` |
| `notifications/initialized` (no id) | no response (null) | `Soccer.java:313` |

## MCP tools (registered in `descriptions`, `Soccer.java:252`)

| Tool | Purpose | Key arguments |
|------|---------|---------------|
| `matches` | Fixtures/scores, head-to-head, derbies | team, opponent, competition, stage, from, to, source, venue, season, derby, sort, limit, offset |
| `statistics` | Team records and league standings computed from matches | team, opponent, competition, season, venue, groupBy, minPlayed, sort, limit, offset |
| `players` | FIFA player search | name, nationality, club, position, limit, offset |
| `club` | Combines match history + record + FIFA club snapshot | team, season |

## Data schema (in-memory, loaded from `data/kaggle/*.csv`)

- `Match(source, date, competition, season, stage, home, away, homeGoals, awayGoals, details)` — `Soccer.java:65`
- `Player(name, nation, club, attributes)` — `Soccer.java:70`
- `Stats(played, wins, draws, losses, goalsFor, goalsAgainst, points, goalDifference, winRatePercent, averageTotalGoals)` — `Soccer.java:155`

Sources: Brasileirao_Matches (league), novo_campeonato_brasileiro (history), Brazilian_Cup_Matches (cup), Libertadores_Matches (lib), BR-Football-Dataset (extended), fifa_data (fifa).

# Interfaces

## MCP protocol (stdio, JSON-RPC 2.0)

Methods handled in `server.ts`: `initialize`, `ping`, `tools/list`, `tools/call`.
Protocol version negotiated against `["2025-11-25","2025-06-18","2025-03-26","2024-11-05"]`.

## MCP tools

| Tool | Returns | Handler | Key arguments |
|------|---------|---------|---------------|
| matches | `{total, results[]}` | `soccer.ts:searchMatches` | team, opponent, season, competition, venue, from, to, stage, derby, source, sort, limit, offset |
| statistics | `{fixtures, played, totalGoals, goalsPerMatch, homeWins, draws, awayWins, homeWinRate, total, results[]}` | `soccer.ts:statistics` | team, opponent, season, competition, venue, group, sort, limit, offset |
| players | `{total, results[]}` | `soccer.ts:searchPlayers` | name, club, nationality, position, attributes |

## Data schema

In-memory, built from `data/kaggle/*.csv` at import:
- **Match**: date, season, competition, home/away, normalized keys h/a, homeGoals, awayGoals, round, stage, arena, sources[]. Six source feeds merged (league, cup, libertadores, history, extended).
- **Player**: FIFA rows sorted by Overall; projected to ID/Name/Age/Nationality/Club/Overall/Potential/Position unless `attributes=true`.

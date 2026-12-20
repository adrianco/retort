# Interfaces

## MCP protocol (JSON-RPC over stdio)

| Method | Returns | Handler |
|--------|---------|---------|
| initialize | protocolVersion, capabilities, serverInfo, instructions | `server.py:dispatch` |
| ping | `{}` | `server.py:dispatch` |
| tools/list | 4 tool schemas (auto-generated from signatures) | `server.py:schema` |
| tools/call | tool result as text content, `isError` on failure | `server.py:dispatch` |

## MCP tools (library API)

| Tool | Key args | Returns |
|------|----------|---------|
| `matches` | team, opponent, venue, season, competition, start, end, stage, derby, source, biggest, limit, offset | `{total, results:[match]}` |
| `statistics` | team, opponent, season, competition, venue, group_by, rank_by, minimum, limit | per-group `{matches, goals_per_match, home_win_rate, teams:[record]}` |
| `search_players` | name, nationality, team, position, details, limit, offset | `{total, results:[player], latest_match?}` |
| `standings` | season | `{season, teams, complete_modern_season, champion, relegated}` |

## Data schema

- **match** (normalized): `date` (ISO), `season`, `competition` (Brasileirão/Copa do Brasil/Libertadores), `stage`, `home`, `away`, `home_goal`, `away_goal`, `source`, optional `arena`/`statistics`.
- **record** (team aggregate): `team`, `matches`, `wins`, `draws`, `losses`, `goals_for`, `goals_against`, `points`, `difference`, `win_rate`.
- **player**: FIFA columns (`ID`, `Name`, `Nationality`, `Age`, `Overall`, `Potential`, `Position`, `Club`; full attributes when `details=True`).

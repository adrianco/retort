# Interfaces

## MCP / JSON-RPC methods (lib/server.ex)

| Method | Returns | Handler |
|--------|---------|---------|
| initialize | protocolVersion, capabilities, serverInfo | `server.ex:92` |
| ping | `{}` | `server.ex:103` |
| tools/list | 4 tool schemas | `server.ex:104` |
| tools/call | `{content:[{type:text,...}]}` or JSON-RPC error | `server.ex:106` |

Notifications (no `id`) return `nil` (no response). Error codes: -32700 parse, -32600 invalid request, -32601 method not found, -32602 invalid params/unknown tool.

## MCP tools (dispatch to `Soccer.query/3`)

| Tool | Purpose | Key args |
|------|---------|----------|
| matches | Fixtures / results / head-to-head, newest first | team, opponent, competition, season, from, to, venue, stage, round, derby, source, sort, details, limit, offset |
| standings | Computed W/D/L, goals, points table | competition, season, team, venue, sort(points/goals/win_rate), limit, offset |
| statistics | Goals/game, home-win %, team record, head-to-head, grouping | team, opponent, competition, season, group_by(season/competition) |
| players | FIFA snapshot search, ranked by Overall | name, club, nationality, position, details, include_record, limit, offset |

## Data sources (lib/data.ex `@files`)

CSVs under `data/kaggle/`: `league` (Brasileirao_Matches), `cup` (Brazilian_Cup_Matches), `libertadores` (Libertadores_Matches), `historical` (novo_campeonato_brasileiro), `extended` (BR-Football-Dataset), `players` (fifa_data). A derived `merged` source dedups/merges match rows across sources. Match record schema: source, date, season, competition, round, stage, home, away, home_goal, away_goal, raw.

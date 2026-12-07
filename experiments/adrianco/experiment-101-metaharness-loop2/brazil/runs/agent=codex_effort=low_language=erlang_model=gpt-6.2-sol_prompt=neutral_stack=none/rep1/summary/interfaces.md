# Interfaces

## MCP transport (JSON-RPC 2.0 over stdin/stdout)

| Method | Returns | Handler |
|--------|---------|---------|
| `initialize` | protocolVersion, capabilities.tools, serverInfo, instructions | `soccer_mcp.erl:dispatch/4` |
| `ping` | `{}` | `soccer_mcp.erl:dispatch/4` |
| `tools/list` | `{tools: [...]}` (7 tools) | `soccer_mcp.erl` → `soccer_query:tools/0` |
| `tools/call` | `{content:[{type,text}], isError}` | `soccer_mcp.erl` → `soccer_query:run/3` |

Notifications (no `id`) return `none`; parse errors → -32700, invalid request → -32600, bad params → -32602, unknown method → -32601.

## Tools (`soccer_query:definitions/0`)

| Tool | Purpose | Required args |
|------|---------|---------------|
| `find_matches` | Fixtures/scores/schedules/brackets; team/opponent/venue/competition/season/date-range/round/stage/derbies filters; sort latest\|earliest\|margin; paged; head-to-head when opponent set | (none) |
| `team_stats` | W/L/D, points, goals for/against, win rate; splits by season, competition, venue | `team` |
| `find_players` | FIFA snapshot search by name/nationality/club/position/min_overall; ranked by overall; club breakdown | (none) |
| `standings` | Serie A/B table computed from match results; leader, relegation candidates, round-robin completeness | `season` |
| `match_stats` | Aggregate goals-per-match, home/away outcomes, season trends, team ranking by points/wins/goals/win_rate | (none) |
| `club_profile` | Joins a club's match record + competitions to its FIFA roster | `team` |
| `dataset_info` | Loaded CSV row counts + coverage/limitation notes | (none) |

## Data schema (normalized match map)

`home`, `away` (normalized keys), `home_name`/`away_name`, `home_goals`, `away_goals` (int|null), `date` (ISO|null), `season` (int|null), `competition`, plus optional `round`, `stage`, `kickoff`, `statistics`, `sources`.

## Data schema (normalized player map)

`id`, `name`, `name_key`, `nationality`, `nationality_key`, `club`, `club_key`, `position`, `age`, `overall`, `potential`, `jersey_number`, `attributes`.

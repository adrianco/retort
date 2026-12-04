# Interfaces

## MCP protocol (JSON-RPC 2.0 over stdio)

| Method | Returns | Handler |
|--------|---------|---------|
| `initialize` | protocolVersion, capabilities.tools, serverInfo, instructions | `server.c:initialize` |
| `tools/list` | array of 8 tool definitions with JSON input schemas | `query.c:list_tools` |
| `tools/call` | `content[]` (text) + `structuredContent` + `isError` | `server.c:invoke` → `query.c:call_tool` |
| `ping` | `{}` | `server.c:handle` |
| `notifications/initialized` | (no response — notification) | `server.c:handle` |

## MCP tools (query surface)

| Tool | Purpose | Handler |
|------|---------|---------|
| `search_matches` | Matches by team/opponent/venue, date range, competition, season, stage, round, derby, source; order newest/oldest/margin/bracket | `query.c:match_query` (MATCHES) |
| `team_stats` | W/L/D, goals for/against, points, win rate; filter team+venue or compare two teams; group by team/season/competition/venue | `query.c:match_query` (TEAM_STATS) |
| `standings` | Season table computed from results, with completeness/relegation flags (Série A/B) | `query.c:standings_query` |
| `match_statistics` | Aggregate goals/match, home/away/draw rates; group by season/competition | `query.c:match_query` (ANALYSIS) |
| `search_players` | FIFA players by name/nationality/club/position/min_overall; group by club; brazilian_clubs filter | `query.c:player_query` |
| `club_profile` | Join club match records with its FIFA roster snapshot | `query.c:call_tool` (CLUB_PROFILE) |
| `list_competitions` | Competitions with season ranges and fixture counts | `query.c:match_query` (COMPETITIONS) |
| `data_coverage` | Imported row counts per source file | `query.c:call_tool` (COVERAGE) |

## Data schema (in-memory SQLite)

- `observations(id, priority, source, competition, date, time, season, home_team, away_team, home_key, away_key, home_goal, away_goal, round, stage, stadium, source_id, raw)` — all 5 match CSVs, raw row preserved as JSON.
- `players(id, name, name_key, nationality, country_key, club, club_key, position, overall, raw)` — FIFA snapshot.
- `fixtures` — deduplicated/reconciled view of `observations` across overlapping sources (de-dup by normalized club + season/date, priority-ordered).
- Derived CTEs at query time: `rivalries` (derby pairs), `appearances` (per-team home/away rows), `matched` (filtered fixtures/observations).

## Pagination

All list tools accept `limit` (default 25, max 250) + `offset`; responses carry `offset`, `returned`, and `next_offset` (null when exhausted). Implemented by fetching `limit+1` rows (`query.c:run_query`).

# Interfaces

## MCP protocol (JSON-RPC 2.0 over newline-delimited stdio)

| Method | Returns | Handler |
|--------|---------|---------|
| `initialize` | protocolVersion, capabilities, serverInfo, instructions | `mcp.ex:dispatch/3` (negotiates 2025-11-25 / 2025-06-18 / 2025-03-26 / 2024-11-05) |
| `ping` | `{}` | `mcp.ex:dispatch/3` |
| `tools/list` | `{tools: [...]}` | `mcp.ex:dispatch/3` |
| `tools/call` | `{content:[text], structuredContent}` or `{isError:true}` | `mcp.ex:dispatch/3` → `Query.call/3` |
| notifications (no `id`) | ignored (returns nil) | `mcp.ex:handle/2` |

Protocol errors: -32700 parse, -32600 invalid request, -32601 method not found, -32602 invalid params/unknown tool.

## Tools (12), all `readOnlyHint: true`, handled by `Query.call/3`

| Tool | Purpose | Required args |
|------|---------|---------------|
| `sources` | List six datasets + row counts, distinct fixture count | — |
| `matches` | Find fixtures by team/opponent/venue/dates/season/competition/stage/derbies/source; paginated | — |
| `team_record` | W/L/D, goals, win rate + home/away/season/competition breakdowns | `team` |
| `head_to_head` | Two-team matches + first team's record | `team`, `opponent` |
| `players` | FIFA player search by name/nationality/club/position; optional group-by-club | — |
| `club_profile` | Club roster + average rating joined with match competition records | `team` |
| `standings` | League table + relegation computed from scores (Série A/B); flags incomplete seasons | `season` |
| `bracket` | Knockout ties/legs by stage (default Libertadores) | `season` |
| `statistics` | Goals/match, home/away/draw rates, biggest wins, per-season breakdown | — |
| `rank_teams` | Rank by goals_for/wins/points/win_rate, with venue + minimum_played | — |
| `top_scorers` | Honestly reports individual scorer data is unavailable in the CSVs | — |

## Data schema (in-memory, from CSVs)

- **matches**: id, date, datetime, season, competition, home/away (+ `_id` normalized), home/away_goal, round, stage, venue, source(s), extended statistics, states. Deduped across the 5 match files via a fixture key `{competition, season, home_id, away_id}`.
- **players**: id, name (+ name_key), age, nationality, club (+ club_id), position, overall, potential, jersey, height, weight, attributes map.
- **brazilian_clubs**: MapSet of club_ids seen in Brazilian domestic match data.

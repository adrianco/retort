# Interfaces

## MCP protocol (JSON-RPC 2.0 over stdio)

| Method | Returns | Handler |
|--------|---------|---------|
| `initialize` | protocolVersion, serverInfo, capabilities, instructions | `mcp.ex:dispatch/3` |
| `ping` | `{}` | `mcp.ex:dispatch/3` |
| `tools/list` | tool definitions with JSON Schema | `mcp.ex:dispatch/3` |
| `tools/call` | `{structuredContent, content}` or `{isError}` | `mcp.ex:dispatch/3` |

Notifications (requests without `id`) return nothing. Parse errors → -32700, invalid request → -32600, unknown method → -32601, bad params / unknown tool → -32602.

## MCP tools (11)

| Tool | Required args | Purpose |
|------|---------------|---------|
| `find_matches` | — | Fixtures by team/venue/competition/season/round/stage/date range/derby/completed, paginated, newest first |
| `team_record` | team | W/L/D, goals for/against, points, win rate; split by competition, season and venue |
| `head_to_head` | team, opponent | Meetings between two teams plus symmetric records |
| `find_players` | — | FIFA player search by name/nationality/club/position/domestic_only, ratings + club summaries |
| `standings` | season | League table computed from match results (Série A/B), champion + relegation flags when complete |
| `competition_results` | competition | Fixtures for a competition; for cups also a bracket with legs + aggregate goals |
| `match_statistics` | — | Average goals, home/away/draw splits, season trends, biggest wins by margin |
| `rank_teams` | — | Rank by win_rate/goals_for/points/wins, with venue and min_matches |
| `club_profile` | team | Joins a club's match record and FIFA roster via canonical name |
| `top_scorers` | — | Reports that per-player goal totals are unsupported by the datasets |
| `dataset_coverage` | — | Loaded record counts for all six source files |

## Data schema (in-memory, loaded from CSVs)

- **matches**: date, season, round, stage, home_team/away_team (+ canonical home_key/away_key), home_goal/away_goal, competition, state, stadium, statistics map, sources list.
- **players**: id, name, age, nationality, club (+ club_key), position, overall, potential, physical fields, skills map (~34 attributes).
- Sources: `Brasileirao_Matches.csv`, `Brazilian_Cup_Matches.csv`, `Libertadores_Matches.csv`, `novo_campeonato_brasileiro.csv`, `BR-Football-Dataset.csv`, `fifa_data.csv`.

# Interfaces

## MCP tools (JSON-RPC `tools/call`)

| Tool | Purpose | Required args | Handler |
|------|---------|---------------|---------|
| find_matches | Matches by team/opponent/competition/season/date-range/venue | (none) | `brazil_soccer_tools:find_matches/1` → `brazil_soccer_query:find_matches/1` |
| team_record | W/D/L, goals for/against, win rate for one team | team | `team_record/1` |
| head_to_head | Head-to-head record + recent meetings between two teams | team, opponent | `head_to_head/1` |
| standings | Points table computed from match results | season | `standings/1` |
| stats_summary | Aggregate stats: avg goals/match, home/draw/away %, biggest wins | (none) | `stats_summary/1` |
| search_players | FIFA player search by name/nationality/club/position/min_overall | (none) | `search_players/1` |
| team_profile | Cross-file profile: match record + FIFA squad/top players | team | `team_profile/1` |

## JSON-RPC methods

`initialize`, `ping`, `tools/list`, `tools/call`. Notifications (no `id`) are not answered. Errors use standard codes (-32700 parse, -32600 invalid request, -32601 method not found, -32602 invalid params).

## Data schema

- `#match{date, season, competition, round, home, away, home_key, away_key, home_goals, away_goals, source}` — competitions normalised to `brasileirao` / `copa_do_brasil` / `libertadores` / others.
- `#player{id, name, age, nationality, overall, potential, club, position, jersey, height, weight, value, wage, foot}`.

## Data sources

6 CSVs under `data/kaggle/`: Brasileirao_Matches, novo_campeonato_brasileiro, Brazilian_Cup_Matches, Libertadores_Matches, BR-Football-Dataset (matches); fifa_data (players).

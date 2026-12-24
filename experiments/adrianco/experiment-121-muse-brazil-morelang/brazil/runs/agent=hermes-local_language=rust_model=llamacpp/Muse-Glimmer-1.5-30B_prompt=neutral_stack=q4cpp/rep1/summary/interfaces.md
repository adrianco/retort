# Interfaces

## MCP tools (JSON-RPC `tools/call`)

| Tool | Purpose | Handler |
|------|---------|---------|
| search_matches | Filter matches by team/opponent/competition/season/date/round/stage | `mcp.rs:call_tool` → `query.rs:search_matches` |
| head_to_head | W/L/D + goals between two teams | `query.rs:head_to_head` |
| team_stats | W/D/L, goals for/against, home/away split for a team | `query.rs:team_stats` |
| standings | League table computed from match results for a season | `query.rs:standings` |
| search_players | FIFA players by name/nationality/club/position/min_overall | `query.rs:search_players` |
| competition_stats | Aggregate goals, avg goals/match, home vs away win rates | `query.rs:competition_stats` |
| biggest_wins | Largest-margin matches | `query.rs:biggest_wins` |
| top_teams_by_goals | Rank teams by goals scored | `query.rs:all_team_stats` |
| natural_language_query | Free-text question router | `nl.rs:answer_query` |
| dataset_info | Loaded-file / season / team summary | `query.rs:dataset_info` |

## JSON-RPC methods

`initialize`, `ping`, `tools/list`, `tools/call`, `resources/list` (empty), `prompts/list` (empty), `notifications/*` (no response). Transport is newline-delimited JSON-RPC 2.0 over stdin/stdout.

## Data schema (in memory)

- `Match`: date, datetime, home_team, away_team, home_goal, away_goal, season, competition, source, round?, stage?, stadium?, corners/shots (BR-Football only).
- `Player`: id, name, age?, nationality, overall?, potential?, club, position, jersey?.
- `Store`: `Vec<Match>` (23,954 across 5 match files), `Vec<Player>` (18,207), `files_loaded`.

## Datasets consumed

`data/kaggle/{Brasileirao_Matches, Brazilian_Cup_Matches, Libertadores_Matches, BR-Football-Dataset, novo_campeonato_brasileiro, fifa_data}.csv` — path overridable via `BRAZILIAN_SOCCER_DATA_DIR`.

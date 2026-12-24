# Interfaces

## Transport

MCP JSON-RPC 2.0 over stdio (newline-delimited), stdlib only. Methods: `initialize`, `notifications/initialized`, `ping`, `tools/list`, `tools/call` (`mcp.go:handleRequest`). Server identity `brazilian-soccer-mcp` v1.0.0; protocol version echoes client or defaults to `2024-11-05`.

## MCP tools (13)

| Tool | Returns | Handler |
|------|---------|---------|
| `search_matches` | `[]Match` filtered by team/opponent/competition/season/date range | `data.go:SearchMatches` |
| `head_to_head` | H2H W/L/D + goals + results between two teams | `stats.go:HeadToHead` |
| `team_stats` | `TeamRecord` (W/D/L, goals for/against, home/away split) | `stats.go:TeamStats` |
| `standings` | `[]StandingRow` computed league table (points/GD/position) | `stats.go:Standings` |
| `search_players` | `[]Player` by name/nationality/club/position/min_overall | `stats.go:SearchPlayers` |
| `competition_stats` | totals, avg goals/match, home/draw/away rates | `stats.go:CompetitionStats` |
| `biggest_wins` | matches sorted by goal margin | `stats.go:BiggestWins` |
| `best_records` | teams ranked by home/away win rate (min 5 matches) | `stats.go:BestRecords` |
| `list_competitions` | competitions present in data | `stats.go:ListCompetitions` |
| `list_teams` | canonical team names present in data | `stats.go:ListTeams` |
| `ask` | natural-language answer routed to the query engine | `ask.go:Ask` |
| `server_info` | loaded match/player counts, per-file parse counts | `mcp.go:callTool` |

## Data schema (internal)

`Match`: date, season, home/away (+ normalized keys), home_goal/away_goal, has_score, competition, round/stage, source, arena, corner/shot stats.

`Player`: id, name, age, nationality, overall, potential, club, position, jersey, height, weight, preferred_foot.

Datasets loaded from `data/kaggle/`: Brasileirao_Matches, Brazilian_Cup_Matches, Libertadores_Matches, BR-Football-Dataset, novo_campeonato_brasileiro (matches), fifa_data (players).

## CLI

`./brazilian-soccer-mcp -data data/kaggle` — `-data` flag sets the dataset dir (default `data/kaggle`).

# Interfaces

## JSON-RPC methods (MCP over stdio)

Newline-delimited JSON-RPC 2.0 on stdin/stdout; dispatched in `mcp/server.go:handleLine`.

| Method | Returns | Handler |
|--------|---------|---------|
| initialize | protocolVersion, capabilities, serverInfo, instructions | `server.go:handleInitialize` |
| ping | `{}` | `server.go:handleLine` |
| tools/list | 10 tool definitions | `server.go:handleLine` |
| tools/call | text content + `isError` | `server.go:handleToolsCall` → `tools.go:CallTool` |
| resources/list | 3 resource definitions | `server.go:handleLine` |
| resources/read | resource text contents | `server.go:handleResourcesRead` |

Notifications (no `id`) produce no response; JSON-RPC batch arrays are rejected; unknown methods return code -32601.

## MCP tools (tools/call)

| Tool | Purpose | Required args |
|------|---------|---------------|
| list_competitions | Enumerate competitions, sources, seasons, counts | (none) |
| list_teams | Canonical team names by matches played | (none; optional `competition`, `limit`) |
| search_matches | Filter matches by team/home/away/competition/season/date range/round/stage/derby | (none; many optional filters) |
| head_to_head | Two-team record + every meeting | `team_a`, `team_b` |
| team_stats | W/D/L, goals, win rate, home/away split for one team | `team` |
| standings | Calculated league table or knockout round summary | `competition`, `season` |
| search_players | FIFA player search by name/nationality/club/position/rating | (none; optional filters) |
| get_player | Full record for one player | `name_or_id` |
| competition_stats | Aggregate goals/win-rate/top teams/biggest win | `competition` |
| biggest_wins | Largest winning margins | (none; optional `competition`, `limit`) |
| graph_summary | Knowledge-graph node/edge counts + data notes | (none) |

## MCP resources (resources/read)

| URI | Content |
|-----|---------|
| brasilsoccer://datasets | Dataset overview, normalization, dedup, limitations (text/plain) |
| brasilsoccer://competitions | All competitions with sources/seasons/counts |
| brasilsoccer://teams | Top 100 canonical teams by matches played |

## CLI commands

| Command | Flags | Description |
|---------|-------|-------------|
| serve (default) | `-data` | Run the MCP server on stdio |
| query | `-tool`, `-args` (JSON), `-data` | Run one tool locally and print its text result |
| info | `-data` | Print dataset + knowledge-graph summary |
| help / -h / --help | — | Usage text |

Data directory resolves from `-data`, else `$BR_SOCER_DATA`, else `data/kaggle`.

## Data schema (loaded, in-memory)

- `Match`: id, source, competition (id), season, date, home/away raw name + canonical key, home/away goals, round, stage, tournament, stadium, winner, optional extended stats (corners/shots/attacks/HT result), `AlsoIn` dedup sources.
- `Player`: id, name (+ folded key), age, nationality, overall, potential, club (+ canonical key), position, physical attributes, 34 FIFA skill ratings.
- `Dataset` indexes: `ByCompetitionSeason`, `ByTeam`, `PlayersByNameKey`, `PlayersByClubKey`, `PlayersByNationality`, plus `Teams` and `Competitions` maps.

## CSV inputs

Brasileirao_Matches.csv, novo_campeonato_brasileiro.csv, Brazilian_Cup_Matches.csv, Libertadores_Matches.csv, BR-Football-Dataset.csv, fifa_data.csv — each with its own column mapping in `load.go:requiredColumns`.

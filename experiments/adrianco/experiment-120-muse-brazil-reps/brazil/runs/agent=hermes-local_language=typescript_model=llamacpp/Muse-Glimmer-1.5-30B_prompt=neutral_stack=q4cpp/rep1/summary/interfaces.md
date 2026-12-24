# Interfaces

## MCP protocol (JSON-RPC 2.0 over stdio)

Hand-rolled MCP server (no SDK dependency). Methods handled in `server.ts:handleMessage`:

| Method | Returns | Notes |
|--------|---------|-------|
| `initialize` | protocolVersion, capabilities.tools, serverInfo | echoes client protocolVersion, default `2024-11-05` |
| `ping` | `{}` | |
| `tools/list` | `{ tools: TOOLS }` | 18 tools |
| `tools/call` | `callTool()` result | `-32602` if `params.name` missing |
| (unknown) | error `-32601` | Method not found |
| (notification) | `null` | messages without id are dropped |

## MCP tools (18) — `server.ts:TOOLS`

| Tool | Purpose |
|------|---------|
| search_matches | matches by team/team2/home/away/competition/season/from/to/round/stage |
| head_to_head | W/D/L + goals + match list between two teams |
| team_stats | W/D/L, goals, win rate; competition/season/home-only/away-only |
| standings | calculated league table for competition+season |
| competition_stats | matches, goals, avg goals/match, home/away win rates |
| biggest_wins | largest goal-margin victories |
| best_record | best home/away record (min matches) |
| most_goals | teams scoring most goals in a competition/season |
| competitions_for_team | competitions a team played, with counts |
| derbies | matches between traditional rival pairs |
| last_match | most recent match for a team or pair |
| search_players | FIFA players by name/nationality/club/position/min overall |
| top_brazilian_players | highest-rated Brazilian players |
| players_by_club | players at a club by rating |
| forwards_by_club | attacking-position players at a club |
| brazilian_players_at_brazilian_clubs | grouped-by-club with avg rating |
| dataset_info | per-source row counts + totals |
| query | natural-language question router (`query.ts:answerQuestion`) |

## Data schema (in-memory)

- `Match`: source, competition(+canonical), date (ISO), season, round, stage, home/away team (+normalized keys), home/away goals, stadium, extended stats (corners/attacks/shots/HT/FT — BR-Football only).
- `Player`: id, name, age, nationality, overall, potential, club, position, jerseyNumber, height, weight, skills map.

## Data sources (loaded from `data/kaggle/`)

All 6 CSVs: Brasileirao_Matches, Brazilian_Cup_Matches, Libertadores_Matches, BR-Football-Dataset, novo_campeonato_brasileiro, fifa_data. 23,954 matches + 18,207 players.

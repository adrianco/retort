# Interfaces

## MCP tools (stdio transport, `@modelcontextprotocol/sdk` McpServer)

15 tools registered in `src/server.ts`, each with a zod input schema, returning JSON text content blocks.

| Tool | Inputs | Returns | Handler (query.ts) |
|------|--------|---------|--------------------|
| find_matches | team?, homeTeam?, awayTeam?, competition?, season?, round?, dateFrom?, dateTo?, limit? | matches newest-first | `findMatches` |
| last_meeting | teamA, teamB | most recent fixture | `lastMeeting` |
| head_to_head | teamA, teamB, competition? | W/D/L totals + matches | `headToHead` |
| team_stats | team, season?, competition?, venue? | W/D/L, goals for/against, win rate | `teamStats` |
| top_scoring_teams | competition, season?, limit? | teams ranked by goals | `topScoringTeams` |
| competitions_for_team | team | competition labels | `competitionsForTeam` |
| find_players | name?, nationality?, club?, position?, minOverall?, sortBy?, limit? | players with ratings | `findPlayers` |
| players_by_club | nationality?, minOverall?, limit? | per-club counts + avg overall | `playersByClub` |
| club_overview | team | match record + competitions + top players | `clubOverview` |
| standings | competition?, season? | computed 3-1-0 league table | `standings` |
| list_seasons | competition? | season years present | `listSeasons` |
| league_averages | competition?, season? | avg goals/match, home/away splits | `leagueAverages` |
| biggest_wins | competition?, season?, limit? | largest goal margins | `biggestWins` |
| best_home_record | limit? | teams by home points-per-match | `bestHomeRecord` |
| dataset_info | (none) | per-file counts, competitions, seasons, team count | store.loadStats |

## Data schema

Six Kaggle CSVs under `data/kaggle/` mapped into two unified shapes:
- **Match**: id, competition (`brasileirao`/`copa_do_brasil`/`libertadores`/`extended`), date, time, season, round, stage, homeTeam, awayTeam, homeGoals, awayGoals, states, venue, sourceFile, extra stats.
- **Player** (FIFA data): id, name, age, nationality, overall, potential, club, position, jerseyNumber, height, weight, value, wage, preferredFoot, skillMoves, weakFoot, internationalReputation.

## HTTP routes / CLI commands

(none) — this is an MCP stdio server, not an HTTP or CLI app.

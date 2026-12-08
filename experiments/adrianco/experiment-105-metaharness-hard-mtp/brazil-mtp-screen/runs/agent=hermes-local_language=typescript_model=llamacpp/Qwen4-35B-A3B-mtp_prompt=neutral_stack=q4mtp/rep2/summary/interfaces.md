# Interfaces

## MCP tools (14)

| Tool | Purpose | Handler |
|------|---------|---------|
| search_matches | Filter matches by team/home/away, competition, season, date range | `server.ts` → `queries.searchMatches` |
| head_to_head | W/D/L and goals between two teams | `queries.headToHead` |
| team_stats | Team W/D/L record, goals for/against, points, form | `queries.teamStats` |
| competitions_for_team | Competitions + season span a team appears in | `queries.competitionsForTeam` |
| standings | League table computed from match results | `queries.standings` |
| team_rankings | Rank teams by points/goals/wins/goalDiff | `queries.teamRankings` |
| league_stats | Aggregate stats: avg goals/match, home/draw/away rates, top match | `queries.leagueStats` |
| biggest_wins | Matches with largest goal margins | `queries.biggestWins` |
| venue_records | Rank teams by home/away win rate | `queries.venueRecords` |
| search_players | Filter FIFA players by name/nationality/club/position/rating/age | `queries.searchPlayers` |
| club_player_summary | Player counts/avg ratings per club | `queries.clubPlayerSummary` |
| find_derbies | Matches between traditional rivals | `queries.derbyMatches` |
| dataset_info | Overview of source datasets/row counts/ranges | `datastore.datasetInfo` |
| answer_question | Free-form NL question routed to a query | `nlrouter.answerQuestion` |

## MCP resources (3)

| URI | Returns |
|-----|---------|
| soccer://datasets | Dataset overview JSON |
| soccer://competitions | Competitions with match counts + season coverage |
| soccer://teams | Every team with canonical key, display name, match count |

## MCP prompts (3)

| Name | Args |
|------|------|
| season_review | season, competition? |
| head_to_head_report | teamA, teamB, competition? |
| player_report | criteria |

## Data schema

- **MatchRecord**: competitionId, competition, season, date, homeTeamKey/awayTeamKey, homeGoals/awayGoals (nullable), winner, stage, round, stadium, stats.
- **PlayerRecord**: name, nationality, club/clubKey, position/positionGroup, overall, potential, age (FIFA 2019 snapshot, ~18k players).
- **Transport**: stdio (`StdioServerTransport`); server name `brazilian-soccer-mcp` v1.0.0.

## Data source

Reads six CSVs from `data/kaggle/` (`BR-Football-Dataset.csv`, `Brasileirao_Matches.csv`, `Brazilian_Cup_Matches.csv`, `Libertadores_Matches.csv`, `novo_campeonato_brasileiro.csv`, `fifa_data.csv`) via `readFileSync` + `parseCsvTable`. No external APIs.

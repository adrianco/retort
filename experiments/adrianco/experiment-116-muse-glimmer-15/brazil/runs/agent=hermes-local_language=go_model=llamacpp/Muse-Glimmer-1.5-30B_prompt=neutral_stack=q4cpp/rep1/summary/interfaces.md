# Interfaces

## Transport

MCP over newline-delimited JSON-RPC 2.0 on stdio. Methods (`mcp.go:dispatch`):
`initialize`, `ping`, `tools/list`, `tools/call`, `resources/list`, `resources/read`,
`prompts/list`, `prompts/get`. Notifications (no `id`) get no reply; tool-level errors
return `{isError:true}` content rather than a protocol error.

## MCP tools (`mcp.go:toolDefs` / `callTool`) — 14 tools

| Tool | Purpose | Backed by |
|------|---------|-----------|
| search_matches | matches by team/opponent/home/away/competition/season/date range | `query.go:SearchMatches` |
| head_to_head | H2H W/L/D + matches between two teams | `query.go:HeadToHead` |
| team_statistics | W/L/D + goals for/against, optional season/competition/venue | `query.go:TeamStats` |
| standings | league table computed from match results | `query.go:Standings` |
| top_scoring_teams | teams ranked by goals scored | `query.go:TopScoringTeams` |
| biggest_wins | largest-margin victories | `query.go:BiggestWins` |
| competition_statistics | avg goals/match, home/away/draw rates | `query.go:CompetitionStats` |
| best_record | teams ranked by home/away win rate (min 5 matches) | `query.go:BestRecord` |
| derbies | matches between traditional rival pairs | `query.go:Derbies` |
| competitions_for_team | competitions a team appears in | `query.go:CompetitionsFor` |
| search_players | FIFA players by name/nationality/club/position/min-overall | `query.go:SearchPlayers` |
| brazilian_players_by_club | count + avg rating of Brazilian players per club | `query.go:BrazilianPlayersByClub` |
| dataset_summary | counts/coverage of loaded data | `store.go:Summary` |
| ask | natural-language front end routing to the above | `natural.go:AnswerQuestion` |

## MCP resources

| URI | mimeType | Content |
|-----|----------|---------|
| data://summary | application/json | dataset counts/coverage |
| data://competitions | text/plain | competitions × seasons present |

## MCP prompts

`ask_about_brazilian_soccer` — single `question` argument, routes to the `ask` tool.

## Data schema (in-memory, `store.go`)

- `Match`: HomeTeam/AwayTeam (+ normalized keys), HomeGoals/AwayGoals, Date/HasDate, Season,
  Competition, Round, Stage, Source, Stadium, optional per-match stats (corners/attacks/shots).
- `Player`: ID, Name, Age, Nationality, Overall, Potential, Club, Position, JerseyNumber,
  Height, Weight, Foot, Value, Wage.

Data source: six CSVs in `data/kaggle/` (5 match files + `fifa_data.csv`).

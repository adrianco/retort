# Interfaces

## MCP server (JSON-RPC 2.0 over stdin/stdout)

| Method | Returns | Handler |
|--------|---------|---------|
| initialize | protocolVersion + serverInfo + capabilities | `main.go:handle` |
| ping | `{}` | `main.go:handle` |
| tools/list | catalog of 5 tools | `main.go:catalog` |
| tools/call | `{content:[{type:text,text}], isError}` | `main.go:handle` → `Query.run` |

## Tools

| Tool | Purpose | Key arguments |
|------|---------|---------------|
| matches | Fixtures/results by team, opponent, venue, season, date range, competition, stage, round; sort newest/oldest/margin | team, opponent, home, away, venue, season, from, to, competition, stage, derby, played, sort, source, limit, offset |
| statistics | Match averages + team W/L/D records, grouped by season/competition/venue | team, venue, competition, season, group, sort |
| standings | Points standings (3/1/0) computed from matches | competition, season, sort |
| players | FIFA player search by name/club/nationality/position, sorted by Overall | name, club, nationality, position, details, limit, offset |
| team_profile | Joins team match records to FIFA roster by club | team (required), season, details |

## Data schema (in-memory, loaded from data/kaggle/)

- `Match`: Date, Time, Competition, Home, Away, Round, Stage, Arena, Season, HomeGoal/AwayGoal (*int, nil = unknown), Sources[], Extended
- `Player`: raw CSV Row (map) with FIFA columns (Name, Nationality, Club, Position, Overall, skill ratings, …)
- Five match CSVs merged + de-duplicated into `Graph.Matches`; raw per-file access via `Graph.Raw`; `fifa_data.csv` → `Graph.Players`

## CLI

`-data <dir>` flag (default `data/kaggle`). No other CLI surface.

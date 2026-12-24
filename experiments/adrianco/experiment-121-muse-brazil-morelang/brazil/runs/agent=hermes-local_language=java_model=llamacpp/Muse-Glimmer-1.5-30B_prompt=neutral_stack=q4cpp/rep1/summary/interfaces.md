# Interfaces

## MCP transport

Newline-delimited JSON-RPC 2.0 over stdio. Methods: `initialize`, `ping`, `tools/list`, `tools/call`; `notifications/*` receive no response. (`McpServer.java:handle`)

## MCP tools (`tools/list`)

| Tool | Purpose | Key args | Handler |
|------|---------|----------|---------|
| `search_matches` | Matches by team/opponent/competition/season/date range | team, opponent, competition, season, from_date, to_date, limit | `QueryService.searchMatches` |
| `head_to_head` | H2H record + match list between two teams | team_a*, team_b*, competition, season | `QueryService.headToHead` |
| `team_statistics` | W/D/L and goals for a team, by venue | team*, season, competition, venue | `QueryService.teamStats` |
| `competition_standings` | League standings computed from results | season*, competition | `QueryService.standings` |
| `biggest_wins` | Largest-margin victories | limit, competition | `QueryService.biggestWins` |
| `player_search` | FIFA players by name/nationality/club/position/min overall | name, nationality, club, position, position_group, min_overall, limit | `QueryService.searchPlayers` |
| `top_players` | Highest-rated players, filterable | nationality, club, limit | `QueryService.topRated` |
| `aggregate_statistics` | Goals/match, home/away/draw rates | season, competition | `QueryService.aggregate` |
| `natural_language_query` | Free-text question routing | question* | `NaturalLanguage.answer` |
| `dataset_info` | Loaded file/match/player counts, competitions | (none) | `QueryService.datasetInfo` |

(* = required arg)

## Data schema

- **Match** record: competition, homeTeam, awayTeam, homeGoals, awayGoals, season, round, stage, date, sourceFile, homeKey, awayKey.
- **Player** record: id, name, age, nationality, overall, potential, club, position, jerseyNumber, height, weight.
- **SoccerData**: matches (deduped), players, rawCounts (per-file), fileCompetitions.

## CLI

`java -jar brazilian-soccer-mcp.jar [--data-dir <dir>] [--help]` — defaults to `data/kaggle`. (`Main.java`)

# Interfaces

## MCP protocol (JSON-RPC over stdio, one message per line)

| Method | Returns | Handler |
|--------|---------|---------|
| initialize | protocolVersion 2024-11-05, capabilities.tools, serverInfo | `BSMCPServer.m:replyForMessage:` |
| notifications/initialized (notification) | no reply | `BSMCPServer.m:replyForMessage:` |
| ping | `{}` | `BSMCPServer.m:replyForMessage:` |
| tools/list | array of tool definitions with inputSchema | `BSMCPServer.m:replyForMessage:` |
| tools/call | `{content:[{type:text,text}], isError}` | `BSMCPServer.m:toolCallReply:requestID:` |

## MCP tools (6)

| Tool | Purpose | Required args |
|------|---------|---------------|
| search_matches | Find matches by team/opponent/venue/competition/season/date range (newest first) | — |
| team_record | W/D/L record and goals for a team | team |
| head_to_head | Head-to-head record + recent meetings between two teams | team_a, team_b |
| search_players | FIFA player search by name/nationality/club/position/min rating/brazilian-clubs-only | — |
| competition_standings | League table computed from matches (3-1-0) | competition, season |
| league_statistics | Avg goals/match, home/draw/away rates, biggest wins | — |

## Library API (data store)

`matchesMatchingFilter:totalCount:`, `recordForTeam:filter:`, `standingsForCompetition:season:`, `statisticsForFilter:`, `playersMatchingFilter:totalCount:`, `canonicalCompetitionForQuery:`, `+normalizeDateString:`.

## Data schema (in-memory)

- **BSMatch**: date, competition, season, stage, homeTeam/awayTeam, homeKey/awayKey, homeGoals, awayGoals.
- **BSPlayer**: name, age, nationality, overall, potential, club, clubKey, position, jerseyNumber, value, preferredFoot.

## Data sources (6 CSVs under data/kaggle/)

Brasileirao_Matches, Brazilian_Cup_Matches, Libertadores_Matches, novo_campeonato_brasileiro, BR-Football-Dataset (matches); fifa_data (players). Cross-file duplicate matches are de-duplicated (±1 day tolerance).

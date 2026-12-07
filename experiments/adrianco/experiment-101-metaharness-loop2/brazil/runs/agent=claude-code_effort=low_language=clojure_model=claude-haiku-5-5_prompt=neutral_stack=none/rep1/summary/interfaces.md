# Interfaces

## MCP tools (JSON-RPC 2.0 over stdio)

Protocol methods: `initialize`, `ping`, `tools/list`, `tools/call`. Protocol version `2024-11-05`.

| Tool | Purpose | Key args | Handler |
|------|---------|----------|---------|
| find_matches | Matches by team/opponent/competition/season/date range, newest first | team, opponent, venue, competition, season, from, to, limit | `mcp.clj:call-tool` → `query/find-matches` |
| team_record | W/D/L, goals for/against, win rate | team (req), season, competition, venue | `query/team-record` |
| head_to_head | Matches + record between two teams | team (req), opponent (req), season, competition | `query/head-to-head` |
| standings | League table computed from matches | season (req), competition | `query/standings` |
| biggest_wins | Largest winning margins | team, competition, season, limit | `query/biggest-wins` |
| match_statistics | Avg goals/match, home/draw/away rates | team, competition, season | `query/match-statistics` |
| venue_ranking | Teams ranked by home/away win rate | venue, min_matches, competition, season, limit | `query/venue-ranking` |
| search_players | FIFA players by name/nationality/club/position/min rating | name, nationality, club, position, min_overall, limit | `players/search-players` |
| club_squads | Player count + avg overall per club for a nationality | nationality, clubs | `players/club-summary` |
| player_club_record | Cross-file: a player's club and that club's match record | player (req), season, competition | `players/player-club-record` |

## CLI

`clojure -M:run [data-dir]` — serve MCP over stdio (data dir defaults to `$BRAZIL_SOCCER_DATA` or `data/kaggle`).
`clojure -M:test` — run the full test suite.

## Data schema (in-memory)

- **match**: `{:date LocalDate :competition str :round str :home {:name :base :state} :away {...} :home-goals int :away-goals int :season int :source str}`
- **player**: `{:name :age :nationality :overall :potential :club :position :jersey}`
- **competition keys**: `brasileirao-a`, `brasileirao-b`, `brasileirao-c`, `copa-do-brasil`, `libertadores`

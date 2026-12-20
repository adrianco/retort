# Interfaces

## MCP protocol (stdio JSON-RPC 2.0)

| Method | Handler | Notes |
|--------|---------|-------|
| initialize | `soccer.clj:respond` | Negotiates protocolVersion, advertises `tools` capability |
| ping | `soccer.clj:respond` | Returns `{}` |
| tools/list | `soccer.clj:respond` | Returns the 5-tool `catalog` |
| tools/call | `soccer.clj:call-tool` | Validates args against inputSchema, dispatches to `query` |
| notifications/initialized (notification) | `soccer.clj:respond` | No `:id` ⇒ no response |

## MCP tools (from `catalog`)

| Tool | Returns | Key arguments |
|------|---------|---------------|
| matches | summary stats + record + paged results (newest first) | team, opponent, season, from, to, competition, venue, derby, stage, source, order(latest/oldest/margin), limit, offset |
| standings | calculated table (points/wins/draws/losses/GF/GA/diff/winRate) | team, competition, season, venue, order(points/goals/rate), limit, offset |
| analysis | goals-per-match & home-win fraction, grouped | team, groupBy(season/competition/venue), + filters |
| club | FIFA roster joined to filtered match record | team (required), season, + filters |
| players | FIFA snapshot sorted by Overall | name, club, nationality, position(code or "forward"), minRating, limit, offset |

## Data schema (derived in-memory)

- Match map: `{:source :competition :season :date :round :stage :home :away :home_goal :away_goal}` (+ `:arena` for history, `:details`/`:scoreSource` where applicable).
- Player map: raw FIFA CSV columns + derived `clubKey`, `nameKey`, `countryKey`, numeric `Overall`/`Potential`.
- Datasets: `Brasileirao_Matches`, `Brazilian_Cup_Matches`, `Libertadores_Matches`, `novo_campeonato_brasileiro`, `BR-Football-Dataset`, `fifa_data`.

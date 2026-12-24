# Interfaces

## MCP tools (JSON-RPC 2.0 over stdio)

Protocol methods: `initialize`, `ping`, `tools/list`, `tools/call`, plus `notifications/*` (ignored). 12 tools registered (`mcp.clj:tools`):

| Tool | Returns | Query fn |
|------|---------|----------|
| find_matches | `{matches}` | `query.clj:find-matches` |
| head_to_head | `{a,b,matches,a-wins,b-wins,draws}` | `query.clj:head-to-head` |
| team_stats | `{matches,wins,draws,losses,goals-for,goals-against}` | `query.clj:team-stats` |
| standings | ordered rows `{name,played,won,drawn,lost,points,goal-difference,position}` | `query.clj:standings` |
| search_players | `{players}` | `query.clj:search-players` |
| top_players | `{players}` | `query.clj:top-players` |
| biggest_wins | `{matches}` | `query.clj:biggest-wins` |
| average_stats | `{matches,avg-goals-per-match,home-win-rate,draw-rate}` | `query.clj:averages` |
| latest_match | `{match}` | `query.clj:latest-match` |
| derby_matches | `{matches}` | `query.clj:derby-matches` |
| team_competitions | `{competitions}` | `query.clj:team-competitions` |
| data_summary | `{matches,players,sources}` | counts over `db` |

## CLI

`clojure -M:run [-- --data-dir DIR]` — `--data-dir` defaults to `data/kaggle`; `--help` prints usage.

## Data schema (unified in-memory records)

- **match**: `competition`, `home`/`away` (display), `home-key`/`away-key` (normalized), `home-goals`/`away-goals`, `date` (LocalDate), `season`, plus source-specific extras (round, stage, corners, shots, venue, winner).
- **player**: `id`, `name`, `age`, `nationality`, `overall`, `potential`, `club`, `club-key`, `position`, `jersey`, `height`, `weight`, `preferred-foot`.
- `db` = `{:matches [...] :players [...] :sources {filename count}}` loaded from six CSVs.

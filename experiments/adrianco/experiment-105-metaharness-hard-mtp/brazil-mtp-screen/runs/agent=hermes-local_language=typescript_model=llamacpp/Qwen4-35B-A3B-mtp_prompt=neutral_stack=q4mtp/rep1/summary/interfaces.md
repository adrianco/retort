# Interfaces

## HTTP routes

(none) — this is an MCP stdio server, not an HTTP service.

## MCP tools

Registered in `src/server.ts:createServer` via `server.registerTool`. All return
`{ content: [{ type: "text", text }] }` (errors set `isError: true`).

| Tool | Key inputs | Returns | Handler calls |
|------|-----------|---------|---------------|
| `list_data_sources` | (none) | Overview of all six datasets | `formatDataOverview(store)` |
| `search_matches` | team, home_team, away_team, opponent, competition, season, date_from/to, round, stage, source, derby_only, limit | Matches with date/score/competition | `searchMatches` |
| `head_to_head` | team_a, team_b, competition?, season?, date_from/to?, limit? | Matches + W/D/L summary | `headToHead` |
| `list_derbies` | (none) | Tracked rivalries + match counts | `derbyList` |
| `team_stats` | team, season?, competition?, venue(home/away/all)? | W/D/L, goals, win rate | `teamStats` |
| `team_competitions` | team | Per-competition records/seasons/sources | `teamCompetitions` |
| `standings` | competition?, season | League table (3pts/win, tie-breakers) | `computeStandings` |
| `relegations` | competition?, season | Inferred bottom-4 dropouts | `inferRelegation` |
| `dataset_stats` | competition?, season?, compare_seasons?, top_n? | Avg goals, win rates, biggest wins | `datasetStats` |
| `team_rankings` | metric (enum of 12), competition?, season?, min_matches?, limit?, brazilian_only? | Ranked teams by metric | `teamRankings` |
| `search_players` | name, nationality, club, position, position_family, min_overall/potential, club_in_match_data, brazilian_clubs_only, sort_by, limit | Matching FIFA players | `searchPlayers` |
| `player_details` | name | Full player profile (+ did-you-mean suggestions) | `findPlayersByName` / `searchPlayers` |
| `player_stats` | nationality?, club?, position_family?, min_overall/potential?, brazilian_clubs_only?, club_in_match_data? | Counts + avg ratings by club/nationality | `playerStats` |

Input schemas use `zod`. Competition strings resolve through
`resolveCompetitionFamily`; unknown values return an error result.

## CLI commands

| Command | Behaviour |
|---------|-----------|
| `npm start` (`node dist/server.js [dataDir]`) | Launch MCP server on stdio; optional data-dir arg, `BRAZILIAN_SOCCER_DATA_DIR` env override |
| `npm run demo` (`node dist/demo.js [dataDir]`) | Print 25 spec sample questions with formatted answers |
| `npm run build` | `tsc -p tsconfig.build.json` |
| `npm run typecheck` | `tsc --noEmit` |
| `npm test` | build then `node --test tests/` |

## Library API

`createServer(store: DataStore): McpServer` and the `DataStore` class are the main
exported surfaces; the `queries.ts` and `format.ts` functions (listed in modules.md)
form a pure, independently callable query/render layer.

## Data schema

Six CSVs in `data/kaggle/` are normalised into the `src/types.ts` records:

- **MatchRecord** — `id`, `source` (brasileirao|cup|libertadores|brfootball|historic),
  `competition`, `family` (brasileirao|copa-do-brasil|libertadores|serie-b|serie-c),
  `date` (ISO|null), `time`, `season`, `round`, `stage`, `home`/`away` (`TeamRef`),
  `homeGoals`/`awayGoals` (nullable), `venue`, `declaredWinner`, `stats` (`MatchStats`|null), `raw`.
- **TeamRef** — `raw`, `display`, `key` (normalised), `state`.
- **PlayerRecord** — `id`, `name`, `nameKey`, `age`, `nationality`, `overall`,
  `potential`, `club`, `clubKey`, `position`, `positionFamily`, physical/contract fields,
  `skills` map, `positionRatings` map, `raw`.
- **StandingRow**, **RecordSummary**, **DataSourceInfo** — computed/aggregate shapes.

Canonical match set deduplicates overlapping files by choosing one primary source per
(competition family, season); all raw rows remain reachable via the `source` filter.

# Modules

Surface: an MCP (Model Context Protocol) server, `brazilian-soccer-mcp`, that loads six Kaggle CSV datasets (~24k matches, 18,207 FIFA players) into memory at startup and exposes 15 MCP tools answering natural-language questions about Brazilian soccer (matches, teams, players, competitions, standings, derbies and aggregate statistics) over stdio.

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.go | CLI entry: flags (`-data`, `-check`, `-version`), dataset-dir resolution, builds store + server, serves MCP over stdio | `main()`, `resolveDataDir()`, `requireDatasetDir()` |
| internal/store/model.go | Data types for matches, players, teams, stats; competition constants/display map | `Match`, `Player`, `TeamInfo`, `MatchStats`, `FileStats`, `CompInfo`, `Match.Winner()`, `Comp*` consts, `CompetitionDisplay` |
| internal/store/store.go | In-memory DB with team/season/comp/source indexes; team directory + competition metadata | `Store`, `NewStore()`, `MatchesAll()`, `PlayersAll()`, `MatchesForKey()`, `TeamDirectory()`, `Competitions()`, `MatchesFor()`, `SortedSeasons()` |
| internal/store/load.go | CSV parsing/normalization for each of the six files; FIFA skill columns; position groups | `PositionGroup()`, `(*Store).loadBrasileirao/loadNovoCampeonato/loadCopaDoBrasil/loadLibertadores/loadBRFootball/loadFIFAPlayers`, `buildMatch()` |
| internal/query/query.go | Query engine core: team resolution, match filtering, match views | `Engine`, `New()`, `ResolveTeam()`, `MatchViewFor()`, `MatchFilter`, `MatchView`, `TeamResolution` |
| internal/query/matches.go | Match search, head-to-head, derby matches, team/competition listing, dataset info | `SearchMatches()`, `HeadToHead()`, `DerbyMatches()`, `ListRivalries()`, `ListTeams()`, `ListCompetitions()`, `DatasetInfo()`, `ResolveCompetition()`, `IsCup()` |
| internal/query/stats.go | Team statistics, league standings, cup summaries, competition aggregates, season comparison | `TeamStats()`, `Standings()`, `CupSummary()`, `CompetitionStats()`, `CompareSeasons()` |
| internal/query/players.go | FIFA player search, player details, cross-file club profile | `SearchPlayers()`, `PlayerDetails()`, `ClubProfile()` |
| internal/query/rivalries.go | Traditional-rivalry (derby) definitions and resolution | `rivalryFor()`, `ResolveRivalry()` |
| internal/mcpserver/server.go | Builds the MCP server, server identity and LLM-facing instructions | `New()`, `ServerName`, `ServerVersion` |
| internal/mcpserver/tools.go | Declares the 15 MCP tools with JSON-schema input structs and handlers | `registerTools()`, input structs (`searchMatchesIn`, `headToHeadIn`, ...) |
| internal/mcpserver/format.go | Renders each query result as human-readable MCP text content | `formatSearchMatches()`, `formatH2H()`, `formatTeamStats()`, `formatStandings()`, `formatCupSummary()`, `formatCompetitionStats()`, `formatPlayerSearch()`, ... |
| internal/textutil/teamname.go | Team-name normalization (accents, state suffixes, generic tokens, key families) | `NormalizeTeam()`, `TeamKeys`, `KeysIntersect()`, `(TeamKeys).WithFamily/Specific/Has` |
| internal/textutil/fold.go | Accent folding and BOM stripping for accent-insensitive matching | `FoldAccents()`, `StripBOM()` |
| internal/textutil/date.go | Multi-format date parsing (ISO, DD/MM/YYYY, with time) and display formatting | `ParseDate()`, `ParseKickoff()`, `FormatDate()` |
| main_test.go | CLI/integration tests (`-check`, data-dir resolution) | 3 test functions |
| internal/mcpserver/server_test.go | MCP tool registration/handler tests | 11 test functions |
| internal/query/query_test.go | Query-engine unit tests | 36 test functions |
| internal/query/bdd_test.go | Gherkin-style BDD scenario tests (match queries, team stats) | 2 test functions |
| internal/store/store_test.go | Store loading/indexing tests | 8 test functions |
| internal/textutil/textutil_test.go | Normalization/date/fold tests | 9 test functions |

Datasets live under `data/kaggle/` (six input CSVs) and are read-only inputs, not source.

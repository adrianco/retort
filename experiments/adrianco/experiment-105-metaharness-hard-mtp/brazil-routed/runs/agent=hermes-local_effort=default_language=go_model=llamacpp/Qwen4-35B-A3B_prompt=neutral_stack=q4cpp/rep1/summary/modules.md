# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| main.go | CLI entry: `serve`/`query`/`info` subcommands, data-dir resolution | `main()`, `runServe()`, `runQuery()`, `runInfo()`, `resolveDataDir()` |
| mcp/protocol.go | JSON-RPC 2.0 wire types and error codes, protocol-version constants | `ToolDef`, `ProtocolVersionLatest`, `CodeParseError`/`CodeInvalidParams`/…, `newResponse()`, `newError()` |
| mcp/server.go | MCP server: stdio JSON-RPC loop, method dispatch, initialize/handshake | `Server`, `NewServer()`, `Serve()`, `SetLogger()`, `ServerName`, `ServerVersion` |
| mcp/tools.go | Tool/resource definitions and the tool dispatch switch; argument coercion | `ToolNames()`, `CallTool()`, `toolDefs` (10 tools), `resources` (3) |
| internal/dataset/types.go | Typed records and indexes for matches/players/teams/competitions | `Dataset`, `Match`, `Player`, `TeamInfo`, `CompetitionInfo`, `Comp*` consts, `IsLeagueFormat()`, `SeasonKey()` |
| internal/dataset/load.go | Load + parse the six CSVs, canonicalize, deduplicate, build indexes | `LoadAll()`, `parseCSVLines()` |
| internal/normalize/normalize.go | Deterministic name/date/number normalization and team-key canonicalization | `NormalizeTeamKey()`, `DisplayFor()`, `FoldQuery()`, `FoldAccents()`, `ParseDate()`, `ParseSeason()`, `ParseGoals()`, `ParseInt()`, `IsKnownTeamKey()` |
| internal/graph/graph.go | In-memory knowledge graph over the dataset; derby detection | `Graph`, `New()`, `Summary()`, `IsDerby()`, `MatchesOf()`, `PlayersOfClub()`, `TeamKeysWithPlayers()`, `NormalizeClubKey()` |
| internal/query/engine.go | Query engine core: team/competition resolution, shared record/formatting helpers | `Engine`, `NewEngine()`, `ResolveTeam()`, `ResolveCompetition()`, `MatchView`, `Record`, `ResolutionError` |
| internal/query/matches.go | Match search and head-to-head queries | `SearchMatches()`, `HeadToHead()`, `MatchFilter`, `MatchSearchResult`, `HeadToHeadResult` |
| internal/query/players.go | FIFA player search and single-player detail lookup | `SearchPlayers()`, `GetPlayer()`, `PlayerFilter`, `PlayerSearchResult`, `PlayerDetailResult` |
| internal/query/stats.go | Competition aggregates, biggest wins, graph/dataset summaries | `CompetitionStats()`, `BiggestWins()`, `GraphSummaryText()`, `DatasetInfoText()`, `CompStatsResult`, `BiggestWinsResult` |
| internal/query/teams.go | Team stats, calculated standings (league + knockout), team/competition listings | `TeamStats()`, `Standings()`, `ListTeams()`, `ListCompetitions()`, `StandingsResult`, `TeamStatsResult` |
| internal/dataset/load_test.go | Loader tests (every file loads, missing-file failure, CSV parsing) | 3 test functions |
| internal/normalize/normalize_test.go | Normalization tests (team-key variants, accents, date/season/goal parsing) | 7 test functions |
| internal/graph/graph_test.go | Graph node/edge counts, team-match consistency, club players, derbies | 4 test functions |
| internal/query/query_test.go | Engine unit tests across every query method and performance budgets | 18 test functions |
| mcp/server_test.go | MCP protocol tests (handshake, version negotiation, tools/resources, errors, EOF) | 9 test functions |
| scenarios_test.go | BDD-style end-to-end scenarios from the spec's sample questions | 28 test functions |

Data inputs (not code): `data/kaggle/*.csv` — the six provided Kaggle datasets consumed by `LoadAll()`.

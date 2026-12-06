# Architecture summary — brazilian-soccer-mcp (Go)

*(run-summary skill not invoked inline; concise hand-written summary from the source tree.)*

A stdlib-only Go MCP server (no third-party dependencies; `go.mod` declares only `go 1.24`).

## Modules

| Path | Responsibility |
|------|----------------|
| `cmd/brazilian-soccer-mcp/main.go` | Entrypoint. Loads 6 CSVs from `-data` (default `data/kaggle`), then serves MCP JSON-RPC 2.0 newline-delimited on stdin/stdout. Diagnostics go to stderr (stdio transport keeps stdout protocol-only). |
| `internal/mcp/server.go` | JSON-RPC 2.0 dispatch: `initialize`, `ping`, `tools/list`, `tools/call`, `notifications/*`. Protocol rev `2024-11-05`. |
| `internal/mcp/tools.go` | 10 tool definitions + `callTool` dispatch + arg coercion (`argStr/argInt/argDate`) and `MatchView` projection. |
| `internal/data/data.go` | Per-file CSV loaders normalizing 5 match files + FIFA players into `model.Match`/`model.Player`. Handles BOM, quoting, float goals, "NA", DD/MM/YYYY vs ISO dates, CRLF, state-suffixed names. |
| `internal/normalize/normalize.go` | Team-name normalization: accent folding, state-suffix handling, state-aware matching; `CompetitionMatches`. |
| `internal/query/query.go` | `SearchMatches`, `HeadToHead` over in-memory matches. |
| `internal/query/stats.go` | `TeamStats`, `Standings` (3-1-0, sorted pts/GD/GF), `LeagueStats`, `BiggestWins`, `ListTeams`, `ListCompetitions`. |
| `internal/query/players.go` | `SearchPlayers` (name/nationality/club/position/rating filters, sortable), `GetPlayer`. |
| `internal/model/model.go` | Shared `Match`, `Player`, `HeadToHead`, `TeamStats`, `StandingRow`, `LeagueStats` types. |

## Flow

`main` → `data.LoadAll(dir)` → `query.New(matches, players)` → `mcp.New(q)` → read-eval-respond loop over stdin lines → `Server.HandleMessage` → `callTool` → `query.*` → JSON-projected result.

## Tests

- Unit: `normalize` (9), `data` (4), `query` (13), `mcp/server` (16) — fixtures replicate each file's format quirks.
- Integration: `integration/integration_test.go` (6) — BDD-style scenarios against the real data, including the spec's performance budgets and cross-file player+match queries.
- 48 test functions total, 0 skipped. `test_coverage=0.847`, `defect_rate=1.0` (build + tests pass).

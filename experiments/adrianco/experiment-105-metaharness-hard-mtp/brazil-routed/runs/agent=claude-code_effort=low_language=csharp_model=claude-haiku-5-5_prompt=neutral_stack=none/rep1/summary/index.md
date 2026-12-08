# Architecture Summary

Brazilian Soccer MCP server, C# / .NET, two projects + one test project.

## Modules

- **BrazilianSoccer.Core** — domain + data layer (no MCP dependency)
  - `Data/SoccerDataset.cs` — loads all six Kaggle CSVs, normalizes, de-duplicates
    fixtures (competition|season|club-pair|score within a 3-day window), skips
    unplayed rows. Exposes `Matches`, `Players`, `Teams`, per-file load summaries.
  - `Data/TeamRegistry.cs` — team-name normalization (state suffixes, accent folding,
    canonical keys), `Candidates()`, `IsKnownClub()`.
  - `Data/Competitions.cs` — competition resolution / free-text matching, league test.
  - `Data/Models.cs`, `Data/DataLocator.cs` — records and data-dir resolution.
  - `Csv/CsvReader.cs` — quoted-field CSV reader → header-keyed rows.
  - `Query/SoccerQueries.cs` — match search, team record, head-to-head, standings
    (3-1-0 points), league stats, team ranking. Team resolution with ambiguity handling.
  - `Query/PlayerQueries.cs` — FIFA player search (name/nationality/club/position/
    overall), Brazilian-players-by-club cross-file aggregation.
  - `Query/Results.cs` — result record types.

- **BrazilianSoccer.Mcp** — MCP protocol + tool surface
  - `Protocol/McpServer.cs` — newline-delimited JSON-RPC 2.0 over stdio; implements
    `initialize`, `ping`, `tools/list`, `tools/call`, notifications; protocol 2024-11-05.
  - `Tools/SoccerTools.cs` — 9 tools with JSON input schemas: `find_team`,
    `search_matches`, `team_record`, `head_to_head`, `standings`, `league_stats`,
    `rank_teams`, `search_players`, `brazilian_players_by_club`. Errors become isError.
  - `Program.cs` — entrypoint; `--data-dir`/env/auto-locate, loads dataset, runs server.

## Flow

stdin → McpServer.HandleMessage → SoccerTools.Call(name, args) → SoccerQueries /
PlayerQueries over the in-memory SoccerDataset → formatted text → JSON-RPC result on stdout.

## Tests

`tests/BrazilianSoccer.Tests` — xunit, 66 tests across CSV reading, dataset loading,
team registry, soccer queries, player queries, competition/standings, and the MCP
server protocol. All pass (0 skipped).

# Interfaces

## MCP transport

Executable `soccer-mcp` serves MCP over stdio (newline-delimited JSON-RPC 2.0).
Data directory resolved from `--data <dir>`, else `$SOCCER_DATA_DIR`, else `./data/kaggle`.
stdout carries protocol messages only; diagnostics go to stderr.

## JSON-RPC methods (`MCPServer.swift`)

| Method | Returns |
|--------|---------|
| `initialize` | protocolVersion `2024-11-05`, `capabilities.tools`, serverInfo |
| `ping` | `{}` |
| `tools/list` | descriptors for all 7 tools |
| `tools/call` | `{content: [{type:text}], isError}` |
| (notifications, e.g. `notifications/initialized`) | no reply |

## MCP tools (`ToolRegistry.swift`)

| Tool | Purpose | Key args |
|------|---------|----------|
| `search_matches` | Find matches by team/opponent/competition/season/date/venue | team, opponent, competition, season, date_from, date_to, venue, limit |
| `team_record` | W/D/L record, goals for/against, win rate | team (req), season, competition, venue |
| `head_to_head` | Head-to-head record + match list between two teams | team (req), opponent (req), competition, season, limit |
| `standings` | League table computed from matches (3/1/0 pts) | season (req), competition |
| `league_stats` | Aggregate stats: goals/match, home/draw/away rates, biggest wins | competition, season, team |
| `search_players` | FIFA players by name/nationality/club/position/min_overall | name, nationality, club, position, min_overall, limit |
| `team_overview` | Cross-dataset: match record + top-rated FIFA players | team (req), season |

## Library API (SoccerCore)

- `DataLoader.load(directory:) -> DataSet` — loads 5 match CSVs + FIFA players, dedupes.
- `SoccerDatabase`: `findMatches`, `teamRecord`, `headToHead`, `standings`, `leagueStats`, `biggestWins`, `searchPlayers`.
- `TextNormalizer`: `fold`, `team(_:uf:)`, `isoDay`. `TeamRef.isMatched(by:)`.

## Data schema

- `Match`: date (yyyy-MM-dd), season (Int), competition, round?, home/away (`TeamRef`), homeGoals/awayGoals.
- `Player`: id, name, age?, nationality, overall, potential?, club, position, jerseyNumber?, height, weight, preferredFoot, value, wage.
- `TeamRef`: base (folded), state? (UF code), display.

## HTTP routes / CLI subcommands

(none — the only CLI surface is the stdio MCP loop and the `--data` flag.)

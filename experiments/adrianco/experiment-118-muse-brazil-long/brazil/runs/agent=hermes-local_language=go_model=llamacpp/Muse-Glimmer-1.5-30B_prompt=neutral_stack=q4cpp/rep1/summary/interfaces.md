# Interfaces

## MCP transport

Stdio JSON-RPC 2.0 server (`ServeStdio`, newline-delimited). Methods handled in `mcp.go:(*Store).handle`:

| Method | Returns | Notes |
|--------|---------|-------|
| `initialize` | protocolVersion, capabilities.tools, serverInfo | defaults version to `2024-11-05` |
| `tools/list` | `{tools: [...]}` | 12 tool definitions with JSON input schemas |
| `tools/call` | tool content (`text` + `structuredContent`) | dispatches via `callTool` |
| `ping` | `{}` | |
| `notifications/*` | (no response) | notifications swallowed |
| unknown | error `-32601` | |

## MCP tools (`toolDefs` / `callTool`)

| Tool | Purpose | Backing query |
|------|---------|---------------|
| `search_matches` | matches by team/opponent/competition/season/date range, paged | `SearchMatches` |
| `head_to_head` | H2H record + matches between two teams | `HeadToHead` |
| `team_stats` | W/D/L, goals, points, home/away splits | `TeamStats` |
| `standings` | league table computed from match results | `Standings` |
| `search_players` | FIFA players by name/nationality/club/position/min overall | `SearchPlayers` |
| `top_players` | highest-rated players, optional filters | `SearchPlayers` |
| `dataset_stats` | avg goals, home/draw/away win rates, top scorer | `DatasetStats` |
| `biggest_wins` | largest goal-margin matches | `BiggestWins` |
| `team_competitions` | competitions a team appears in, with counts | `TeamCompetitions` |
| `list_competitions` | distinct competitions in loaded data | — |
| `dataset_info` | match/player/per-file counts | — |
| `ask` | natural-language question dispatch | `Ask` |

## Data schema

`Match`: date, home/away team, home/away goals, season, round, competition, stage, source, venue, states, optional corner/shot pointers.
`Player`: id, name, age, nationality, overall, potential, club, position, jersey, height, weight.

Loaded from `data/kaggle/`: Brasileirao_Matches.csv, Brazilian_Cup_Matches.csv, Libertadores_Matches.csv, BR-Football-Dataset.csv, novo_campeonato_brasileiro.csv, fifa_data.csv (23,953 matches + 18,207 players at runtime).

## CLI

`main` reads `-data=<dir>` / `-data <dir>` flag or `DATA_DIR` env (default `data/kaggle`), then serves on stdio.

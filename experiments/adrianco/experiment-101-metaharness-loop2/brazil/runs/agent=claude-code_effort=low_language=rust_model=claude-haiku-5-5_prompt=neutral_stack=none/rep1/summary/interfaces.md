# Interfaces

## MCP protocol (JSON-RPC 2.0 over stdio)

| Method | Returns | Handler |
|--------|---------|---------|
| `initialize` | protocolVersion `2024-11-05`, capabilities, serverInfo | `mcp.rs:handle_message` |
| `ping` | `{}` | `mcp.rs:handle_message` |
| `tools/list` | array of tool definitions | `tools.rs:definitions` |
| `tools/call` | `{content:[{type:text,...}], isError}` | `mcp.rs:call_tool` → `tools.rs:call` |

## MCP tools (via `tools/call`)

| Tool | Purpose | Handler |
|------|---------|---------|
| `search_matches` | Find matches by team/opponent/venue/competition/season/round/date range | `tools.rs:search_matches` → `db.find_matches` |
| `team_stats` | W/D/L record, goals, home/away split for a team | `tools.rs:team_stats` → `db.team_record` |
| `head_to_head` | Head-to-head record between two teams | `tools.rs:head_to_head` → `db.head_to_head` |
| `standings` | League table computed from match results (3 pts/win) | `tools.rs:standings` → `db.standings` |
| `league_stats` | Avg goals/match, home/away/draw rates | `tools.rs:league_stats` → `db.league_stats` |
| `biggest_wins` | Largest winning margins | `tools.rs:biggest_wins` → `db.biggest_wins` |
| `search_players` | FIFA player search by name/nationality/club/position/min_overall | `tools.rs:search_players` → `db.search_players` |
| `dataset_info` | Loaded files, record counts, competitions, seasons | `tools.rs:dataset_info` |

## CLI

`brazilian-soccer-mcp [--data-dir <path>]` — data dir also from `BRAZILIAN_SOCCER_DATA_DIR`, default `data/kaggle`.

## Data schema

- `Match`: date, competition, season, round?, stage?, home, away, home_goals, away_goals, source.
- `Player`: id, name, age, nationality, overall, potential, club, position, jersey_number?, preferred_foot, value, wage.
- Data source: CSVs in `data/kaggle/` — `Brasileirao_Matches.csv`, `Brazilian_Cup_Matches.csv`, `Libertadores_Matches.csv`, `BR-Football-Dataset.csv`, `novo_campeonato_brasileiro.csv`, `fifa_data.csv`.

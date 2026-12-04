# Interfaces

## MCP protocol (JSON-RPC 2.0 over stdio)

| Method | Returns | Handler |
|--------|---------|---------|
| `initialize` | protocolVersion, capabilities, serverInfo | `server.py:handle_message` |
| `ping` | `{}` | `server.py:handle_message` |
| `tools/list` | `{tools: [...]}` | `server.py:handle_message` |
| `tools/call` | `{content:[{type:text,...}], isError}` | `server.py:call_tool` |

## MCP tools (`tools/call`)

| Tool | Purpose | Handler |
|------|---------|---------|
| `ask` | Natural-language question → answer | `server.py:_tool_ask` → `nl.ask` |
| `search_matches` | Matches by team/opponent/competition/season/date/venue | `server.py:_tool_search_matches` → `Dataset.search_matches` |
| `team_record` | W/D/L record, goals, win rate for a team | `_tool_team_record` → `Dataset.team_record` |
| `head_to_head` | Head-to-head record between two teams | `_tool_head_to_head` → `Dataset.head_to_head` |
| `standings` | League table computed from matches | `_tool_standings` → `Dataset.standings` |
| `season_stats` | Goals/match, home/draw/away rates | `_tool_season_stats` → `Dataset.season_stats` |
| `biggest_wins` | Largest winning margins | `_tool_biggest_wins` → `Dataset.biggest_wins` |
| `rank_teams` | Teams ranked by win rate (home/away/any) | `_tool_rank_teams` → `Dataset.rank_teams` |
| `search_players` | FIFA players by name/nationality/club/position/rating | `_tool_search_players` → `Dataset.search_players` |
| `players_by_club` | Clubs ranked by player count | `_tool_players_by_club` → `Dataset.players_by_club` |

## CLI

`python -m soccer_mcp [data_dir]` — loads CSVs (default `$SOCCER_DATA_DIR` or `<repo>/data/kaggle`) and serves MCP over stdin/stdout. Console script: `soccer-mcp`.

## Data schema (internal dataclasses)

- `Match`: date, competition, season, home, away, home_goals, away_goals, stage, source, home_state, away_state, home_id, away_id; `.result` → home/away/draw.
- `Player`: id, name, age, nationality, overall, potential, club, position, jersey_number, value, wage, preferred_foot, contract_valid_until.
- Source CSVs: `Brasileirao_Matches.csv`, `Brazilian_Cup_Matches.csv`, `Libertadores_Matches.csv`, `BR-Football-Dataset.csv`, `novo_campeonato_brasileiro.csv`, `fifa_data.csv` (all under `data/kaggle/`).

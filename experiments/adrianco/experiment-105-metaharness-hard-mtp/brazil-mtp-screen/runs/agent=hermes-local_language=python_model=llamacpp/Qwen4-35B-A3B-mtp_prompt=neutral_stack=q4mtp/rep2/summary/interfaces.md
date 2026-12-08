# Interfaces

## MCP transport

JSON-RPC 2.0 over stdio (`soccer_mcp/mcp.py`). Methods: `initialize`,
`notifications/initialized`, `ping`, `tools/list`, `tools/call`,
`resources/list`, `resources/read`. Supports batch requests and notifications.

## MCP tools (12, registered in `server.py:build_server`)

| Tool | Purpose | Backing query |
|------|---------|---------------|
| `list_data_sources` | Describe the loaded datasets | `DataStore` metadata |
| `search_matches` | Matches by team/opponent/competition/season/date-range/venue/round/stage | `queries.iter_matches` |
| `head_to_head` | W/L/D between two teams | `queries.head_to_head` |
| `team_stats` | Team record, goals for/against, home/away splits | `queries.team_record` |
| `standings` | Season table computed from match results | `queries.standings` |
| `league_stats` | Aggregate league statistics | `queries.league_stats` |
| `biggest_wins` | Largest-margin matches | `queries.biggest_wins` |
| `search_players` | FIFA players by name/nationality/club/position/overall | `queries.search_players` |
| `player_details` | Full player profile + cross-file club context | `queries.player_details` |
| `club_report` | Combined club match record + roster | `queries.club_report` |
| `graph_query` | Triple-pattern knowledge-graph query | `graph.graph_query` |
| `graph_summary` | Node/edge counts by type | `graph.summary` |

## MCP resources

The 6 source CSVs under `data/kaggle/` are exposed as readable resources
(`resources/list` + `resources/read`): `Brasileirao_Matches.csv`,
`novo_campeonato_brasileiro.csv`, `Brazilian_Cup_Matches.csv`,
`Libertadores_Matches.csv`, `BR-Football-Dataset.csv`, `fifa_data.csv`.

## CLI

`python -m soccer_mcp` runs the stdio server; `--check` validates data loading.
Console script `soccer-mcp = soccer_mcp.server:main`.

## Data schema

`Match`: home/away team, score, competition, season, date, round/stage, venue.
`Player`: name, nationality, club, position, overall, potential, age.
Knowledge graph nodes: team, club, player, country, competition;
edges: `PLAYS_IN`, `FACED`, `PLAYS_FOR`, `NATIONALITY`.

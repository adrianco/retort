# Interfaces

## MCP / JSON-RPC methods (`src/rpc.rs`)

| Method | Behaviour |
|--------|-----------|
| `initialize` | Advertises protocolVersion `2024-11-05`, tools capability, serverInfo |
| `tools/list` | Returns the seven tool definitions with inputSchemas |
| `tools/call` | Dispatches to a tool; returns `{content:[{type:text,text}], isError}` |
| `ping` | Empty result |
| `notifications/*` | No response (notification) |

Errors use JSON-RPC codes: parse (-32700), invalid request (-32600), method not
found (-32601), invalid params (-32602). Tool-argument errors are surfaced as
`isError:true` in the result, not as protocol errors.

## Tools (`src/tools.rs`)

| Tool | Required args | Optional args | Returns |
|------|---------------|---------------|---------|
| `search_matches` | — | team, opponent, competition, season, date_from, date_to, venue, limit | Matches, most recent first |
| `team_record` | team | season, competition, opponent, venue | W/D/L, goals for/against, win rate, home/away split |
| `head_to_head` | team, opponent | competition, season, date range, limit | H2H record + recent meetings |
| `competition_standings` | competition, season | — | Computed league table (3pt win/1pt draw) |
| `league_stats` | — | match filters, top_wins | Avg goals/match, home/draw/away shares, biggest wins |
| `venue_ranking` | — | match filters, venue, min_matches, limit | Teams ranked by home/away win rate |
| `search_players` | — | name, nationality, club, position (code or group), min_overall, limit | Players sorted by overall rating |

## Data model (`src/data.rs`)

- `Match { date, competition, season, round, home, away, home_goals, away_goals, source }`
- `Player { name, age, nationality, overall, potential, club, position, value, wage }`
- `Dataset { matches, players, skipped_rows, duplicate_matches, sources }`

Loaded from six CSVs in `data/kaggle/`: `Brasileirao_Matches.csv`,
`novo_campeonato_brasileiro.csv`, `Brazilian_Cup_Matches.csv`,
`Libertadores_Matches.csv`, `BR-Football-Dataset.csv`, `fifa_data.csv`.

## CLI

`brazilian-soccer-mcp [DATA_DIR]` — DATA_DIR defaults to `$SOCCER_DATA_DIR` or
`data/kaggle`. Reads JSON-RPC lines from stdin, writes responses to stdout.

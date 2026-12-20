# Interfaces

## MCP protocol (JSON-RPC 2.0 over stdio)

| Method | Returns | Handler |
|--------|---------|---------|
| `initialize` | protocolVersion, capabilities.tools, serverInfo | `main.rs:rpc` |
| `ping` | `{}` | `main.rs:rpc` |
| `tools/list` | the single `soccer` tool schema | `main.rs:rpc` / `tool()` |
| `tools/call` | `{content:[{type:text,text:<json>}]}` | `main.rs:rpc` → `Db::query` |
| notifications (no `id`) | no reply (returns `None`) | `main.rs:rpc` |

Errors use JSON-RPC codes: `-32700` parse, `-32601` method not found, `-32602` invalid tool/arguments.

## The `soccer` tool (single tool, many modes)

`mode` (required): `matches` | `stats` | `standings` | `biggest_wins` | `players` | `profile`.

Filters: `team`, `opponent`, `competition`, `venue` (home/away), `season`, `seasons[]`,
`from`/`to` (ISO dates), `stage`, `derby` (bool), `played_only` (bool), `source` (raw CSV),
`group_by` (team/competition/season/venue), `sort` (points/goals/rate), `min_games`,
`limit`/`offset` (paging). Player filters: `name`, `nationality`, `club`, `position`, `details`.

## Data schema (internal)

`Game { home, away, date, season, cup, stage, score: Option<(i32,i32)>, source, fields }`.
Matches from the 4 competition CSVs + extended dataset are merged (dedup by cup/season/teams,
score-preferring) into `games`; raw rows kept in `raw` for `source=` queries.
Players are raw JSON objects from `fifa_data.csv`.

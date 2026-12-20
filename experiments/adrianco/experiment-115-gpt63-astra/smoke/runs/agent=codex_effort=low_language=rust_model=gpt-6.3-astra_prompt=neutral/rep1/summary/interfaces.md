# Interfaces

Transport: JSON-RPC 2.0 over stdin/stdout (MCP), one request per line (`main.rs:459-472`, `rpc()` at `main.rs:428`).

## MCP methods

| Method | Handler | Notes |
|--------|---------|-------|
| `initialize` | `rpc` | Negotiates protocolVersion, advertises `tools` capability, serverInfo `soccer-mcp` |
| `ping` | `rpc` | Returns `{}` |
| `tools/list` | `tools()` | Lists the 5 tools below with JSON input schemas |
| `tools/call` | `Graph::query()` | Dispatches by tool name; wraps result as text content, sets `isError` |
| notifications (no id) | `rpc` | Dropped (returns `None`), per MCP |

## Tools (`tools()` at main.rs:405; dispatch in `Graph::query()` at main.rs:270)

| Tool | Purpose | Key params |
|------|---------|------------|
| `matches` | Fixture search, latest first; head-to-head via `opponent`; `sort=margin` for biggest wins | team, opponent, venue, season, competition, stage, from, to, source, derbies, sort, details |
| `statistics` | W/L/D + goals + averages over scored fixtures; group_by/rank_by rankings | team, opponent, venue, season, competition, stage, from, to, source, derbies, group_by, rank_by |
| `standings` | Computed points table (3/1/0) from match results | season (req), competition (req) |
| `players` | FIFA player search by name/club substring, nationality, position | name, club, nationality, position, details |
| `team_profile` | Team match record + FIFA club roster | team (req), season, competition, group_by |

All tools accept `limit` (1–100, default 20) and `offset` for pagination (`page()` at main.rs:219).

## Data schema (derived, in-memory)

- `Game { h, a, c (competition), y (season), d (date), stage, score: Option<(u32,u32)>, raw }` — loaded/merged from the 5 match CSVs with dedup across overlapping feeds (`index` key, main.rs:181-207).
- `Player { name, club, nation, row }` — from `fifa_data.csv`, sorted by overall rating desc.
- `Record { w, l, d, gf, ga }` — aggregation accumulator (points, win_rate, output).

Team/competition/date strings are normalized (accent-folded, alias-mapped) via `fold()`, `team()`, `competition()`, `date()`.

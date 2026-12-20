# Interfaces

## MCP (JSON-RPC 2.0 over stdio)

| Method | Returns | Handler |
|--------|---------|---------|
| `initialize` | `protocolVersion`, `capabilities.tools`, `serverInfo` (negotiates 2024-11-05 / 2025-03-26 / 2025-06-18 / 2025-11-25) | `soccer.c:rpc` (249) |
| `ping` | `{}` | `soccer.c:rpc` (254) |
| `tools/list` | the `soccer_query` tool catalog | `soccer.c:rpc` (255) |
| `tools/call` | tool result `content[0].text` (JSON rows) with `isError` | `soccer.c:rpc` (256) |

Malformed JSON → `-32700`; missing method → `-32600`; unknown method → `-32601`; wrong tool/args → `-32602`.

## Tool

`soccer_query(sql: string)` — runs **one read-only SQLite SELECT** and returns rows as JSON text. Guarded by an authorizer (SELECT/READ only; `load_extension`/`writefile`/`readfile`/`fts3_tokenizer` denied), `PRAGMA query_only=on`, a progress-handler instruction budget, and 200-row / ~250 KB output caps with a `{"truncated":true}` marker.

## CLI

`./soccer "<SQL>"` — one-shot: runs the SQL argument, prints JSON rows (direct inspection path, `main` 279).

## Data schema (SQLite, in-memory)

- `raw(id, source, date, home, h, away, a, hg, ag, season, competition, stage, data)` — every imported match row; `data` is JSON of original CSV headers; `h`/`a` are normalized team keys.
- `players(id, name, normalized, age, nationality, overall, potential, club, club_key, position, data)` — FIFA snapshot (18,207 rows).
- `matches` — deduplicated fixtures derived from `raw`.
- `games(id, date, competition, season, stage, team, opponent, venue, gf, ga)` — two rows per fixture (home/away) for per-team aggregation.
- `records` / `standings` views — W/L/D, goals, points (3/1/0), rank via `row_number()`.
- `derbies` view — matches between seeded `rivals`.

`key()` SQL function folds Portuguese accents, strips state suffixes (`-SP`), and maps club aliases to canonical keys.

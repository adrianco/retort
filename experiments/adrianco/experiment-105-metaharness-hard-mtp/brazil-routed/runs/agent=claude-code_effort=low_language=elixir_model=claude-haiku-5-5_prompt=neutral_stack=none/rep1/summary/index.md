# Architecture summary — brazilian-soccer-mcp (Elixir)

A single OTP app (`:soccer_mcp`) implementing an MCP stdio server over the six
Kaggle CSVs. Clean layered design; each module carries a `Context:` header.

## Modules (`lib/soccer_mcp/`)

| Module | Role |
|--------|------|
| `CSV` | RFC-4180 byte-level CSV parser: quoted fields, `""` escapes, CRLF/LF, BOM. Returns header-keyed maps. |
| `Loader` | Reads the 6 CSVs, normalizes to match/player maps, drops bad rows, de-dupes cross-file matches (competition+home+away within a 7-day window). Parses ISO and Brazilian date formats. |
| `Team` | Team-name normalization → canonical keys (accent-folding, state-suffix stripping, alias table, state-variant disambiguation). `display/1` for output. |
| `Query` | Pure query/stats: `find_matches` (team/opponent/venue/competition/season/date/round, incl. cup-final heuristic), `record` (W/D/L + goals + win rate), `head_to_head`, `standings` (3/1/0 pts with tie-breaks), `league_summary` (avg goals, home/draw/away %, biggest wins), `search_players`. No I/O. |
| `Store` | GenServer holding loaded data in RAM (keeps lookups well under the 2 s target). Data dir configurable. |
| `Tools` | 7 MCP tool definitions (JSON-Schema) + handlers: `find_matches`, `team_record`, `head_to_head`, `standings`, `league_summary`, `search_players`. Validates args at the boundary, formats plain-text answers shaped like TASK.md examples; errors returned, never raised. |
| `Server` | JSON-RPC 2.0 / MCP stdio transport: `initialize`, `ping`, `tools/list`, `tools/call`; notifications get no response. `handle/2` is pure (tested); `run/2` is the blocking loop. |
| `Application` | Supervises `Store`. |
| `Mix.Tasks.SoccerMcp.Serve` | `mix soccer_mcp.serve` entrypoint for the stdio loop. |

## Flow

stdio line → `Server.process/2` → `Jason.decode` → `handle/2` → `Tools.call/3`
→ `Query.*` over `Store.data/0` → formatted text → JSON-RPC result.

## Tests (`test/soccer_mcp/`)

56 tests across csv/loader/team/query/tools/server, BDD-style (`Given/When/Then`
names), driven by in-memory fixtures (`test/support/fixtures.ex`). All pass
(`Finished in 1.7 seconds`), no skips. The agent also exercised the live server
over stdio against the real CSVs during the run.

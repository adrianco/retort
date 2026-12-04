# Architecture summary — brazilian-soccer-mcp (erlang)

A dependency-free OTP-27 escript MCP server. Layered, pure-functional; the only
side effects are CSV file reads at startup and stdio in the main loop.

## Modules

| Module | Role |
|--------|------|
| `soccer_mcp` | Entry point (`main/1`). Loads `data/kaggle` (default) into an in-memory `Db`, then reads newline-delimited JSON-RPC from stdin and writes replies to stdout. Sets UTF-8 io. |
| `soccer_mcp_server` | JSON-RPC 2.0 / MCP protocol. Pure `handle_line/2`: `initialize`, `ping`, `tools/list`, `tools/call`; notifications (no `id`) → `noreply`; proper `-32700/-32600/-32601/-32602` error codes. |
| `soccer_tools` | Tool catalogue (6 tools with JSON input schemas) + argument validation/coercion + dispatch into `soccer_query`. |
| `soccer_query` | Query engine over the loaded `Db`: match search, team record, head-to-head, standings, league stats, player search. All filtering/aggregation lives here. |
| `soccer_data` | Loads + normalises the 5 match CSVs and the FIFA players CSV into maps; canonicalises competition labels; cross-file dedupe of the same fixture. |
| `soccer_text` | Text utilities: name normalisation (accent/state-suffix stripping), fuzzy team matching, multi-format date parsing (ISO + DD/MM/YYYY), int coercion. |
| `soccer_csv` | Minimal RFC-4180-ish CSV parser (quoted fields, BOM strip handled upstream). |

## MCP tools exposed

`search_matches` (team/opponent/competition/season/date range/venue),
`team_record`, `head_to_head`, `competition_standings`, `league_stats`,
`search_players` (name/nationality/club/position group or code/min overall).

## Data flow

`main/1` → `soccer_data:load/1` → `{matches, players}` map → `loop/2` →
`soccer_mcp_server:handle_line/2` → `soccer_tools:call/3` → `soccer_query:*` →
JSON result wrapped in an MCP `tools/call` content block.

## Tests

4 EUnit suites (~108 assertions): `soccer_query_tests` (BDD Given/When/Then over
hand-computed fixtures), `soccer_dataset_tests` (integration against the real
Kaggle data + load-time timing), `soccer_server_tests` (protocol-level), and
`soccer_text_csv_tests` (text/CSV units). No skipped/ignored tests.

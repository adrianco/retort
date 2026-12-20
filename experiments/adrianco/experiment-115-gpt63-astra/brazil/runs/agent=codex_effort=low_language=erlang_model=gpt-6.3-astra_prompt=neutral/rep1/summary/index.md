# Summary: agent=codex effort=low language=erlang model=gpt-6.3-astra prompt=neutral · rep 1

- **Shape:** Pure-Erlang/OTP MCP server (JSON-RPC 2.0 over stdio) over in-memory CSV data, no external deps (empty rebar.lock), built with `erlc -Werror`.
- **Structure:** 3 source modules + 1 EUnit test module (9 scenario groups), 370 LOC total.
- **Interfaces:** 4 MCP protocol methods + 5 MCP tools (matches, records, summary, players, club); 6 CSV datasets loaded into memory.
- **Notable:** Extremely dense idiom (one-letter vars, list-comprehension-heavy, packed clauses) — correct and complete but low readability; strict per-call JSON-schema validation; accent/alias team-name normalization; date-tolerant dedup of overlapping match feeds.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

# Summary: hermes-local / typescript / Muse-Glimmer-1.5-30B / q4cpp · rep 1

- **Shape:** Zero-dependency TypeScript MCP server (hand-rolled JSON-RPC 2.0 over stdio) over an in-memory CSV store of Brazilian soccer data.
- **Structure:** 7 source modules + 1 test file (891 LoC total, 2 dev dependencies: typescript, @types/node).
- **Interfaces:** MCP protocol (initialize/ping/tools/list/tools/call) exposing 18 tools, incl. a natural-language `query` router.
- **Notable:** No MCP SDK — the protocol is implemented directly. Strong data hygiene: RFC-4180 CSV parser, team-name normalization (accents, `-SP` suffixes, aliases, Atlético-MG/-PR disambiguation), multi-format date parsing, and single-source-per-season standings to avoid double-counting the overlapping match files.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

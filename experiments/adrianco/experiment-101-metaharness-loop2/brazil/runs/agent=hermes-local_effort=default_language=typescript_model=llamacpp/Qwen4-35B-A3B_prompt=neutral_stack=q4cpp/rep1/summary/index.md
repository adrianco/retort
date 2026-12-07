# Summary: typescript · hermes-local · llamacpp/Qwen4-35B-A3B · q4cpp · rep 1

- **Shape:** TypeScript MCP (Model Context Protocol) stdio server over Brazilian soccer datasets, with a hand-rolled CSV parser and an in-memory query engine (no external DB).
- **Structure:** 7 source modules + 1 test fixture, 3 test files (54 tests total).
- **Interfaces:** 15 MCP tools (zod-validated) spanning match / team / player / competition / statistical queries; 0 HTTP routes, 0 CLI commands.
- **Notable:** Uses the official `@modelcontextprotocol/sdk`; a real data-quality layer (team-name normalization with alias table + ambiguous-base state handling, multi-format date parsing, cross-file fixture deduplication); standings and averages are computed from match results, not hardcoded; tests include a full in-memory MCP protocol handshake and performance-budget assertions.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

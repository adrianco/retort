# Summary: agent=codex effort=low language=typescript model=gpt-6.3-astra prompt=neutral · rep 1

- **Shape:** Zero-SDK TypeScript MCP server over stdio (hand-rolled JSON-RPC), in-memory query engine over six Kaggle CSVs.
- **Structure:** 3 source modules (server.ts, soccer.ts, test.ts), 1 test file, 7 tests.
- **Interfaces:** 4 MCP methods, 3 tools (matches / statistics / players), no external HTTP.
- **Notable:** Extremely dense/compact style (single-char vars, deeply nested ternaries); merges six overlapping feeds with de-duplication, team-name alias normalization, derby detection, and a full end-to-end stdio MCP test. No MCP SDK dependency — protocol implemented by hand.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

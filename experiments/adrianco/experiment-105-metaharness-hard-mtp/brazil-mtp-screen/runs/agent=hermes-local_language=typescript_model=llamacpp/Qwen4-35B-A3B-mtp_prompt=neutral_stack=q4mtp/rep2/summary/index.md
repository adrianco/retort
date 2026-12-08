# Summary: typescript · llamacpp/Qwen4-35B-A3B-mtp · neutral · rep 2

- **Shape:** TypeScript MCP server (`@modelcontextprotocol/sdk`, stdio) over an in-memory knowledge graph built from six Kaggle Brazilian-soccer CSVs, with Zod-validated tool inputs.
- **Structure:** 8 source modules, 5 test files (97 tests).
- **Interfaces:** 14 MCP tools + 3 resources + 3 prompts; ~12 exported query functions; no HTTP/CLI surface beyond the stdio server.
- **Notable:** Goes well beyond the spec — cross-file match de-duplication/merging with source priority, team-name normalization with state-abbrev aliases, a natural-language question router, and derby/venue-record helpers. Largest files (`queries.ts` 817 lines, `server.ts` 576, `datastore.ts` 679) drive a low maintainability score despite clean build + all tests passing.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

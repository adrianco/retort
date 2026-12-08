# Summary: brazil-mtp-screen / typescript · Qwen4-35B-A3B-mtp (q4mtp) · rep 1

- **Shape:** TypeScript MCP (stdio) server over 6 in-memory Kaggle CSVs — a pure query/format layer (`@modelcontextprotocol/sdk` + `zod`) answering Brazilian-soccer questions; no HTTP, DB, or network.
- **Structure:** 8 source modules (~3,400 LOC) + 10 test files (103 test cases) + a `demo.ts` driver for the 25 spec sample questions.
- **Interfaces:** 11 MCP tools (match search, head-to-head, team stats/competitions, standings, relegations, dataset stats, rankings, player search/details/stats, data-source overview), 2 CLI entry points (`start`, `demo`).
- **Notable:** Deliberately layered (csv → normalize → data → queries → format → server) with a deduplicated "canonical" match set that picks one primary source per competition-family/season to avoid double-counting across overlapping files; multi-format date and team-name normalisation; explicit "not in dataset" handling for FIFA clubs absent from the extract.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

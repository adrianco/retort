# Summary: agent=hermes-local language=java model=Muse-Glimmer-1.5-30B prompt=neutral stack=q4cpp · rep 1

- **Shape:** Java 17 stdio MCP server (JSON-RPC 2.0) over the Brazilian-soccer Kaggle CSVs, zero runtime dependencies — hand-rolled JSON and CSV parsers; JUnit 5 at test scope only.
- **Structure:** 11 main modules, 5 test files (23 `@Test` methods).
- **Interfaces:** 10 MCP tools (match search, head-to-head, team stats, standings, biggest wins, player search, top players, aggregates, NL query, dataset info); 1 CLI entry point.
- **Notable:** Dependency-free implementation; multi-source fixture de-duplication with a ±2-day tolerance and fixed source priority; normalization-aware team matching (accents, state suffixes, aliases); a `RealDataTest` that asserts known-correct facts against the full real datasets (2019 Brasileirão champion = Flamengo, 90 pts).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).

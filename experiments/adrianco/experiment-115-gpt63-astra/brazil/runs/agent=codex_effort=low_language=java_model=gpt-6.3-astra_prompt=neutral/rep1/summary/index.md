# Summary: agent=codex effort=low language=java model=gpt-6.3-astra prompt=neutral · rep 1

- **Shape:** Single-file Java 17 MCP stdio server (JSON-RPC) over an in-memory graph built from six Kaggle CSVs, using bundled Gson; no framework.
- **Structure:** 1 source module (Soccer.java, ~343 lines), 2 test files (Scenarios.java scenario suite + ScenariosTest.java JUnit wrapper).
- **Interfaces:** 4 MCP tools (`matches`, `statistics`, `players`, `club`) over 5 JSON-RPC methods; 3 in-memory record types.
- **Notable:** Very dense, terse style (low maintainability metric). Goes beyond spec: multi-source Série A deduplication, cup-final inference, team-name normalization, pagination, derby filtering, and strict JSON-RPC/argument validation.

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
